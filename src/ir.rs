//! A register-allocated code generator for the functions it understands.
//!
//! `compile` lowers a `Func` to a three-address IR over virtual registers (`V`), removes dead
//! code, allocates registers by linear scan over live intervals and prints x86-64. A function
//! unsupported constructs are left to the stack-machine generator in `codegen.rs`, so the two
//! coexist.
//!
//! Registers. The calling convention is TempleOS's: a callee may clobber rax, rbx, rcx, rdx, r8
//! and r9 and keeps rsi, rdi and r10-r15. rax, rcx and rdx are scratch here (division, shifts,
//! operands that live on the stack). The allocator hands out
//!   * `rbx r8 r9`, free to use but lost across a call, and
//!   * `rsi rdi r10 r11 r12`, which survive calls but must be saved and restored by this function.
//! Those five are the ones the stack-machine generator saves in every frame, which is what lets
//! `try`/`throw` skip over frames: whoever catches restores them. Using r13-r15 would break that.
//!
//! A value that is live across a call gets one of the kept registers, or a stack slot.
//! Set `HCC_IR=1` to print each compiled function's IR and its allocation to stderr.
use crate::ast::{BinOp, Conv, Dest, Expr, FOp, Func, Loc, Piece, Spec, Stmt};
use std::collections::HashMap;
use std::fmt::Write;

pub mod bytecode;

type V = u32;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Val {
    R(V),
    I(i32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Cc {
    E,
    Ne,
    L,
    Le,
    G,
    Ge,
    B,
    Be,
    A,
    Ae,
}

impl Cc {
    fn inv(self) -> Cc {
        match self {
            Cc::E => Cc::Ne,
            Cc::Ne => Cc::E,
            Cc::L => Cc::Ge,
            Cc::Ge => Cc::L,
            Cc::Le => Cc::G,
            Cc::G => Cc::Le,
            Cc::B => Cc::Ae,
            Cc::Ae => Cc::B,
            Cc::Be => Cc::A,
            Cc::A => Cc::Be,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Cc::E => "e",
            Cc::Ne => "ne",
            Cc::L => "l",
            Cc::Le => "le",
            Cc::G => "g",
            Cc::Ge => "ge",
            Cc::B => "b",
            Cc::Be => "be",
            Cc::A => "a",
            Cc::Ae => "ae",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum AOp {
    Add,
    Sub,
    Mul,
    And,
    Or,
    Xor,
    Shl,
    Sar,
    Shr,
    Div,
    Rem,
    UDiv,
    URem,
}

#[derive(Clone, Debug)]
enum PieceOp {
    Lit(Vec<u8>),
    Int(V, Spec),
    Str(V, Spec),
    Char(V, Spec),
    Float(V, Spec, u32),
}

#[derive(Clone, Debug)]
enum Op {
    Imm(V, i64),
    Mov(V, Val),
    /// `d = a op b`
    Arith(AOp, V, V, Val),
    Neg(V, V),
    /// `d = (a cc b) ? 1 : 0`
    SetCc(Cc, V, V, Val),
    /// `d = a` narrowed to the conversion's width and extended
    Ext(Conv, V, V),
    /// `d = *(conv *)addr`
    Load(Conv, V, V),
    /// `*(conv *)addr = val`
    Store(Conv, V, Val),
    GLoad(V, String),
    GStore(String, Val),
    GAddr(V, String),
    SymAddr(V, String),
    Str(V, Vec<u8>),
    FnAddr(V, String),
    LoadParam(V, usize),
    LocalLoad(Conv, V, usize),
    LocalStore(Conv, usize, Val),
    LocalAddr(V, usize),
    ParamLoad(Conv, V, usize),
    ParamStore(Conv, usize, Val),
    ParamAddr(V, usize),
    ArgvPtr(V, usize),
    Asm(String),
    ExcStore(Val),
    TryEnter(usize),
    TryExit,
    TryCatch,
    KTryEnter(usize, usize),
    KTryExit,
    UnwindTry(usize),
    Throw,
    MemCopy(V,V,V,usize),
    /// Arguments in push order (the last argument first).
    Call { d: Option<V>, name: String, args: Vec<Val>, pops: bool },
    CallPtr { d: Option<V>, target: Val, args: Vec<Val>, extra: Option<Vec<Val>> },
    CallVar { d: Option<V>, name: String, args: Vec<Val>, extra: Vec<Val>, pops: bool },
    CallLabel(usize),
    SubEntry(usize),
    RawRet,
    /// A string statement. The values were all computed before it; the runtime clobbers most
    /// registers, so each piece saves the ones holding live values.
    Print(Vec<PieceOp>),
    Label(usize),
    Jmp(usize),
    CmpJmp(Cc, V, Val, usize),
    /// Jump if the value is non-zero (`true`) or zero (`false`).
    TestJmp(V, bool, usize),
    Ret(Option<Val>),
    FNeg(V, V),
    IToF(V, V),
    FToI(V, V),
    FBin(FOp, V, Val, Val),
}

// ---------------------------------------------------------------------------------------------
// What can be compiled
// ---------------------------------------------------------------------------------------------

fn visit<'a>(e: &'a Expr, f: &mut dyn FnMut(&'a Expr)) {
    f(e);
    match e {
        Expr::Num(_) | Expr::FNum(_) | Expr::Var(_) | Expr::Str(_) | Expr::AddrOf(_) | Expr::FnAddr(_) => {}
        Expr::Load { addr, .. } => visit(addr, f),
        Expr::Neg(x) | Expr::FNeg(x) | Expr::IToF(x) | Expr::FToI(x) | Expr::Not(x) => visit(x, f),
        Expr::FBin(_, a, b) => {
            visit(a, f);
            visit(b, f);
        }
        Expr::Bin(_, a, b) | Expr::And(a, b) | Expr::Or(a, b) | Expr::Xor(a, b) | Expr::Seq(a, b) => {
            visit(a, f);
            visit(b, f);
        }
        Expr::Set { dest, value, old } => {
            if let Dest::Mem { addr, .. } = dest {
                visit(addr, f);
            }
            visit(value, f);
            if let Some(o) = old {
                visit(o, f);
            }
        }
        Expr::Copy { dst, src, .. } => {
            visit(dst, f);
            visit(src, f);
        }
        Expr::Call { args, .. } => args.iter().for_each(|a| visit(a, f)),
        Expr::CallVar { args, extra, .. } => args.iter().chain(extra).for_each(|a| visit(a, f)),
        Expr::CallPtr { target, args, extra } => {
            visit(target, f);
            args.iter().chain(extra.iter().flatten()).for_each(|a| visit(a, f));
        }
    }
}

fn loc_ok(l: &Loc, f: &Func) -> bool {
    match l {
        Loc::Local(n) => *n < f.slots,
        Loc::Param(i) => *i < f.params && *i < f.param_convs.len(),
        Loc::Global(_) => true,
    }
}

/// Local/parameter slots named through RBP by translated asm. The parser emits these references
/// around `reg` bindings; keeping those slots in their usual frame positions lets the asm and IR
/// share the same variable storage.
fn asm_frame_slots(s: &str, f: &Func) -> Option<Vec<usize>> {
    let lower = s.to_ascii_lowercase();
    let mut slots = Vec::new();
    let mut rest = lower.as_str();
    let mut saw_rbp = false;
    let mut outside = String::new();
    while let Some(open) = rest.find('[') {
        let line_prefix = lower[..lower.len() - rest.len() + open].rsplit('\n').next().unwrap_or("").trim();
        outside.push_str(&rest[..open]);
        rest = &rest[open + 1..];
        let close = rest.find(']')?;
        let addr: String = rest[..close].chars().filter(|c| !c.is_ascii_whitespace()).collect();
        if addr.contains("rbp") {
            saw_rbp = true;
            let (sign, off) = if let Some(n) = addr.strip_prefix("rbp-") {
                (-1i8, n.parse::<usize>().ok()?)
            } else if let Some(n) = addr.strip_prefix("rbp+") {
                (1i8, n.parse::<usize>().ok()?)
            } else {
                return None;
            };
            if sign < 0 {
                if off == 0 || off % 8 != 0 { return None; }
                let i = off / 8 - 1;
                if i >= f.slots { return None; }
                slots.push(i);
            } else {
                if off < 16 || (off - 16) % 8 != 0 { return None; }
                let i = (off - 16) / 8;
                if i >= f.params { return None; }
                slots.push(f.slots + i);
            }
        } else {
            let end = rest[close + 1..].split('\n').next().unwrap_or("").trim();
            let call_target = line_prefix == "call" || line_prefix == "call qword ptr";
            if !asm_memory_call_address(&format!("[{addr}]"))
                || (call_target && !end.is_empty()) {
                return None;
            }
        }
        rest = &rest[close + 1..];
    }
    outside.push_str(rest);
    if outside.split(|c: char| !c.is_ascii_alphanumeric()).any(|t| t == "rbp") {
        return None;
    }
    if lower.split(|c: char| !c.is_ascii_alphanumeric()).any(|t| t == "rbp") && !saw_rbp {
        return None;
    }
    slots.sort_unstable();
    slots.dedup();
    Some(slots)
}

/// A memory destination in inline asm may point at any local or parameter. Those variables are
/// therefore kept in their frame slots and loaded from memory at each read.
fn asm_memory_effect(mn: &str, operands: &str) -> Option<bool> {
    let mn = mn.to_ascii_lowercase();
    let (first, second) = operands.split_once(',').unwrap_or((operands, ""));
    let first = first.trim();
    Some(match mn.as_str() {
        // Integer and scalar instructions with a memory destination.
        "mov" | "movabs" | "add" | "adc" | "sub" | "sbb" | "and" | "or" | "xor"
        | "inc" | "dec" | "neg" | "not" | "shl" | "sal" | "shr" | "sar" | "rol"
        | "ror" | "rcl" | "rcr" | "xadd" | "bts" | "btr" | "btc" => first.contains('['),
        "xchg" => first.contains('[') || second.contains('['),
        "pop" => first.contains('['),
        // These forms write a register destination, or only read their memory operand.
        "movzx" | "movsx" | "movsxd" | "lea" | "imul" | "cmp" | "test" | "call"
        | "push" | "jmp" | "bt" | "div" | "idiv" => false,
        // Condition-set instructions only accept a byte destination.
        "seta" | "setae" | "setb" | "setbe" | "sete" | "setg" | "setge" | "setl"
        | "setle" | "setne" | "setno" | "setnp" | "setns" | "seto" | "setp" | "sets" => true,
        // x87 stores modify memory; loads, comparisons and arithmetic read it.
        "fst" | "fstp" | "fist" | "fistp" | "fisttp" | "fstcw" | "fnstcw" | "fstsw"
        | "fnstsw" | "fxsave" => first.contains('['),
        "fld" | "fild" | "fcom" | "fcomp" | "fldcw" | "fxrstor"
        | "fadd" | "fmul" | "fsub" | "fsubr" | "fdiv" | "fdivr" => false,
        _ if mn.starts_with("cmov") => false,
        _ => return None,
    })
}

fn asm_writes_memory(s: &str) -> bool {
    s.lines().any(|line| {
        let line = line.trim();
        let Some((mn, operands)) = line.split_once(char::is_whitespace) else { return false; };
        if !operands.contains('[') { return false; }
        asm_memory_effect(mn, operands).unwrap_or(false)
    })
}

fn asm_has_call(s: &str) -> bool {
    s.lines().any(|line| line.trim_start().split_whitespace().next().is_some_and(|op| op.eq_ignore_ascii_case("call")))
}

fn asm_memory_call_address(target: &str) -> bool {
    let Some(addr) = target.strip_prefix("qword ptr ").unwrap_or(target)
        .strip_prefix('[').and_then(|s| s.strip_suffix(']')) else { return false; };
    let addr: String = addr.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    let regs: Vec<&str> = REGS.iter().chain(SCRATCH.iter()).map(|names| names[0]).collect();
    regs.iter().copied().chain(["rbp"]).any(|base| {
        let Some(mut rest) = addr.strip_prefix(base) else { return false; };
        if let Some(after_plus) = rest.strip_prefix('+') {
            if let Some((_, after_index)) = regs.iter().filter_map(|reg| after_plus.strip_prefix(reg).map(|tail| (reg, tail)))
                .find(|(_, tail)| tail.is_empty() || tail.starts_with('*') || tail.starts_with('+') || tail.starts_with('-')) {
                rest = after_index;
                if let Some(after_scale) = rest.strip_prefix('*') {
                    let Some(scale) = after_scale.chars().next() else { return false; };
                    if !['1', '2', '4', '8'].contains(&scale) { return false; }
                    rest = &after_scale[1..];
                }
            }
        }
        rest.is_empty() || rest.strip_prefix('+').or_else(|| rest.strip_prefix('-'))
            .is_some_and(|offset| !offset.is_empty() && offset.bytes().all(|c| c.is_ascii_digit()))
    })
}

/// Global declarations in a body as `(symbol, has initializer, slots)`. Their storage is emitted
/// by the caller; the IR only lowers the zeroing or initializing stores.
pub(crate) fn global_decls(ss: &[Stmt], out: &mut Vec<(String, bool, usize)>) {
    for s in ss {
        match s {
            Stmt::Decl { loc: Loc::Global(sym), init, slots, .. } => out.push((sym.clone(), init.is_some(), *slots)),
            Stmt::If { then, els, .. } => {
                global_decls(then, out);
                if let Some(b) = els { global_decls(b, out); }
            }
            Stmt::While { body, step, .. } => { global_decls(body, out); global_decls(step, out); }
            Stmt::DoWhile { body, .. } | Stmt::Block(body) | Stmt::Switch { body, .. } => global_decls(body, out),
            Stmt::Try { body, handler } => { global_decls(body, out); global_decls(handler, out); }
            _ => {}
        }
    }
}

fn eligible(f: &Func) -> bool {
    fn asm_ok(s: &str, f: &Func) -> bool {
        let hard_bad = ["rsp", "esp", "sp", "ebp", "bp", "ret", "retf", "leave", "enter", "sysret", "int", "iret", "iretq", "movsb", "movsw", "movsd", "movsq", "lodsb", "lodsw", "lodsd", "lodsq", "stosb", "stosw", "stosd", "stosq", "cmpsb", "cmpsw", "cmpsd", "cmpsq", "scasb", "scasw", "scasd", "scasq",
            // Implicit uses of allocatable registers that the operand text does not name:
            // RBX (CPUID, XLAT, CMPXCHG8B/16B, BH) and RSI/RDI (string port I/O).
            "cpuid", "xlat", "xlatb", "cmpxchg8b", "cmpxchg16b", "bh", "insb", "insw", "insd", "outsb", "outsw", "outsd"];
        let branches = ["jmp", "jo", "jno", "js", "jns", "je", "jz", "jne", "jnz", "jb", "jnae", "jc", "jnb", "jae", "jnc", "jbe", "jna", "ja", "jnbe", "jl", "jnge", "jge", "jnl", "jle", "jng", "jg", "jnle", "jcxz", "jecxz", "jrcxz", "loop", "loope", "loopne"];
        let tokens: Vec<String> = s.split(|c: char| !c.is_ascii_alphanumeric()).filter(|x| !x.is_empty()).map(|x| x.to_ascii_lowercase()).collect();
        if tokens.iter().any(|t| hard_bad.contains(&t.as_str())) || asm_frame_slots(s, f).is_none() {
            return false;
        }
        let labels: Vec<String> = s.lines().filter_map(|line| {
            let label = line.trim().strip_suffix(':')?;
            let label = label.to_ascii_lowercase();
            label.starts_with(".lasm").then_some(label)
        }).collect();
        let mut targets = Vec::new();
        let mut pushed: Vec<String> = Vec::new();
        // The pushed registers every branch to a label saw. A label must be reached with
        // the same stack on every path, or the IR frame would end at an unexpected RSP.
        let mut label_stacks: HashMap<String, Vec<String>> = HashMap::new();
        let mut reachable = true;
        for line in s.lines() {
            let line = line.trim();
            if line.is_empty() { continue; }
            if let Some(label) = line.strip_suffix(':') {
                let label = label.to_ascii_lowercase();
                match label_stacks.get(&label) {
                    Some(seen) => {
                        if reachable && *seen != pushed { return false; }
                        pushed = seen.clone();
                    }
                    // Code after an unconditional jump with no recorded stack is entered
                    // from somewhere unknown.
                    None if !reachable => return false,
                    None => { label_stacks.insert(label, pushed.clone()); }
                }
                reachable = true;
                continue;
            }
            let (mn, operands) = line.split_once(char::is_whitespace).map_or((line, ""), |(m, o)| (m, o.trim()));
            let mn = mn.to_ascii_lowercase();
            if operands.contains('[') && asm_memory_effect(&mn, operands).is_none() {
                return false;
            }
            if (mn.starts_with("push") || mn.starts_with("pop")) && mn != "push" && mn != "pop" { return false; }
            if mn == "push" || mn == "pop" {
                // A LIFO sequence leaves the IR frame at its expected RSP.
                let reg = operands.to_ascii_lowercase();
                if !REGS.iter().chain(SCRATCH.iter()).any(|names| names[0] == reg) { return false; }
                if mn == "push" { pushed.push(reg); }
                else if pushed.pop().as_deref() != Some(reg.as_str()) { return false; }
            }
            if mn == "syscall" && !operands.is_empty() { return false; }
            if mn == "call" {
                // Straight-line, balanced pushes are safe across a call. A callee that
                // pops its arguments must still be paired with matching source assembly.
                // The allocator treats the call as a barrier and reserves registers named
                // by the assembly block.
                let target = operands.to_ascii_lowercase();
                if asm_memory_call_address(&target) {
                    continue;
                }
                if REGS.iter().chain(SCRATCH.iter()).any(|names| names[0] == target) {
                    continue;
                }
                let mut chars = operands.chars();
                if !chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                    || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') { return false; }
                if asm_reg_index(&target).is_some()
                    || SCRATCH.iter().any(|names| names.contains(&target.as_str()))
                    || ["rsp", "rbp", "r13", "r14", "r15"].contains(&target.as_str()) { return false; }
            }
            if branches.contains(&mn.as_str()) {
                // A branch must carry the same pushed registers to its target as it has now.
                let target = operands.split(',').next().unwrap_or("").trim().to_ascii_lowercase();
                if !target.starts_with(".lasm") { return false; }
                match label_stacks.get(&target) {
                    Some(seen) if *seen != pushed => return false,
                    Some(_) => {}
                    None => { label_stacks.insert(target.clone(), pushed.clone()); }
                }
                targets.push(target);
                if mn == "jmp" { reachable = false; }
            }
        }
        (!reachable || pushed.is_empty()) && targets.iter().all(|target| labels.contains(target))
    }
    fn gather_convs(ss: &[Stmt], out: &mut [Option<Conv>]) {
        for s in ss {
            match s {
                Stmt::Decl { loc: Loc::Local(n), conv, .. } if *n < out.len() => out[*n] = Some(*conv),
                Stmt::If { then, els, .. } => { gather_convs(then, out); if let Some(e) = els { gather_convs(e, out); } }
                Stmt::While { body, step, .. } => { gather_convs(body, out); gather_convs(step, out); }
                Stmt::DoWhile { body, .. } | Stmt::Block(body) | Stmt::Switch { body, .. } => gather_convs(body, out),
                Stmt::Try { body, handler } => { gather_convs(body, out); gather_convs(handler, out); }
                _ => {}
            }
        }
    }
    let mut local_convs = vec![None; f.slots];
    gather_convs(&f.body, &mut local_convs);
    fn expr_ok(e: &Expr, f: &Func) -> bool {
        let mut ok = true;
        visit(e, &mut |x| {
            ok &= match x {
                Expr::Num(_)
                | Expr::FNum(_)
                | Expr::Str(_)
                | Expr::FnAddr(_)
                | Expr::Load { .. }
                | Expr::Neg(_)
                | Expr::FNeg(_)
                | Expr::IToF(_)
                | Expr::FToI(_)
                | Expr::Copy { .. }
                | Expr::Not(_)
                | Expr::And(..)
                | Expr::Or(..)
                | Expr::Xor(..)
                | Expr::Seq(..)
                | Expr::Call { .. } => true,
                Expr::CallVar { .. } => true,
                Expr::FBin(..) => true,
                Expr::Var(l) => loc_ok(l, f),
                Expr::AddrOf(l) => matches!(l, Loc::Global(_) | Loc::Local(_) | Loc::Param(_)),
                Expr::Bin(..) => true,
                Expr::Set { dest: Dest::Var { loc, .. }, .. } => loc_ok(loc, f),
                Expr::Set { .. } => true,
                // `visit` checks each nested expression independently, and lowering handles
                // calls in the target and arguments as ordinary preceding IR operations.
                Expr::CallPtr { .. } => true,
            }
        });
        ok
    }
    fn stmts(ss: &[Stmt], f: &Func, locals: &[Option<Conv>]) -> bool {
        ss.iter().all(|s| stmt(s, f, locals))
    }
    fn stmt(s: &Stmt, f: &Func, locals: &[Option<Conv>]) -> bool {
        match s {
            Stmt::Decl { loc: Loc::Global(_), init, .. } => init.as_ref().is_none_or(|e| expr_ok(e, f)),
            Stmt::Decl { loc: Loc::Local(n), init, slots, .. } => {
                *slots > 0 && *n < f.slots && *slots <= *n + 1
                    // Multi-slot locals are aggregate storage. The IR can zero their backing
                    // slots, while initialized aggregates still use the established path.
                    && (*slots == 1 || init.is_none())
                    && init.as_ref().is_none_or(|e| expr_ok(e, f))
            }
            Stmt::If { cond, then, els } => {
                expr_ok(cond, f) && stmts(then, f, locals) && els.as_ref().is_none_or(|e| stmts(e, f, locals))
            }
            Stmt::While { cond, body, step } => expr_ok(cond, f) && stmts(body, f, locals) && stmts(step, f, locals),
            Stmt::DoWhile { body, cond } => expr_ok(cond, f) && stmts(body, f, locals),
            Stmt::Switch { value, body, .. } => {
                expr_ok(value, f) && body.iter().all(|s| match s {
                    Stmt::Case { .. } => true,
                    Stmt::Default { .. } => true,
                    Stmt::SubStart(_) | Stmt::SubBody(_) | Stmt::SubEnd(_) => true,
                    _ => stmt(s, f, locals),
                })
            },
            Stmt::Block(b) => stmts(b, f, locals),
            Stmt::Return(v) => v.as_ref().is_none_or(|e| expr_ok(e, f)),
            Stmt::Break | Stmt::Continue => true,
            Stmt::Print(ps) => ps.iter().all(|p| match p {
                Piece::Lit(_) => true,
                Piece::Int(e, _) | Piece::Str(e, _) | Piece::Char(e, _) | Piece::Float(e,_,_) => expr_ok(e, f),
            }),
            Stmt::Asm(text) => asm_ok(text, f),
            Stmt::Throw(Some(e)) => expr_ok(e,f),
            Stmt::Throw(None) => true,
            Stmt::Try { body, handler } => stmts(body,f,locals) && stmts(handler,f,locals),
            Stmt::Expr(e) => expr_ok(e, f),
            Stmt::Goto(_) | Stmt::Label(_) => true,
            _ => false,
        }
    }
    fn gotos_stay_in_try(ss: &[Stmt]) -> bool {
        // A jump may leave active try frames, but cannot enter a new one.
        // Depth alone would allow jumps between unrelated try bodies.
        fn scan(ss: &[Stmt], active: &[usize], next_try: &mut usize,
                labels: &mut HashMap<String, Vec<usize>>, jumps: &mut Vec<(String, Vec<usize>)>) {
            for s in ss {
                match s {
                    Stmt::Label(name) => { labels.insert(name.clone(), active.to_vec()); }
                    Stmt::Goto(name) => jumps.push((name.clone(), active.to_vec())),
                    Stmt::If { then, els, .. } => {
                        scan(then, active, next_try, labels, jumps);
                        if let Some(els) = els { scan(els, active, next_try, labels, jumps); }
                    }
                    Stmt::While { body, step, .. } => {
                        scan(body, active, next_try, labels, jumps);
                        scan(step, active, next_try, labels, jumps);
                    }
                    Stmt::DoWhile { body, .. } | Stmt::Block(body) | Stmt::Switch { body, .. } =>
                        scan(body, active, next_try, labels, jumps),
                    Stmt::Try { body, handler } => {
                        *next_try += 1;
                        let mut inside = active.to_vec();
                        inside.push(*next_try);
                        scan(body, &inside, next_try, labels, jumps);
                        *next_try += 1;
                        let mut in_handler = active.to_vec();
                        in_handler.push(*next_try);
                        scan(handler, &in_handler, next_try, labels, jumps);
                    }
                    _ => {}
                }
            }
        }
        let mut labels = HashMap::new();
        let mut jumps = Vec::new();
        let mut next_try = 0;
        scan(ss, &[], &mut next_try, &mut labels, &mut jumps);
        jumps.iter().all(|(name, active)| labels.get(name).is_some_and(|target| active.starts_with(target)))
    }
    f.param_convs.len() >= f.params
        && gotos_stay_in_try(&f.body)
        && stmts(&f.body, f, &local_convs)
}

// ---------------------------------------------------------------------------------------------
// Lowering: AST to IR
// ---------------------------------------------------------------------------------------------

struct Lower<'a> {
    f: &'a Func,
    ops: Vec<Op>,
    nv: u32,
    nvars: u32,
    labels: usize,
    /// Enclosing loops: (break label, continue label, exception depth at entry).
    loops: Vec<(usize, usize, usize)>,
    /// Enclosing break targets and their exception depth.
    breaks: Vec<(usize, usize)>,
    switches: Vec<(usize, usize, Option<usize>, Vec<usize>)>,
    named_labels: HashMap<String, usize>,
    named_depths: HashMap<String, usize>,
    try_depth: usize,
    kexc: bool,
    params_used: Vec<bool>,
    local_convs: Vec<Conv>,
    addressed: Vec<bool>,
    ok: bool,
}

fn fits(n: i64) -> bool {
    n >= i32::MIN as i64 && n <= i32::MAX as i64
}

fn fold_conv(conv: Conv, n: i64) -> i64 {
    match conv {
        Conv::I8 => n as i8 as i64,
        Conv::U8 => n as u8 as i64,
        Conv::I16 => n as i16 as i64,
        Conv::U16 => n as u16 as i64,
        Conv::I32 => n as i32 as i64,
        Conv::U32 => n as u32 as i64,
        Conv::I64 => n,
    }
}

fn aop(op: BinOp) -> Option<AOp> {
    Some(match op {
        BinOp::Add => AOp::Add,
        BinOp::Sub => AOp::Sub,
        BinOp::Mul => AOp::Mul,
        BinOp::Div => AOp::Div,
        BinOp::Rem => AOp::Rem,
        BinOp::UDiv => AOp::UDiv,
        BinOp::URem => AOp::URem,
        BinOp::BitAnd => AOp::And,
        BinOp::BitOr => AOp::Or,
        BinOp::BitXor => AOp::Xor,
        BinOp::Shl => AOp::Shl,
        BinOp::Shr => AOp::Sar,
        BinOp::UShr => AOp::Shr,
        _ => return None,
    })
}

fn cc_of(op: BinOp) -> Cc {
    match op {
        BinOp::Eq => Cc::E,
        BinOp::Ne => Cc::Ne,
        BinOp::Lt => Cc::L,
        BinOp::Le => Cc::Le,
        BinOp::Gt => Cc::G,
        BinOp::Ge => Cc::Ge,
        BinOp::ULt => Cc::B,
        BinOp::ULe => Cc::Be,
        BinOp::UGt => Cc::A,
        _ => Cc::Ae,
    }
}

impl<'a> Lower<'a> {
    fn tmp(&mut self) -> V {
        self.nv += 1;
        self.nv - 1
    }
    fn label(&mut self) -> usize {
        self.labels += 1;
        self.labels
    }
    fn push(&mut self, op: Op) {
        self.ops.push(op);
    }

    /// The virtual register of a local or parameter (`None` for a global).
    fn var(&mut self, loc: &Loc) -> Option<V> {
        match loc {
            Loc::Local(n) if self.addressed.get(*n).copied().unwrap_or(false) => None,
            Loc::Local(n) => Some(*n as V),
            Loc::Param(i) => {
                self.params_used[*i] = true;
                Some((self.f.slots + *i) as V)
            }
            Loc::Global(_) => None,
        }
    }

    fn imm(&mut self, n: i64) -> Val {
        if fits(n) {
            Val::I(n as i32)
        } else {
            let t = self.tmp();
            self.push(Op::Imm(t, n));
            Val::R(t)
        }
    }

    fn reg(&mut self, v: Val) -> V {
        match v {
            Val::R(r) => r,
            Val::I(n) => {
                let t = self.tmp();
                self.push(Op::Imm(t, n as i64));
                t
            }
        }
    }

    fn copy(&mut self, v: Val) -> Val {
        match v {
            Val::R(r) => {
                let t = self.tmp();
                self.push(Op::Mov(t, Val::R(r)));
                Val::R(t)
            }
            i => i,
        }
    }

    /// `v` may be a variable's own register, which a later assignment would change under it:
    /// copy it when `later` contains one.
    fn snap(&mut self, v: Val, later: &[&Expr]) -> Val {
        match v {
            Val::R(r) if r < self.nvars && later.iter().any(|e| self.writes_var(e)) => self.copy(v),
            v => v,
        }
    }

    fn writes_var(&self, e: &Expr) -> bool {
        let mut w = false;
        visit(e, &mut |x| {
            if let Expr::Set { dest: Dest::Var { loc, .. }, .. } = x
                && !matches!(loc, Loc::Global(_))
            {
                w = true;
            }
        });
        w
    }

    /// The value narrowed by `conv`, as a new value unless it already is that.
    fn narrowed(&mut self, v: Val, conv: Conv) -> Val {
        match v {
            Val::I(n) => self.imm(fold_conv(conv, n as i64)),
            Val::R(_) if conv == Conv::I64 => v,
            Val::R(r) => {
                let t = self.tmp();
                self.push(Op::Ext(conv, t, r));
                Val::R(t)
            }
        }
    }

    /// If the last op computed temporary `w`, make it compute `v` instead.
    fn retarget(&mut self, w: V, v: V) -> bool {
        if w < self.nvars {
            return false;
        }
        match self.ops.last_mut().and_then(def_mut) {
            Some(d) if *d == w => {
                *d = v;
                true
            }
            _ => false,
        }
    }

    fn assign(&mut self, v: V, val: Val, conv: Conv) {
        match val {
            Val::I(n) => self.push(Op::Imm(v, fold_conv(conv, n as i64))),
            Val::R(w) if conv != Conv::I64 => self.push(Op::Ext(conv, v, w)),
            Val::R(w) if w == v => {}
            Val::R(w) => {
                if !self.retarget(w, v) {
                    self.push(Op::Mov(v, Val::R(w)));
                }
            }
        }
    }

    fn expr(&mut self, e: &Expr) -> Val {
        match e {
            Expr::Num(n) => self.imm(*n),
            Expr::FNum(b) => self.imm(*b as i64),
            Expr::FNeg(x) => { let a=self.expr(x); let a=self.reg(a); let t=self.tmp(); self.push(Op::FNeg(t,a)); Val::R(t) }
            Expr::IToF(x) => { let a=self.expr(x); let a=self.reg(a); let t=self.tmp(); self.push(Op::IToF(t,a)); Val::R(t) }
            Expr::FToI(x) => { let a=self.expr(x); let a=self.reg(a); let t=self.tmp(); self.push(Op::FToI(t,a)); Val::R(t) }
            Expr::FBin(op,a,b) => { let av=self.expr(a); let av=self.snap(av,&[&**b]); let bv=self.expr(b); let av=self.reg(av); let bv=self.reg(bv); let t=self.tmp(); self.push(Op::FBin(*op,t,Val::R(av),Val::R(bv))); Val::R(t) }
            Expr::Var(Loc::Local(n)) if self.addressed.get(*n).copied().unwrap_or(false) => {
                let t = self.tmp();
                self.push(Op::LocalLoad(self.local_convs[*n], t, *n));
                Val::R(t)
            }
            Expr::Var(Loc::Param(n)) if self.addressed.get(self.f.slots+*n).copied().unwrap_or(false) => {
                let t=self.tmp(); self.push(Op::ParamLoad(self.f.param_convs[*n],t,*n)); Val::R(t)
            }
            Expr::Var(loc) => match self.var(loc) {
                Some(v) => Val::R(v),
                None => {
                    let (Loc::Global(sym), t) = (loc, self.tmp()) else { unreachable!() };
                    self.push(Op::GLoad(t, sym.clone()));
                    Val::R(t)
                }
            },
            Expr::Str(b) => {
                let t = self.tmp();
                self.push(Op::Str(t, b.clone()));
                Val::R(t)
            }
            Expr::AddrOf(Loc::Global(sym)) => {
                let t = self.tmp();
                self.push(Op::GAddr(t, sym.clone()));
                Val::R(t)
            }
            Expr::AddrOf(Loc::Local(n)) if self.addressed.get(*n).copied().unwrap_or(false) => {
                let t = self.tmp();
                self.push(Op::LocalAddr(t, *n));
                Val::R(t)
            }
            Expr::AddrOf(Loc::Param(n)) if self.addressed.get(self.f.slots+*n).copied().unwrap_or(false) => {
                let t=self.tmp(); self.push(Op::ParamAddr(t,*n)); Val::R(t)
            }
            Expr::FnAddr(name) => {
                let t = self.tmp();
                self.push(Op::FnAddr(t, name.clone()));
                Val::R(t)
            }
            Expr::Load { addr, conv } => {
                let a = self.expr(addr);
                let a = self.reg(a);
                let t = self.tmp();
                self.push(Op::Load(*conv, t, a));
                Val::R(t)
            }
            Expr::Neg(x) => match self.expr(x) {
                Val::I(n) => self.imm((n as i64).wrapping_neg()),
                Val::R(r) => {
                    let t = self.tmp();
                    self.push(Op::Neg(t, r));
                    Val::R(t)
                }
            },
            Expr::Not(x) => match self.expr(x) {
                Val::I(n) => Val::I((n == 0) as i32),
                Val::R(r) => {
                    let t = self.tmp();
                    self.push(Op::SetCc(Cc::E, t, r, Val::I(0)));
                    Val::R(t)
                }
            },
            Expr::Xor(l, r) => {
                let lv = self.expr(l);
                let lv = self.snap(lv, &[&**r]);
                let rv = self.expr(r);
                let (lr, rr) = (self.reg(lv), self.reg(rv));
                let (t1, t2, d) = (self.tmp(), self.tmp(), self.tmp());
                self.push(Op::SetCc(Cc::Ne, t1, lr, Val::I(0)));
                self.push(Op::SetCc(Cc::Ne, t2, rr, Val::I(0)));
                self.push(Op::Arith(AOp::Xor, d, t1, Val::R(t2)));
                Val::R(d)
            }
            Expr::And(..) | Expr::Or(..) => {
                let (d, lf, le) = (self.tmp(), self.label(), self.label());
                self.cond_jump(e, lf, false);
                self.push(Op::Imm(d, 1));
                self.push(Op::Jmp(le));
                self.push(Op::Label(lf));
                self.push(Op::Imm(d, 0));
                self.push(Op::Label(le));
                Val::R(d)
            }
            Expr::Bin(op, l, r) => {
                let lv = self.expr(l);
                let lv = self.snap(lv, &[&**r]);
                let rv = self.expr(r);
                if *op == BinOp::Pow {
                    // Power repeatedly changes its operands. Copy variable registers first so
                    // the loop cannot change a local or parameter used by the source expression.
                    let base_v = self.copy(lv);
                    let exponent_v = self.copy(rv);
                    let base = self.reg(base_v);
                    let exponent = self.reg(exponent_v);
                    let result = self.tmp();
                    let loop_label = self.label();
                    let skip_multiply = self.label();
                    let done = self.label();
                    self.push(Op::Imm(result, 1));
                    self.push(Op::CmpJmp(Cc::Le, exponent, Val::I(0), done));
                    self.push(Op::Label(loop_label));
                    let bit = self.tmp();
                    self.push(Op::Arith(AOp::And, bit, exponent, Val::I(1)));
                    self.push(Op::CmpJmp(Cc::E, bit, Val::I(0), skip_multiply));
                    self.push(Op::Arith(AOp::Mul, result, result, Val::R(base)));
                    self.push(Op::Label(skip_multiply));
                    self.push(Op::Arith(AOp::Mul, base, base, Val::R(base)));
                    self.push(Op::Arith(AOp::Shr, exponent, exponent, Val::I(1)));
                    self.push(Op::CmpJmp(Cc::G, exponent, Val::I(0), loop_label));
                    self.push(Op::Label(done));
                    return Val::R(result);
                }
                if let (Val::I(a), Val::I(b)) = (lv, rv)
                    && let Some(n) = fold(*op, a as i64, b as i64)
                {
                    return self.imm(n);
                }
                let (lv, rv) = match (lv, rv, op) {
                    // Constants go on the right of a commutative operator.
                    (Val::I(_), Val::R(_), BinOp::Add | BinOp::Mul | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor) => (rv, lv),
                    _ => (lv, rv),
                };
                let a = self.reg(lv);
                let t = self.tmp();
                if op.is_compare() {
                    self.push(Op::SetCc(cc_of(*op), t, a, rv));
                } else {
                    self.push(Op::Arith(aop(*op).unwrap(), t, a, rv));
                }
                Val::R(t)
            }
            Expr::Set { dest, value, old } => self.set(dest, value, old.as_deref(), true),
            Expr::Copy { dst, src, size } => {
                let d=self.expr(dst); let d=self.snap(d,&[&**src]); let d=self.reg(d);
                let s=self.expr(src); let s=self.reg(s); let t=self.tmp(); self.push(Op::MemCopy(t,d,s,*size)); Val::R(t)
            }
            Expr::Call { name, args, pops } => {
                // Arguments are evaluated last first, as they are pushed.
                let mut vals = Vec::new();
                for i in (0..args.len()).rev() {
                    let v = self.expr(&args[i]);
                    let later: Vec<&Expr> = args[..i].iter().collect();
                    vals.push(self.snap(v, &later));
                }
                let t = self.tmp();
                self.push(Op::Call { d: Some(t), name: name.clone(), args: vals, pops: *pops });
                Val::R(t)
            }
            Expr::CallVar { name,args,extra,pops } => {
                let mut ex=Vec::new(); for i in (0..extra.len()).rev(){ let v=self.expr(&extra[i]); let later:Vec<&Expr>=extra[..i].iter().chain(args.iter()).collect(); ex.push(self.snap(v,&later)); }
                let mut av=Vec::new(); for i in (0..args.len()).rev(){ let v=self.expr(&args[i]); av.push(self.snap(v,&args[..i].iter().collect::<Vec<_>>())); }
                let t=self.tmp(); self.push(Op::CallVar{d:Some(t),name:name.clone(),args:av,extra:ex,pops:*pops}); Val::R(t)
            }
            Expr::CallPtr { target, args, extra } => {
                let target = self.expr(target);
                let later:Vec<&Expr>=args.iter().chain(extra.iter().flatten()).collect();
                let target = self.snap(target, &later);
                let mut ex=Vec::new();
                if let Some(extra)=extra { for i in (0..extra.len()).rev(){let v=self.expr(&extra[i]);let later:Vec<&Expr>=extra[..i].iter().chain(args.iter()).collect();ex.push(self.snap(v,&later));} }
                let mut vals = Vec::new();
                for i in (0..args.len()).rev() {
                    let v = self.expr(&args[i]);
                    vals.push(self.snap(v, &args[..i].iter().collect::<Vec<_>>()));
                }
                let t = self.tmp();
                self.push(Op::CallPtr { d: Some(t), target, args: vals, extra: ex.into() });
                Val::R(t)
            }
            Expr::Seq(a, b) => {
                self.expr(a);
                self.expr(b)
            }
            _ => {
                self.ok = false;
                Val::I(0)
            }
        }
    }

    fn set(&mut self, dest: &Dest, value: &Expr, old: Option<&Expr>, want: bool) -> Val {
        // `x++` as a statement does not need the old value.
        let oldv = match old {
            Some(o) if want || !matches!(o, Expr::Var(_)) => {
                let v = self.expr(o);
                Some(self.copy(v))
            }
            _ => None,
        };
        let res = match dest {
            Dest::Var { loc, conv } => {
                let val = self.expr(value);
                if let Loc::Local(n) = loc
                    && self.addressed.get(*n).copied().unwrap_or(false)
                {
                    let val = self.narrowed(val, *conv);
                    self.push(Op::LocalStore(*conv, *n, val));
                    return oldv.unwrap_or(val);
                }
                if let Loc::Param(n) = loc
                    && self.addressed.get(self.f.slots+*n).copied().unwrap_or(false)
                {
                    let val=self.narrowed(val,*conv); self.push(Op::ParamStore(*conv,*n,val)); return oldv.unwrap_or(val);
                }
                match (self.var(loc), loc) {
                    (Some(v), _) => {
                        self.assign(v, val, *conv);
                        Val::R(v)
                    }
                    (None, Loc::Global(sym)) => {
                        let val = self.narrowed(val, *conv);
                        self.push(Op::GStore(sym.clone(), val));
                        val
                    }
                    _ => unreachable!(),
                }
            }
            Dest::Mem { addr, conv } => {
                let a = self.expr(addr);
                let a = self.snap(a, &[value]);
                let a = self.reg(a);
                let val = self.expr(value);
                self.push(Op::Store(*conv, a, val));
                if want { self.narrowed(val, *conv) } else { val }
            }
        };
        oldv.unwrap_or(res)
    }

    /// Jump to `target` if the truth value of `e` equals `when`; otherwise fall through.
    fn cond_jump(&mut self, e: &Expr, target: usize, when: bool) {
        match e {
            Expr::Num(n) => {
                if (*n != 0) == when {
                    self.push(Op::Jmp(target));
                }
            }
            Expr::Not(x) => self.cond_jump(x, target, !when),
            Expr::And(l, r) => {
                if !when {
                    self.cond_jump(l, target, false);
                    self.cond_jump(r, target, false);
                } else {
                    let skip = self.label();
                    self.cond_jump(l, skip, false);
                    self.cond_jump(r, target, true);
                    self.push(Op::Label(skip));
                }
            }
            Expr::Or(l, r) => {
                if when {
                    self.cond_jump(l, target, true);
                    self.cond_jump(r, target, true);
                } else {
                    let skip = self.label();
                    self.cond_jump(l, skip, true);
                    self.cond_jump(r, target, false);
                    self.push(Op::Label(skip));
                }
            }
            Expr::Bin(op, l, r) if op.is_compare() => {
                let lv = self.expr(l);
                let lv = self.snap(lv, &[&**r]);
                let rv = self.expr(r);
                let a = self.reg(lv);
                let cc = if when { cc_of(*op) } else { cc_of(*op).inv() };
                self.push(Op::CmpJmp(cc, a, rv, target));
            }
            _ => match self.expr(e) {
                Val::I(n) => {
                    if (n != 0) == when {
                        self.push(Op::Jmp(target));
                    }
                }
                Val::R(r) => self.push(Op::TestJmp(r, when, target)),
            },
        }
    }

    fn block(&mut self, ss: &[Stmt]) {
        for s in ss {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Decl { loc, init, conv, slots, .. } => {
                if let Loc::Global(sym) = loc {
                    if *slots > 1 {
                        // Arrays are zeroed on every execution of the declaration.
                        let (at, end, top) = (self.tmp(), self.tmp(), self.label());
                        self.push(Op::GAddr(at, sym.clone()));
                        self.push(Op::Arith(AOp::Add, end, at, Val::I(8 * *slots as i32)));
                        self.push(Op::Label(top));
                        self.push(Op::Store(Conv::I64, at, Val::I(0)));
                        self.push(Op::Arith(AOp::Add, at, at, Val::I(8)));
                        self.push(Op::CmpJmp(Cc::B, at, Val::R(end), top));
                    } else {
                        let val = match init {
                            Some(e) => { let raw = self.expr(e); self.narrowed(raw, *conv) }
                            None => Val::I(0),
                        };
                        self.push(Op::GStore(sym.clone(), val));
                    }
                    return;
                }
                if let Loc::Local(n) = loc && *slots > 1 {
                    for i in 0..*slots {
                        self.push(Op::LocalStore(Conv::I64, n - i, Val::I(0)));
                    }
                    return;
                }
                if let Loc::Local(n) = loc && self.addressed.get(*n).copied().unwrap_or(false) {
                    match init {
                        Some(e) => { let raw = self.expr(e); let val = self.narrowed(raw, *conv); self.push(Op::LocalStore(*conv, *n, val)); }
                        None => self.push(Op::LocalStore(*conv, *n, Val::I(0))),
                    }
                    return;
                }
                let v = self.var(loc).unwrap();
                match init {
                    Some(e) => {
                        let val = self.expr(e);
                        self.assign(v, val, *conv);
                    }
                    None => self.push(Op::Imm(v, 0)),
                }
            }
            Stmt::If { cond, then, els } => {
                let (l_else, l_end) = (self.label(), self.label());
                self.cond_jump(cond, l_else, false);
                self.block(then);
                match els {
                    Some(els) => {
                        self.push(Op::Jmp(l_end));
                        self.push(Op::Label(l_else));
                        self.block(els);
                    }
                    None => self.push(Op::Label(l_else)),
                }
                self.push(Op::Label(l_end));
            }
            Stmt::While { cond, body, step } => {
                // The test sits at the bottom: one jump per iteration instead of two.
                let (top, cont, test, end) = (self.label(), self.label(), self.label(), self.label());
                self.push(Op::Jmp(test));
                self.push(Op::Label(top));
                self.loops.push((end, cont, self.try_depth));
                self.breaks.push((end, self.try_depth));
                self.block(body);
                self.breaks.pop();
                self.loops.pop();
                self.push(Op::Label(cont));
                self.block(step);
                self.push(Op::Label(test));
                self.cond_jump(cond, top, true);
                self.push(Op::Label(end));
            }
            Stmt::DoWhile { body, cond } => {
                let (top, cont, end) = (self.label(), self.label(), self.label());
                self.push(Op::Label(top));
                self.loops.push((end, cont, self.try_depth));
                self.breaks.push((end, self.try_depth));
                self.block(body);
                self.breaks.pop();
                self.loops.pop();
                self.push(Op::Label(cont));
                self.cond_jump(cond, top, true);
                self.push(Op::Label(end));
            }
            Stmt::Block(b) => self.block(b),
            Stmt::Switch { value, body, unsigned: switch_unsigned } => {
                let end = self.label();
                let base = self.label();
                let sub_count = body.iter().filter(|s| matches!(s, Stmt::SubStart(_))).count();
                self.labels += sub_count;
                let val = self.expr(value);
                let mut cases = Vec::new();
                let mut case_labels = Vec::new();
                let mut default = None;
                for s in body {
                    match s {
                        Stmt::Case { lo, hi, .. } => {
                            let label = self.label();
                            cases.push((*lo, *hi, label));
                            case_labels.push(label);
                        }
                        Stmt::Default { .. } => default = Some(self.label()),
                        _ => {}
                    }
                }
                self.switches.push((base,0,default,case_labels.clone()));
                let reg = self.reg(val);
                let unsigned = *switch_unsigned;
                for (lo, hi, label) in &cases {
                    let next = self.label();
                    let lo_v=self.imm(*lo); let hi_v=self.imm(*hi);
                    self.push(Op::CmpJmp(if unsigned{Cc::B}else{Cc::L}, reg, lo_v, next));
                    self.push(Op::CmpJmp(if unsigned{Cc::Be}else{Cc::Le}, reg, hi_v, *label));
                    self.push(Op::Label(next));
                }
                self.push(Op::Jmp(default.unwrap_or(end)));
                let mut ci = 0;
                let mut sub_falls = vec![None; sub_count];
                let mut sub_ends = vec![None; sub_count];
                self.breaks.push((end, self.try_depth));
                for s in body {
                    match s {
                        Stmt::Case { subs, .. } => {
                            let label=case_labels[ci]; ci+=1;
                            let skip=self.label();
                            if !subs.is_empty(){ self.push(Op::Jmp(skip)); }
                            self.push(Op::Label(label));
                            for j in subs { self.push(Op::CallLabel(base+1+*j)); }
                            if !subs.is_empty(){ self.push(Op::Label(skip)); }
                        }
                        Stmt::Default { subs } => {
                            let label=default.unwrap(); let skip=self.label();
                            if !subs.is_empty(){ self.push(Op::Jmp(skip)); }
                            self.push(Op::Label(label));
                            for j in subs { self.push(Op::CallLabel(base+1+*j)); }
                            if !subs.is_empty(){ self.push(Op::Label(skip)); }
                        }
                        Stmt::SubStart(j) => { let r=base+1+*j; let fall=self.label(); sub_falls[*j]=Some(fall); self.push(Op::Jmp(fall)); self.push(Op::SubEntry(r)); }
                        Stmt::SubBody(j) => { let r=base+1+*j; let endr=self.label(); sub_ends[*j]=Some(endr); self.push(Op::RawRet); self.push(Op::Label(sub_falls[*j].unwrap())); self.push(Op::CallLabel(r)); self.breaks.push((endr, self.try_depth)); }
                        Stmt::SubEnd(j) => { self.breaks.pop(); self.push(Op::Label(sub_ends[*j].unwrap())); }
                        _ => self.stmt(s),
                    }
                }
                self.breaks.pop();
                self.switches.pop();
                self.push(Op::Label(end));
            }
            Stmt::Return(v) => {
                let val = v.as_ref().map(|e| {
                    let x = self.expr(e);
                    self.narrowed(x, self.f.ret_conv)
                });
                if self.try_depth > 0 {
                    self.push(Op::UnwindTry(self.try_depth));
                }
                self.push(Op::Ret(val));
            }
            Stmt::Break => {
                let (end, depth) = *self.breaks.last().unwrap();
                if self.try_depth > depth {
                    self.push(Op::UnwindTry(self.try_depth - depth));
                }
                self.push(Op::Jmp(end));
            }
            Stmt::Continue => {
                let (_, cont, depth) = *self.loops.last().unwrap();
                if self.try_depth > depth {
                    self.push(Op::UnwindTry(self.try_depth - depth));
                }
                self.push(Op::Jmp(cont));
            }
            Stmt::Print(pieces) => {
                // Every argument is evaluated before anything is printed, in order.
                let exprs: Vec<&Expr> = pieces
                    .iter()
                    .filter_map(|p| match p {
                        Piece::Int(e, _) | Piece::Str(e, _) | Piece::Char(e, _) | Piece::Float(e,_,_) => Some(e),
                        _ => None,
                    })
                    .collect();
                let mut vals = Vec::new();
                for (k, e) in exprs.iter().enumerate() {
                    let v = self.expr(e);
                    let v = self.snap(v, &exprs[k + 1..]);
                    vals.push(self.reg(v));
                }
                let mut vals = vals.into_iter();
                let ops = pieces
                    .iter()
                    .map(|p| match p {
                        Piece::Lit(b) => PieceOp::Lit(b.clone()),
                        Piece::Int(_, sp) => PieceOp::Int(vals.next().unwrap(), *sp),
                        Piece::Str(_, sp) => PieceOp::Str(vals.next().unwrap(), *sp),
                        Piece::Char(_, sp) => PieceOp::Char(vals.next().unwrap(), *sp),
                        Piece::Float(_, sp, precision) => PieceOp::Float(vals.next().unwrap(), *sp, *precision),
                    })
                    .collect();
                self.push(Op::Print(ops));
            }
            Stmt::Expr(Expr::Set { dest, value, old }) => {
                self.set(dest, value, old.as_deref(), false);
            }
            Stmt::Expr(e) => {
                self.expr(e);
            }
            Stmt::Asm(s) => self.push(Op::Asm(s.clone())),
            Stmt::Try { body, handler } => {
                let catch=self.label(); let end=self.label();
                if self.kexc {
                    let untry=self.label();
                    self.push(Op::KTryEnter(catch, untry));
                    self.try_depth += 1;
                    self.block(body);
                    self.push(Op::Label(untry));
                    self.push(Op::KTryExit);
                    self.push(Op::Jmp(end));
                    self.push(Op::Label(catch));
                    self.block(handler);
                    self.try_depth -= 1;
                    self.push(Op::RawRet);
                } else {
                    self.push(Op::TryEnter(catch));
                    self.try_depth += 1;
                    self.block(body);
                    self.try_depth -= 1;
                    self.push(Op::TryExit);
                    self.push(Op::Jmp(end));
                    self.push(Op::Label(catch));
                    self.push(Op::TryCatch);
                    self.block(handler);
                }
                self.push(Op::Label(end));
            }
            Stmt::Throw(Some(e)) => {
                let v=self.expr(e);
                if self.kexc {
                    self.push(Op::Call { d: None, name: "_throw_fn".into(), args: vec![Val::I(1), v], pops: true });
                } else {
                    self.push(Op::ExcStore(v)); self.push(Op::Throw);
                }
            }
            Stmt::Throw(None) => {
                if self.kexc {
                    self.push(Op::Call { d: None, name: "_throw_fn".into(), args: vec![Val::I(1), Val::I(0)], pops: true });
                } else { self.push(Op::Throw); }
            }
            Stmt::Goto(name) => {
                if let (Some(&l), Some(&depth)) = (self.named_labels.get(name), self.named_depths.get(name)) {
                    if self.try_depth > depth { self.push(Op::UnwindTry(self.try_depth - depth)); }
                    self.push(Op::Jmp(l));
                } else { self.ok=false; }
            }
            Stmt::Label(name) => { if let Some(&l)=self.named_labels.get(name) { self.push(Op::Label(l)); } else { self.ok=false; } }
            _ => self.ok = false,
        }
    }
}

fn fold(op: BinOp, a: i64, b: i64) -> Option<i64> {
    Some(match op {
        BinOp::Add => a.wrapping_add(b),
        BinOp::Sub => a.wrapping_sub(b),
        BinOp::Mul => a.wrapping_mul(b),
        BinOp::BitAnd => a & b,
        BinOp::BitOr => a | b,
        BinOp::BitXor => a ^ b,
        BinOp::Eq => (a == b) as i64,
        BinOp::Ne => (a != b) as i64,
        BinOp::Lt => (a < b) as i64,
        BinOp::Le => (a <= b) as i64,
        BinOp::Gt => (a > b) as i64,
        BinOp::Ge => (a >= b) as i64,
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------------------
// Uses and definitions, dead code
// ---------------------------------------------------------------------------------------------

fn val_uses(v: &Val, out: &mut Vec<V>) {
    if let Val::R(r) = v {
        out.push(*r);
    }
}

fn uses(op: &Op) -> Vec<V> {
    let mut u = Vec::new();
    match op {
        Op::Imm(..) | Op::GLoad(..) | Op::GAddr(..) | Op::SymAddr(..) | Op::Str(..) | Op::FnAddr(..) | Op::LoadParam(..) | Op::LocalLoad(..) | Op::LocalAddr(..) | Op::ParamLoad(..) | Op::ParamAddr(..) | Op::ArgvPtr(..) => {}
        Op::Label(_) | Op::Jmp(_) | Op::CallLabel(_) | Op::SubEntry(_) | Op::RawRet | Op::Asm(_)
        | Op::TryEnter(_) | Op::TryExit | Op::TryCatch | Op::KTryEnter(..) | Op::KTryExit
        | Op::UnwindTry(_) | Op::Throw => {}
        Op::Mov(_, v) | Op::GStore(_, v) => val_uses(v, &mut u),
        Op::Arith(_, _, a, b) | Op::SetCc(_, _, a, b) | Op::CmpJmp(_, a, b, _) => {
            u.push(*a);
            val_uses(b, &mut u);
        }
        Op::Neg(_, s) | Op::Ext(_, _, s) | Op::Load(_, _, s) | Op::TestJmp(s, ..) => u.push(*s),
        Op::Store(_, a, v) => {
            u.push(*a);
            val_uses(v, &mut u);
        }
        Op::Call { args, .. } => args.iter().for_each(|a| val_uses(a, &mut u)),
        Op::CallVar { args,extra,.. } => args.iter().chain(extra).for_each(|a|val_uses(a,&mut u)),
        Op::CallPtr { target, args, extra, .. } => { val_uses(target, &mut u); args.iter().for_each(|a| val_uses(a, &mut u)); extra.iter().flatten().for_each(|a|val_uses(a,&mut u)); }
        Op::LocalStore(_, _, v) => val_uses(v, &mut u),
        Op::ParamStore(_, _, v) => val_uses(v, &mut u),
        Op::Print(ps) => {
            for p in ps {
                if let PieceOp::Int(v, _) | PieceOp::Str(v, _) | PieceOp::Char(v, _) | PieceOp::Float(v,_,_) = p {
                    u.push(*v);
                }
            }
        }
        Op::Ret(v) => v.iter().for_each(|a| val_uses(a, &mut u)),
        Op::ExcStore(v)=>val_uses(v,&mut u),
        Op::MemCopy(_,d,s,_)=>{u.push(*d);u.push(*s);}
        Op::FNeg(_,a)|Op::IToF(_,a)|Op::FToI(_,a) => u.push(*a),
        Op::FBin(_,_,a,b) => { val_uses(a,&mut u); val_uses(b,&mut u); }
    }
    u
}

fn def_mut(op: &mut Op) -> Option<&mut V> {
    match op {
        Op::Imm(d, _)
        | Op::Mov(d, _)
        | Op::Arith(_, d, _, _)
        | Op::Neg(d, _)
        | Op::SetCc(_, d, _, _)
        | Op::Ext(_, d, _)
        | Op::Load(_, d, _)
        | Op::GLoad(d, _)
        | Op::GAddr(d, _)
        | Op::SymAddr(d, _)
        | Op::Str(d, _)
        | Op::FnAddr(d, _)
        | Op::LoadParam(d, _) | Op::ArgvPtr(d,_) => Some(d),
        Op::MemCopy(d,_,_,_)=>Some(d),
        Op::ParamLoad(_,d,_)|Op::ParamAddr(d,_)=>Some(d),
        Op::FNeg(d,_)|Op::IToF(d,_)|Op::FToI(d,_)|Op::FBin(_,d,_,_) => Some(d),
        Op::LocalLoad(_, d, _) | Op::LocalAddr(d, _) => Some(d),
        Op::Call { d, .. } | Op::CallPtr { d, .. } | Op::CallVar { d, .. } => d.as_mut(),
        _ => None,
    }
}

fn def(op: &Op) -> Option<V> {
    let mut o = op.clone();
    def_mut(&mut o).map(|d| *d)
}

/// Drops operations whose result nothing reads (and the result of a call nobody uses).
fn dce(ops: &mut Vec<Op>, nv: usize) {
    loop {
        let mut cnt = vec![0u32; nv];
        for o in ops.iter() {
            for u in uses(o) {
                cnt[u as usize] += 1;
            }
        }
        let mut changed = false;
        ops.retain_mut(|o| {
            let Some(d) = def(o) else { return true };
            if cnt[d as usize] != 0 {
                return true;
            }
            match o {
                Op::Call { d, .. } | Op::CallPtr { d, .. } | Op::CallVar { d, .. } => {
                    *d = None;
                    changed = true;
                    true
                }
                Op::Imm(..)
                | Op::Mov(..)
                | Op::Neg(..)
                | Op::FNeg(..) | Op::IToF(..) | Op::FToI(..) | Op::FBin(..)
                | Op::SetCc(..)
                | Op::Ext(..)
                | Op::GLoad(..)
                | Op::GAddr(..)
                | Op::Str(..)
                | Op::FnAddr(..)
                | Op::LoadParam(..) => {
                    changed = true;
                    false
                }
                Op::ArgvPtr(..) => { changed=true; false }
                Op::LocalLoad(..) | Op::LocalAddr(..) | Op::ParamLoad(..) | Op::ParamAddr(..) => { changed = true; false }
                Op::Arith(op, ..) if !matches!(op, AOp::Div | AOp::Rem | AOp::UDiv | AOp::URem) => {
                    changed = true;
                    false
                }
                _ => true,
            }
        });
        if !changed {
            return;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Register allocation: liveness, intervals, linear scan
// ---------------------------------------------------------------------------------------------

/// Allocatable registers as 64, 32, 16 and 8-bit names. The first `NCLOBBER` are lost by a call.
const REGS: [[&str; 4]; 8] = [
    ["rbx", "ebx", "bx", "bl"],
    ["r8", "r8d", "r8w", "r8b"],
    ["r9", "r9d", "r9w", "r9b"],
    ["rsi", "esi", "si", "sil"],
    ["rdi", "edi", "di", "dil"],
    ["r10", "r10d", "r10w", "r10b"],
    ["r11", "r11d", "r11w", "r11b"],
    ["r12", "r12d", "r12w", "r12b"],
];
const NCLOBBER: usize = 3;
const SCRATCH: [[&str; 4]; 3] = [["rax", "eax", "ax", "al"], ["rcx", "ecx", "cx", "cl"], ["rdx", "edx", "dx", "dl"]];

fn asm_reg_index(token: &str) -> Option<usize> {
    REGS.iter().position(|names| names.contains(&token))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Reg(usize),
    Stack(usize),
}

struct Alloc {
    place: Vec<Place>,
    nspill: usize,
    /// Registers to save: the allocated ones that a call does not clobber.
    saved: Vec<usize>,
    /// (first, last) op index of each virtual register, `None` when never mentioned.
    span: Vec<Option<(usize, usize)>>,
    crosses: Vec<bool>,
}

fn bit(s: &[u64], i: usize) -> bool {
    s[i / 64] >> (i % 64) & 1 == 1
}
fn set(s: &mut [u64], i: usize) {
    s[i / 64] |= 1 << (i % 64);
}

fn alloc(ops: &[Op], nv: usize, force_stack: bool) -> Alloc {
    let n = ops.len();
    let nw = nv.div_ceil(64).max(1);
    // Basic blocks.
    let mut leader = vec![false; n + 1];
    leader[0] = true;
    for (i, o) in ops.iter().enumerate() {
        match o {
            Op::Label(_) | Op::SubEntry(_) => leader[i] = true,
            Op::Jmp(_) | Op::CmpJmp(..) | Op::TestJmp(..) | Op::Ret(_) => leader[i + 1] = true,
            _ => {}
        }
    }
    let starts: Vec<usize> = (0..n).filter(|&i| leader[i]).collect();
    let nb = starts.len();
    let end_of = |b: usize| if b + 1 < nb { starts[b + 1] } else { n };
    let mut by_label: HashMap<usize, usize> = HashMap::new();
    for (b, &s) in starts.iter().enumerate() {
        if let Op::Label(l) = ops[s] {
            by_label.insert(l, b);
        }
    }
    // `start:`/`end:` sub-regions are entered by `call` and left by `ret`, which the plain
    // jump edges do not show. A block that calls a sub-region flows into its entry, and a
    // `ret` flows back to every block that makes such a call (a superset of the real
    // return points, which only lengthens live ranges).
    let mut sub_entry: HashMap<usize, usize> = HashMap::new();
    for (b, &s) in starts.iter().enumerate() {
        if let Op::SubEntry(l) = ops[s] {
            sub_entry.insert(l, b);
        }
    }
    let call_blocks: Vec<usize> = (0..nb)
        .filter(|&b| ops[starts[b]..end_of(b)].iter().any(|o| matches!(o, Op::CallLabel(_))))
        .collect();
    let succ: Vec<Vec<usize>> = (0..nb)
        .map(|b| {
            let next = (b + 1 < nb).then_some(b + 1);
            let mut out: Vec<usize> = match &ops[end_of(b) - 1] {
                Op::Jmp(l) => vec![by_label[l]],
                Op::CmpJmp(.., l) | Op::TestJmp(_, _, l) => [Some(by_label[l]), next].into_iter().flatten().collect(),
                Op::Ret(_) => vec![],
                _ => next.into_iter().collect(),
            };
            for o in &ops[starts[b]..end_of(b)] {
                match o {
                    Op::CallLabel(l) => out.extend(sub_entry.get(l)),
                    Op::RawRet => out.extend(&call_blocks),
                    _ => {}
                }
            }
            out
        })
        .collect();
    let mut gen_ = vec![vec![0u64; nw]; nb];
    let mut kill = vec![vec![0u64; nw]; nb];
    for b in 0..nb {
        for o in &ops[starts[b]..end_of(b)] {
            for u in uses(o) {
                if !bit(&kill[b], u as usize) {
                    set(&mut gen_[b], u as usize);
                }
            }
            if let Some(d) = def(o) {
                set(&mut kill[b], d as usize);
            }
        }
    }
    let mut live_in = vec![vec![0u64; nw]; nb];
    let mut live_out = vec![vec![0u64; nw]; nb];
    loop {
        let mut changed = false;
        for b in (0..nb).rev() {
            let mut out = vec![0u64; nw];
            for &s in &succ[b] {
                for w in 0..nw {
                    out[w] |= live_in[s][w];
                }
            }
            let inn: Vec<u64> = (0..nw).map(|w| gen_[b][w] | (out[w] & !kill[b][w])).collect();
            if out != live_out[b] || inn != live_in[b] {
                changed = true;
                live_out[b] = out;
                live_in[b] = inn;
            }
        }
        if !changed {
            break;
        }
    }
    // One interval per register: from its first mention or block it is live into, to its last.
    let mut span: Vec<Option<(usize, usize)>> = vec![None; nv];
    let mut touch = |v: usize, p: usize| {
        span[v] = Some(match span[v] {
            None => (p, p),
            Some((a, z)) => (a.min(p), z.max(p)),
        });
    };
    for b in 0..nb {
        for v in 0..nv {
            if bit(&live_in[b], v) {
                touch(v, starts[b]);
            }
            if bit(&live_out[b], v) {
                touch(v, end_of(b) - 1);
            }
        }
    }
    for (i, o) in ops.iter().enumerate() {
        for u in uses(o) {
            touch(u as usize, i);
        }
        if let Some(d) = def(o) {
            touch(d as usize, i);
        }
    }
    // Calls strictly inside an interval clobber the registers a call loses.
    let mut calls = vec![0usize; n + 1];
    for (i, o) in ops.iter().enumerate() {
        calls[i + 1] = calls[i] + (matches!(o, Op::Call { .. } | Op::CallPtr { .. } | Op::CallVar { .. } | Op::CallLabel(_))
            || matches!(o, Op::Asm(s) if asm_has_call(s))) as usize;
    }
    let crosses: Vec<bool> = span
        .iter()
        .map(|s| s.is_some_and(|(a, z)| z > a + 1 && calls[z] - calls[a + 1] > 0))
        .collect();
    // Linear scan.
    let mut order: Vec<usize> = (0..nv).filter(|&v| span[v].is_some()).collect();
    order.sort_by_key(|&v| span[v].unwrap().0);
    let mut place = vec![Place::Stack(usize::MAX); nv];
    let mut free = [true; REGS.len()];
    let mut asm_regs = [false; REGS.len()];
    for op in ops {
        if let Op::Asm(text) = op {
            for token in text.split(|c: char| !c.is_ascii_alphanumeric()).map(str::to_ascii_lowercase) {
                if let Some(r) = asm_reg_index(&token) {
                    asm_regs[r] = true;
                    free[r] = false;
                }
            }
            // SYSCALL implicitly clobbers RCX and R11.
            if text.split(|c: char| !c.is_ascii_alphanumeric()).any(|t| t.eq_ignore_ascii_case("syscall")) {
                asm_regs[6] = true;
                free[6] = false;
            }
        }
    }
    let mut active: Vec<usize> = Vec::new();
    for &v in &order {
        if force_stack { continue; }
        let (start, end) = span[v].unwrap();
        active.retain(|&w| {
            if span[w].unwrap().1 < start {
                if let Place::Reg(r) = place[w] {
                    free[r] = true;
                }
                false
            } else {
                true
            }
        });
        let lo = if crosses[v] { NCLOBBER } else { 0 };
        if let Some(r) = (lo..REGS.len()).find(|&r| free[r]) {
            free[r] = false;
            place[v] = Place::Reg(r);
            active.push(v);
            continue;
        }
        // No register is free: whichever of these ends last goes to the stack.
        let victim = active
            .iter()
            .copied()
            .filter(|&w| matches!(place[w], Place::Reg(r) if r >= lo))
            .max_by_key(|&w| span[w].unwrap().1);
        match victim {
            Some(w) if span[w].unwrap().1 > end => {
                let Place::Reg(r) = place[w] else { unreachable!() };
                place[w] = Place::Stack(usize::MAX);
                place[v] = Place::Reg(r);
                active.retain(|&x| x != w);
                active.push(v);
            }
            _ => {}
        }
    }
    let mut nspill = 0;
    for &v in &order {
        if let Place::Stack(_) = place[v] {
            place[v] = Place::Stack(nspill);
            nspill += 1;
        }
    }
    let mut saved: Vec<usize> = order
        .iter()
        .filter_map(|&v| match place[v] {
            Place::Reg(r) if r >= NCLOBBER => Some(r),
            _ => None,
        })
        .collect();
    saved.extend((NCLOBBER..REGS.len()).filter(|&r| asm_regs[r]));
    // The printing runtime uses rsi, rdi, r10, r11 and r12 itself (`syscall` takes r11).
    if ops.iter().any(|o| matches!(o, Op::Print(_))) {
        saved.extend(3..=7);
    }
    saved.sort();
    saved.dedup();
    Alloc { place, nspill, saved, span, crosses }
}

// ---------------------------------------------------------------------------------------------
// Emission
// ---------------------------------------------------------------------------------------------

fn sub(name: &str, size: usize) -> &'static str {
    let i = match size {
        8 => 0,
        4 => 1,
        2 => 2,
        _ => 3,
    };
    SCRATCH.iter().chain(REGS.iter()).find(|r| r[0] == name).map(|r| r[i]).unwrap()
}

fn ptr(size: usize) -> &'static str {
    match size {
        1 => "byte ptr",
        2 => "word ptr",
        4 => "dword ptr",
        _ => "qword ptr",
    }
}

struct Em<'a> {
    place: &'a [Place],
    span: &'a [Option<(usize, usize)>],
    out: String,
    uid: usize,
    spill_base: usize,
    try_depth: usize,
    kexc: bool,
}

impl Em<'_> {
    fn line(&mut self, s: &str) {
        writeln!(self.out, "    {s}").unwrap();
    }
    fn snapshot_try_regs(&mut self) {
        if self.try_depth == 0 || self.kexc { return; }
        for (off, reg) in [(32, "rsi"), (40, "rdi"), (48, "r10"), (56, "r11"), (64, "r12")] {
            self.line(&format!("mov qword ptr [rsp + {off}], {reg}"));
        }
    }
    fn slot(k: usize) -> String {
        format!("[rbp - {}]", 8 * (k + 1))
    }
    /// A 64-bit operand: a register or a stack slot.
    fn o(&self, v: V) -> String {
        match self.place[v as usize] {
            Place::Reg(r) => REGS[r][0].to_string(),
            Place::Stack(k) => format!("qword ptr {}", Self::slot(self.spill_base + k)),
        }
    }
    fn is_reg(&self, v: V) -> bool {
        matches!(self.place[v as usize], Place::Reg(_))
    }
    /// The operand's low `size` bytes.
    fn sized(&self, v: V, size: usize) -> String {
        match self.place[v as usize] {
            Place::Reg(r) => sub(REGS[r][0], size).to_string(),
            Place::Stack(k) => format!("{} {}", ptr(size), Self::slot(self.spill_base + k)),
        }
    }
    fn vo(&self, v: Val) -> String {
        match v {
            Val::R(r) => self.o(r),
            Val::I(n) => n.to_string(),
        }
    }
    /// Where to compute a result: its register, or rax when it lives on the stack.
    fn def_reg(&self, d: V) -> String {
        match self.place[d as usize] {
            Place::Reg(r) => REGS[r][0].to_string(),
            Place::Stack(_) => "rax".into(),
        }
    }
    /// Store a result computed in `rd` (a no-op unless it lives on the stack).
    fn fin(&mut self, d: V, rd: &str) {
        if let Place::Stack(k) = self.place[d as usize] {
            self.line(&format!("mov qword ptr {}, {rd}", Self::slot(self.spill_base + k)));
        }
    }
    /// A register holding `v`: its own, or rax/rcx loaded from the stack.
    fn in_reg(&mut self, v: V, scratch: &str) -> String {
        if self.is_reg(v) {
            self.o(v)
        } else {
            let o = self.o(v);
            self.line(&format!("mov {scratch}, {o}"));
            scratch.to_string()
        }
    }
    fn mov_to(&mut self, d: V, src: &str) {
        let o = self.o(d);
        if o != src {
            self.line(&format!("mov {o}, {src}"));
        }
    }
    fn label(&self, l: usize) -> String {
        format!(".Li{}_{l}", self.uid)
    }

    fn cmp(&mut self, a: V, b: Val) {
        let b_stack = matches!(b, Val::R(r) if !self.is_reg(r));
        let ao = if !self.is_reg(a) && b_stack { self.in_reg(a, "rax") } else { self.o(a) };
        match b {
            Val::I(0) if self.is_reg(a) => self.line(&format!("test {ao}, {ao}")),
            _ => {
                let bo = self.vo(b);
                self.line(&format!("cmp {ao}, {bo}"));
            }
        }
    }

    fn arith(&mut self, op: AOp, d: V, a: V, b: Val) {
        match op {
            AOp::Div | AOp::Rem | AOp::UDiv | AOp::URem => {
                let ao = self.o(a);
                self.line(&format!("mov rax, {ao}"));
                let bo = match b {
                    Val::R(r) => self.o(r),
                    Val::I(n) => {
                        self.line(&format!("mov rcx, {n}"));
                        "rcx".into()
                    }
                };
                let signed = matches!(op, AOp::Div | AOp::Rem);
                self.line(if signed { "cqo" } else { "xor edx, edx" });
                self.line(&format!("{} {bo}", if signed { "idiv" } else { "div" }));
                let res = if matches!(op, AOp::Rem | AOp::URem) { "rdx" } else { "rax" };
                self.mov_to(d, res);
            }
            AOp::Shl | AOp::Sar | AOp::Shr => {
                let mn = match op {
                    AOp::Shl => "shl",
                    AOp::Sar => "sar",
                    _ => "shr",
                };
                let rd = self.def_reg(d);
                // The count goes to cl before the destination is written: it may be `d`.
                let count = match b {
                    Val::R(r) => {
                        let bo = self.o(r);
                        self.line(&format!("mov rcx, {bo}"));
                        "cl".to_string()
                    }
                    Val::I(n) => (n & 63).to_string(),
                };
                let ao = self.o(a);
                if rd != ao {
                    self.line(&format!("mov {rd}, {ao}"));
                }
                self.line(&format!("{mn} {rd}, {count}"));
                self.fin(d, &rd);
            }
            _ => {
                let mn = match op {
                    AOp::Add => "add",
                    AOp::Sub => "sub",
                    AOp::Mul => "imul",
                    AOp::And => "and",
                    AOp::Or => "or",
                    _ => "xor",
                };
                let rd = self.def_reg(d);
                let mut ao = self.o(a);
                let mut bo = self.vo(b);
                if op == AOp::Mul && matches!(b, Val::I(_)) {
                    if !self.is_reg(a) {
                        self.line(&format!("mov {rd}, {ao}"));
                        ao = rd.clone();
                    }
                    self.line(&format!("imul {rd}, {ao}, {bo}"));
                    self.fin(d, &rd);
                    return;
                }
                if rd == bo && rd != ao {
                    if matches!(op, AOp::Sub) {
                        self.line(&format!("mov rdx, {bo}"));
                        bo = "rdx".into();
                    } else {
                        std::mem::swap(&mut ao, &mut bo);
                    }
                }
                if rd != ao {
                    self.line(&format!("mov {rd}, {ao}"));
                }
                self.line(&format!("{mn} {rd}, {bo}"));
                self.fin(d, &rd);
            }
        }
    }

    fn op(&mut self, i: usize, ops: &[Op], strs: &mut dyn FnMut(&[u8]) -> String) {
        match &ops[i] {
            Op::Imm(d, n) => self.imm(*d, *n),
            Op::Mov(d, Val::I(n)) => self.imm(*d, *n as i64),
            Op::Mov(d, Val::R(s)) => {
                if self.is_reg(*d) || self.is_reg(*s) {
                    let so = self.o(*s);
                    self.mov_to(*d, &so);
                } else if self.o(*d) != self.o(*s) {
                    let so = self.o(*s);
                    self.line(&format!("mov rax, {so}"));
                    self.fin(*d, "rax");
                }
            }
            Op::Arith(op, d, a, b) => self.arith(*op, *d, *a, *b),
            Op::Neg(d, s) => {
                let rd = self.def_reg(*d);
                let so = self.o(*s);
                if rd != so {
                    self.line(&format!("mov {rd}, {so}"));
                }
                self.line(&format!("neg {rd}"));
                self.fin(*d, &rd);
            }
            Op::SetCc(cc, d, a, b) => {
                self.cmp(*a, *b);
                let rd = self.def_reg(*d);
                self.line(&format!("set{} al", cc.name()));
                self.line(&format!("movzx {}, al", sub(&rd, 4)));
                self.fin(*d, &rd);
            }
            Op::Ext(conv, d, s) => {
                let rd = self.def_reg(*d);
                let size = conv.size();
                let src = self.sized(*s, size);
                let ins = match conv {
                    Conv::I8 | Conv::I16 => format!("movsx {rd}, {src}"),
                    Conv::U8 | Conv::U16 => format!("movzx {}, {src}", sub(&rd, 4)),
                    Conv::I32 => format!("movsxd {rd}, {src}"),
                    Conv::U32 => format!("mov {}, {src}", sub(&rd, 4)),
                    Conv::I64 => format!("mov {rd}, {src}"),
                };
                self.line(&ins);
                self.fin(*d, &rd);
            }
            Op::Load(conv, d, a) => {
                let ar = self.in_reg(*a, "rax");
                let rd = self.def_reg(*d);
                let ins = match conv {
                    Conv::I8 => format!("movsx {rd}, byte ptr [{ar}]"),
                    Conv::U8 => format!("movzx {}, byte ptr [{ar}]", sub(&rd, 4)),
                    Conv::I16 => format!("movsx {rd}, word ptr [{ar}]"),
                    Conv::U16 => format!("movzx {}, word ptr [{ar}]", sub(&rd, 4)),
                    Conv::I32 => format!("movsxd {rd}, dword ptr [{ar}]"),
                    Conv::U32 => format!("mov {}, dword ptr [{ar}]", sub(&rd, 4)),
                    Conv::I64 => format!("mov {rd}, qword ptr [{ar}]"),
                };
                self.line(&ins);
                self.fin(*d, &rd);
            }
            Op::Store(conv, a, v) => {
                let ar = self.in_reg(*a, "rax");
                let size = conv.size();
                let src = match v {
                    Val::R(r) => {
                        let reg = self.in_reg(*r, "rcx");
                        sub(&reg, size).to_string()
                    }
                    // The built-in assembler has no 16-bit immediate store: go through cx.
                    Val::I(n) if size == 2 => {
                        self.line(&format!("mov ecx, {}", *n as u16));
                        "cx".to_string()
                    }
                    Val::I(n) => fold_conv(
                        match size {
                            1 => Conv::I8,
                            2 => Conv::I16,
                            4 => Conv::I32,
                            _ => Conv::I64,
                        },
                        *n as i64,
                    )
                    .to_string(),
                };
                self.line(&format!("mov {} [{ar}], {src}", ptr(size)));
            }
            Op::GLoad(d, sym) => {
                let rd = self.def_reg(*d);
                self.line(&format!("mov {rd}, [rip + hc_{sym}]"));
                self.fin(*d, &rd);
            }
            Op::GStore(sym, v) => match v {
                Val::I(n) => self.line(&format!("mov qword ptr [rip + hc_{sym}], {n}")),
                Val::R(r) => {
                    let reg = self.in_reg(*r, "rax");
                    self.line(&format!("mov [rip + hc_{sym}], {reg}"));
                }
            },
            Op::GAddr(d, sym) => {
                let rd = self.def_reg(*d);
                self.line(&format!("lea {rd}, [rip + hc_{sym}]"));
                self.fin(*d, &rd);
            }
            Op::SymAddr(d, sym) => {
                let rd = self.def_reg(*d);
                self.line(&format!("lea {rd}, [rip + {sym}]"));
                self.fin(*d, &rd);
            }
            Op::Str(d, bytes) => {
                let label = strs(bytes);
                let rd = self.def_reg(*d);
                self.line(&format!("lea {rd}, [rip + {label}]"));
                self.fin(*d, &rd);
            }
            Op::FnAddr(d, name) => {
                let rd = self.def_reg(*d);
                self.line(&format!("lea {rd}, [rip + hcf_{name}]"));
                self.fin(*d, &rd);
            }
            Op::LoadParam(d, k) => {
                let rd = self.def_reg(*d);
                self.line(&format!("mov {rd}, [rbp + {}]", 16 + 8 * k));
                self.fin(*d, &rd);
            }
            Op::LocalLoad(c, d, n) => {
                let addr = Self::slot(*n);
                let rd = self.def_reg(*d);
                let ins = match c { Conv::I8=>format!("movsx {rd}, byte ptr {addr}"), Conv::U8=>format!("movzx {}, byte ptr {addr}", sub(&rd,4)), Conv::I16=>format!("movsx {rd}, word ptr {addr}"), Conv::U16=>format!("movzx {}, word ptr {addr}", sub(&rd,4)), Conv::I32=>format!("movsxd {rd}, dword ptr {addr}"), Conv::U32=>format!("mov {}, dword ptr {addr}", sub(&rd,4)), Conv::I64=>format!("mov {rd}, qword ptr {addr}") };
                self.line(&ins); self.fin(*d, &rd);
            }
            Op::LocalStore(c, n, v) => {
                let addr = Self::slot(*n);
                match v {
                    Val::I(k) if c.size() != 8 => self.line(&format!("mov {} {addr}, {}", ptr(c.size()), k)),
                    Val::I(k) if fits(*k as i64) => self.line(&format!("mov qword ptr {addr}, {k}")),
                    Val::I(k) => { self.line(&format!("mov rax, {k}")); self.line(&format!("mov qword ptr {addr}, rax")); }
                    Val::R(r) => { let ro = self.in_reg(*r,"rax"); self.line(&format!("mov {} {addr}, {}",ptr(c.size()),sub(&ro,c.size()))); }
                }
            }
            Op::LocalAddr(d, n) => {
                let rd=self.def_reg(*d); let addr=Self::slot(*n);
                self.line(&format!("lea {rd}, {addr}")); self.fin(*d,&rd);
            }
            Op::ParamLoad(c,d,n) => {
                let addr=format!("[rbp + {}]",16+8*n); let rd=self.def_reg(*d);
                let s=match c { Conv::I8=>format!("movsx {rd}, byte ptr {addr}"),Conv::U8=>format!("movzx {}, byte ptr {addr}",sub(&rd,4)),Conv::I16=>format!("movsx {rd}, word ptr {addr}"),Conv::U16=>format!("movzx {}, word ptr {addr}",sub(&rd,4)),Conv::I32=>format!("movsxd {rd}, dword ptr {addr}"),Conv::U32=>format!("mov {}, dword ptr {addr}",sub(&rd,4)),Conv::I64=>format!("mov {rd}, qword ptr {addr}")};
                self.line(&s); self.fin(*d,&rd);
            }
            Op::ParamStore(c,n,v) => {
                let addr=format!("[rbp + {}]",16+8*n);
                match v { Val::I(k) if c.size()!=8=>self.line(&format!("mov {} {addr}, {k}",ptr(c.size()))),Val::I(k) if fits(*k as i64)=>self.line(&format!("mov qword ptr {addr}, {k}")),Val::I(k)=>{self.line(&format!("mov rax, {k}"));self.line(&format!("mov qword ptr {addr}, rax"));},Val::R(r)=>{let ro=self.in_reg(*r,"rax");self.line(&format!("mov {} {addr}, {}",ptr(c.size()),sub(&ro,c.size())));}}
            }
            Op::ParamAddr(d,n) => { let rd=self.def_reg(*d); self.line(&format!("lea {rd}, [rbp + {}]",16+8*n)); self.fin(*d,&rd); }
            Op::ArgvPtr(d,fixed) => { let rd=self.def_reg(*d); self.line(&format!("lea {rd}, [rbp + {}]",16+8*fixed)); self.fin(*d,&rd); }
            Op::Call { d, name, args, pops } => {
                self.snapshot_try_regs();
                for a in args {
                    let s = self.vo(*a);
                    self.line(&format!("push {s}"));
                }
                self.line(&format!("call hcf_{name}"));
                if !pops && !args.is_empty() {
                    self.line(&format!("add rsp, {}", 8 * args.len()));
                }
                if let Some(d) = d {
                    self.mov_to(*d, "rax");
                }
            }
            Op::CallVar { d,name,args,extra,pops } => {
                self.snapshot_try_regs();
                for a in extra { self.line(&format!("push {}",self.vo(*a))); }
                self.line(&format!("push {}",extra.len()));
                for a in args { self.line(&format!("push {}",self.vo(*a))); }
                self.line(&format!("call hcf_{name}"));
                if !pops { self.line(&format!("add rsp, {}",8*(args.len()+extra.len()+1))); }
                if let Some(d)=d { self.mov_to(*d,"rax"); }
            }
            Op::CallPtr { d, target, args, extra } => {
                self.snapshot_try_regs();
                // The callback may pop its arguments. Keep the target's stack slot in r12,
                // then reset rsp to just above it after return, as the stack-machine path does.
                // r12 is callee-saved by the TempleOS ABI; preserve this function's allocated
                // value while using it as a temporary frame pointer.
                self.line("push r12");
                self.line(&format!("push {}", self.vo(*target)));
                if let Some(extra)=extra { for a in extra {self.line(&format!("push {}",self.vo(*a)));} self.line(&format!("push {}",extra.len())); }
                for a in args { self.line(&format!("push {}", self.vo(*a))); }
                let n=args.len()+extra.as_ref().map_or(0,|x|x.len()+1);
                self.line(&format!("lea r12, [rsp + {}]", 8 * n));
                self.line("call qword ptr [r12]");
                self.line("lea rsp, [r12 + 8]");
                self.line("pop r12");
                if let Some(d) = d { self.mov_to(*d, "rax"); }
            }
            Op::CallLabel(l) => { self.snapshot_try_regs(); let s=format!(".Lsubi{}_{}",self.uid,l); self.line(&format!("call {s}")); }
            Op::SubEntry(l) => writeln!(self.out,".Lsubi{}_{}:",self.uid,l).unwrap(),
            Op::RawRet => self.line("ret"),
            Op::Asm(s) => {
                if asm_has_call(s) { self.snapshot_try_regs(); }
                self.out.push_str(s);
            }
            Op::ExcStore(v) => { self.line(&format!("mov rax, {}",self.vo(*v))); self.line("mov [rip + hc__exc_val], rax"); }
            Op::TryEnter(label) => {
                self.line("sub rsp, 80");
                self.line("mov rax, [rip + hc__exc_top]");
                self.line("mov [rsp], rax");
                self.line("mov [rsp + 8], rbp");
                let catch = self.label(*label);
                self.line(&format!("lea rax, [rip + {catch}]"));
                self.line("mov [rsp + 16], rax");
                self.line("mov qword ptr [rsp + 24], 0");
                self.line("mov [rip + hc__exc_top], rsp");
                self.try_depth += 1;
            }
            Op::TryExit => {
                self.line("mov rax, [rsp]");
                self.line("mov [rip + hc__exc_top], rax");
                self.line("add rsp, 80");
                self.try_depth = self.try_depth.saturating_sub(1);
            }
            Op::TryCatch => {
                for (off, reg) in [(32, "rsi"), (40, "rdi"), (48, "r10"), (56, "r11"), (64, "r12")] {
                    self.line(&format!("mov {reg}, [rsp + {off}]"));
                }
                self.line("add rsp, 80");
            }
            Op::KTryEnter(catch, untry) => {
                self.line(&format!("lea rax, [rip + {}]", self.label(*untry)));
                self.line("push rax");
                self.line(&format!("lea rax, [rip + {}]", self.label(*catch)));
                self.line("push rax");
                self.line("call hcf_SysTry");
                self.try_depth += 1;
            }
            Op::KTryExit => {
                self.line("call hcf_SysUntry");
                self.try_depth = self.try_depth.saturating_sub(1);
            }
            Op::UnwindTry(n) if *n > 0 => {
                if self.kexc {
                    self.line("push rax");
                    for _ in 0..*n { self.line("call hcf_SysUntry"); }
                    self.line("pop rax");
                } else {
                    self.line(&format!("mov rdx, [rsp + {}]", 80 * (n - 1)));
                    self.line("mov [rip + hc__exc_top], rdx");
                    self.line(&format!("add rsp, {}", 80 * n));
                }
            }
            Op::UnwindTry(_) => {}
            Op::Throw => { self.snapshot_try_regs(); self.line("jmp _throw"); }
            Op::MemCopy(d,dst,src,size) => {
                let do_=self.in_reg(*dst,"rax"); if do_!="rax" {self.line(&format!("mov rax, {do_}"));}
                let so=self.in_reg(*src,"rcx"); self.line(&format!("mov rcx, {so}"));
                self.line("mov rdx, rax");self.line("push rsi");self.line("push rdi");self.line("mov rdi, rax");self.line("mov rsi, rcx");self.line(&format!("mov ecx, {size}"));self.line("rep movsb");self.line("mov rax, rdx");self.line("pop rdi");self.line("pop rsi");self.mov_to(*d,"rax");
            }
            Op::Print(pieces) => {
                // Registers holding values that are live here: the runtime may clobber any of them.
                let mut regs: Vec<usize> = (0..self.place.len())
                    .filter(|&v| matches!(self.span[v], Some((a, z)) if a < i && z >= i))
                    .filter_map(|v| match self.place[v] {
                        Place::Reg(r) => Some(r),
                        _ => None,
                    })
                    .collect();
                regs.sort();
                regs.dedup();
                // One write for the whole statement (see `_out`), unless it is only a literal.
                let direct = pieces.iter().all(|p| matches!(p, PieceOp::Lit(_)));
                for (k, p) in pieces.iter().enumerate() {
                    for &r in &regs {
                        self.line(&format!("push {}", REGS[r][0]));
                    }
                    if !direct && k == 0 {
                        self.line("call _out_begin");
                    }
                    match p {
                        PieceOp::Lit(b) if !direct => {
                            let label = strs(b);
                            self.line(&format!("lea rsi, [rip + {label}]"));
                            self.line(&format!("mov edx, {}", b.len()));
                            self.line("call _out");
                        }
                        PieceOp::Lit(b) => {
                            if !b.is_empty() {
                                let label = strs(b);
                                self.line("mov eax, 1");
                                self.line("mov edi, 1");
                                self.line(&format!("lea rsi, [rip + {label}]"));
                                self.line(&format!("mov edx, {}", b.len()));
                                self.line("syscall");
                            }
                        }
                        PieceOp::Int(v, sp) => {
                            let o = self.o(*v);
                            self.line(&format!("mov rax, {o}"));
                            self.line(&format!("mov ecx, {}", sp.base));
                            self.line(&format!("mov r9d, {}", sp.flags()));
                            self.line(&format!("mov r10d, {}", sp.width));
                            self.line("call _print_num");
                        }
                        PieceOp::Str(v, sp) => {
                            let o = self.o(*v);
                            self.line(&format!("mov rax, {o}"));
                            self.line(&format!("mov r9d, {}", sp.flags() & 4));
                            self.line(&format!("mov r10d, {}", sp.width));
                            self.line("call _print_str");
                        }
                        PieceOp::Char(v, sp) => {
                            let o = self.o(*v);
                            self.line(&format!("mov rax, {o}"));
                            self.line(&format!("mov r9d, {}", sp.flags() & 4));
                            self.line(&format!("mov r10d, {}", sp.width));
                            self.line("call _print_chr");
                        }
                        PieceOp::Float(v, sp, prec) => {
                            self.line(&format!("mov rax, {}", self.o(*v)));
                            self.line(&format!("mov ecx, {prec}"));
                            self.line(&format!("mov r9d, {}", sp.flags() & 12));
                            self.line(&format!("mov r10d, {}", sp.width));
                            self.line("call _print_flt");
                        }
                    }
                    if !direct && k + 1 == pieces.len() {
                        self.line("call _out_flush");
                    }
                    for &r in regs.iter().rev() {
                        self.line(&format!("pop {}", REGS[r][0]));
                    }
                }
            }
            Op::Label(l) => {
                let s = self.label(*l);
                writeln!(self.out, "{s}:").unwrap();
            }
            Op::Jmp(l) => {
                // A jump to the next instruction is dropped.
                let mut j = i + 1;
                while let Some(Op::Label(x)) = ops.get(j) {
                    if x == l {
                        return;
                    }
                    j += 1;
                }
                let s = self.label(*l);
                self.line(&format!("jmp {s}"));
            }
            Op::CmpJmp(cc, a, b, l) => {
                self.cmp(*a, *b);
                let s = self.label(*l);
                self.line(&format!("j{} {s}", cc.name()));
            }
            Op::TestJmp(v, nz, l) => {
                if self.is_reg(*v) {
                    let o = self.o(*v);
                    self.line(&format!("test {o}, {o}"));
                } else {
                    let o = self.o(*v);
                    self.line(&format!("cmp {o}, 0"));
                }
                let s = self.label(*l);
                self.line(&format!("j{} {s}", if *nz { "nz" } else { "z" }));
            }
            Op::FNeg(d,a) => { let rd=self.def_reg(*d); let ao=self.o(*a); self.line(&format!("mov {rd}, {ao}")); self.line(&format!("btc {rd}, 63")); self.fin(*d,&rd); }
            Op::IToF(d,a) => { let ao=self.in_reg(*a,"rax"); self.line(&format!("cvtsi2sd xmm0, {ao}")); self.line("movq rax, xmm0"); self.mov_to(*d,"rax"); }
            Op::FToI(d,a) => { let ao=self.in_reg(*a,"rax"); self.line(&format!("movq xmm0, {ao}")); self.line("cvttsd2si rax, xmm0"); self.mov_to(*d,"rax"); }
            Op::FBin(op,d,a,b) => {
                let (Val::R(ar),Val::R(br))=(*a,*b) else { unreachable!() };
                let ao=self.in_reg(ar,"rax"); let bo=self.in_reg(br,"rcx");
                self.line(&format!("movq xmm0, {ao}")); self.line(&format!("movq xmm1, {bo}"));
                let ar=match op { FOp::Add=>Some("addsd"),FOp::Sub=>Some("subsd"),FOp::Mul=>Some("mulsd"),FOp::Div=>Some("divsd"),_=>None };
                if *op == FOp::Rem {
                    // x87 FPREM computes the same remainder as the legacy backend.
                    self.line("movq rax, xmm0"); self.line("movq rcx, xmm1");
                    self.line("push rcx"); self.line("push rax");
                    self.line("fld qword ptr [rsp + 8]"); self.line("fld qword ptr [rsp]");
                    let again=format!(".Lfprem{}_{}",self.uid,i);
                    writeln!(self.out,"{again}:").unwrap();
                    self.line("fprem"); self.line("fnstsw ax"); self.line("test eax, 0x400"); self.line(&format!("jnz {again}"));
                    self.line("fstp qword ptr [rsp]"); self.line("fstp st(0)"); self.line("pop rax"); self.line("add rsp, 8"); self.mov_to(*d,"rax");
                } else if let Some(ins)=ar { self.line(&format!("{ins} xmm0, xmm1")); self.line("movq rax, xmm0"); self.mov_to(*d,"rax"); }
                else {
                    match op { FOp::Lt|FOp::Le=>self.line("ucomisd xmm1, xmm0"), _=>self.line("ucomisd xmm0, xmm1") }
                    match op { FOp::Lt|FOp::Gt=>self.line("seta al"),FOp::Le|FOp::Ge=>self.line("setae al"),FOp::Eq=>{self.line("sete al");self.line("setnp cl");self.line("and al, cl");},_=>{self.line("setne al");self.line("setp cl");self.line("or al, cl");} }
                    self.line("movzx eax, al"); self.mov_to(*d,"rax");
                }
            }
            Op::Ret(v) => {
                match v {
                    Some(Val::I(0)) => self.line("xor eax, eax"),
                    Some(Val::I(n)) => self.line(&format!("mov rax, {n}")),
                    Some(Val::R(r)) => {
                        let o = self.o(*r);
                        self.line(&format!("mov rax, {o}"));
                    }
                    None => {}
                }
                // The epilogue follows the last op: no jump needed there.
                if i + 1 < ops.len() {
                    self.line(&format!("jmp .Lret_i{}", self.uid));
                }
            }
        }
    }

    fn imm(&mut self, d: V, n: i64) {
        match self.place[d as usize] {
            Place::Reg(r) if n == 0 => self.line(&format!("xor {0}, {0}", REGS[r][1])),
            Place::Reg(r) if n > 0 && n <= u32::MAX as i64 => self.line(&format!("mov {}, {n}", REGS[r][1])),
            Place::Reg(r) => self.line(&format!("mov {}, {n}", REGS[r][0])),
            Place::Stack(k) if fits(n) => self.line(&format!("mov qword ptr {}, {n}", Self::slot(self.spill_base + k))),
            Place::Stack(k) => {
                self.line(&format!("mov rax, {n}"));
                self.line(&format!("mov qword ptr {}, rax", Self::slot(self.spill_base + k)));
            }
        }
    }
}

/// The assembly of a function, and whether it calls the printing runtime.
pub struct Compiled {
    pub text: String,
    pub uses_print: bool,
    pub uses_exc: bool,
}

pub(crate) enum RegistrationArg {
    Str(Vec<u8>),
    Symbol(String),
}

pub(crate) struct RegistrationCall {
    pub callee: &'static str,
    /// Arguments in the order the caller pushes them.
    pub args: Vec<RegistrationArg>,
}

/// Compiles `f` to assembly text (label, prologue, body, epilogue), or `None` when it uses
/// something this generator does not handle. `uid` makes the local labels unique; `strs` places
/// a string literal in the data section and returns its label.
pub fn compile(f: &Func, uid: usize, strs: &mut dyn FnMut(&[u8]) -> String, kexc: bool) -> Option<Compiled> {
    if f.name == "LinuxExportFuns" { return None; }
    compile_with_registrations(f, uid, strs, kexc, &[])
}

pub(crate) fn compile_with_registrations(f: &Func, uid: usize, strs: &mut dyn FnMut(&[u8]) -> String,
                                         kexc: bool, registrations: &[RegistrationCall]) -> Option<Compiled> {
    fn has_try(ss: &[Stmt]) -> bool {
        ss.iter().any(|s| match s {
            Stmt::Try { .. } => true,
            Stmt::If { then, els, .. } => has_try(then) || els.as_ref().is_some_and(|b| has_try(b)),
            Stmt::While { body, step, .. } => has_try(body) || has_try(step),
            Stmt::DoWhile { body, .. } | Stmt::Block(body) | Stmt::Switch { body, .. } => has_try(body),
            _ => false,
        })
    }
    if !eligible(f) {
        return None;
    }
    let (ops, nv, local_space) = lower(f, registrations, kexc)?;
    // TempleOS restores the registers saved at SysTry entry before running a catch block.
    // Keep virtual values in the frame so writes made inside the try remain visible there.
    // SysTry calls SaveExceptRegs to capture its caller's registers. Its own values must not
    // occupy those registers before that call, or a throw restores the wrong caller state.
    let a = alloc(&ops, nv, kexc && (has_try(&f.body) || f.name == "SysTry"));
    if std::env::var_os("HCC_IR").is_some() {
        dump(f, &ops, &a);
    }
    let mut em = Em { place: &a.place, span: &a.span, out: String::new(), uid, spill_base: local_space, try_depth: 0, kexc };
    let frame = ((a.nspill + a.saved.len() + local_space) * 8 + 15) & !15;
    writeln!(em.out, "hcf_{}:", f.name).unwrap();
    em.line("push rbp");
    em.line("mov rbp, rsp");
    if frame > 0 {
        em.line(&format!("sub rsp, {frame}"));
    }
    for (k, &r) in a.saved.iter().enumerate() {
        em.line(&format!("mov [rbp - {}], {}", 8 * (local_space + a.nspill + k + 1), REGS[r][0]));
    }
    for i in 0..ops.len() {
        em.op(i, &ops, strs);
    }
    writeln!(em.out, ".Lret_i{uid}:").unwrap();
    for (k, &r) in a.saved.iter().enumerate() {
        em.line(&format!("mov {}, [rbp - {}]", REGS[r][0], 8 * (local_space + a.nspill + k + 1)));
    }
    em.line("leave");
    if f.pops && f.variadic {
        let fixed=f.params-2;
        em.line("pop rcx");
        em.line(&format!("mov rdx, [rsp + {}]",8*fixed));
        em.line(&format!("lea rsp, [rsp + rdx*8 + {}]",8*(fixed+1)));
        em.line("jmp rcx");
    } else if f.pops && f.params > 0 {
        em.line(&format!("ret {}", 8 * f.params));
    } else {
        em.line("ret");
    }
    let uses_print = ops.iter().any(|o| matches!(o, Op::Print(_)));
    let uses_exc=ops.iter().any(|o|matches!(o,Op::ExcStore(_) | Op::TryEnter(_) | Op::Throw));
    Some(Compiled { text: em.out, uses_print, uses_exc })
}

/// AST to IR, shared by the x86 and bytecode backends: the ops, the number of virtual
/// registers and the number of 8-byte local slots.
fn lower(f: &Func, registrations: &[RegistrationCall], kexc: bool) -> Option<(Vec<Op>, usize, usize)> {
    let nvars = (f.slots + f.params) as u32;
    fn scan_expr(e: &Expr, addressed: &mut [bool], param_base: usize) {
        visit(e, &mut |x| match x { Expr::AddrOf(Loc::Local(n)) if *n < param_base=>addressed[*n]=true, Expr::AddrOf(Loc::Param(n)) if param_base+*n < addressed.len()=>addressed[param_base+*n]=true, _=>{} });
    }
    fn scan_stmts(ss: &[Stmt], addressed: &mut [bool], param_base: usize, f: &Func) {
        for s in ss {
            match s {
                Stmt::Decl { init, .. } => if let Some(e) = init { scan_expr(e, addressed,param_base); },
                Stmt::If { cond, then, els } => { scan_expr(cond, addressed,param_base); scan_stmts(then, addressed,param_base, f); if let Some(e)=els { scan_stmts(e,addressed,param_base, f); } }
                Stmt::While { cond, body, step } => { scan_expr(cond,addressed,param_base); scan_stmts(body,addressed,param_base, f); scan_stmts(step,addressed,param_base, f); }
                Stmt::DoWhile { body, cond } => { scan_stmts(body,addressed,param_base, f); scan_expr(cond,addressed,param_base); }
                Stmt::Block(b) | Stmt::Switch { body: b, .. } => { if let Stmt::Switch { value, .. } = s { scan_expr(value,addressed,param_base); } scan_stmts(b,addressed,param_base, f); }
                Stmt::Try { body, handler } => { scan_stmts(body, addressed, param_base, f); scan_stmts(handler, addressed, param_base, f); }
                Stmt::Return(Some(e)) | Stmt::Expr(e) => scan_expr(e,addressed,param_base),
                Stmt::Print(ps) => for p in ps { match p { Piece::Int(e,_)|Piece::Str(e,_)|Piece::Char(e,_)|Piece::Float(e,_,_)=>scan_expr(e,addressed,param_base), Piece::Lit(_)=>{} } },
                Stmt::Asm(text) => {
                    if let Some(slots) = asm_frame_slots(text, f) {
                        for slot in slots { if slot < addressed.len() { addressed[slot] = true; } }
                    }
                    if asm_writes_memory(text) { addressed.fill(true); }
                }
                _ => {}
            }
        }
    }
    let mut addressed = vec![false; f.slots+f.params];
    scan_stmts(&f.body, &mut addressed, f.slots, f);
    let mut local_convs = vec![Conv::I64; f.slots];
    fn convs(ss: &[Stmt], out: &mut [Conv]) {
        for s in ss { match s {
            Stmt::Decl { loc: Loc::Local(n), conv, .. } if *n < out.len() => out[*n] = *conv,
            Stmt::If { then, els, .. } => { convs(then,out); if let Some(e)=els { convs(e,out); } }
            Stmt::While { body, step, .. } => { convs(body,out); convs(step,out); }
            Stmt::DoWhile { body, .. }|Stmt::Block(body)|Stmt::Switch { body, .. } => convs(body,out),
            Stmt::Try { body, handler } => { convs(body, out); convs(handler, out); }
            _=>{}
        }}
    }
    convs(&f.body, &mut local_convs);
    fn collect_labels(ss:&[Stmt], depth:usize, kexc:bool, map:&mut HashMap<String,usize>, depths:&mut HashMap<String,usize>, next:&mut usize) {
        for s in ss { match s {
            Stmt::Label(n)=>{if !map.contains_key(n){*next+=1;map.insert(n.clone(),*next);depths.insert(n.clone(),depth);}}
            Stmt::If{then,els,..}=>{collect_labels(then,depth,kexc,map,depths,next);if let Some(e)=els{collect_labels(e,depth,kexc,map,depths,next);}}
            Stmt::While{body,step,..}=>{collect_labels(body,depth,kexc,map,depths,next);collect_labels(step,depth,kexc,map,depths,next);}
            Stmt::DoWhile{body,..}|Stmt::Block(body)|Stmt::Switch{body,..}=>collect_labels(body,depth,kexc,map,depths,next),
            Stmt::Try{body,handler}=>{collect_labels(body,depth+1,kexc,map,depths,next);collect_labels(handler,depth+usize::from(kexc),kexc,map,depths,next);}
            _=>{}
        }}
    }
    let mut named_labels=HashMap::new(); let mut named_depths=HashMap::new(); let mut named_max=0;
    collect_labels(&f.body,0,kexc,&mut named_labels,&mut named_depths,&mut named_max);
    let mut l = Lower {
        f,
        ops: Vec::new(),
        nv: nvars,
        nvars,
        labels: named_max,
        loops: Vec::new(),
        breaks: Vec::new(),
        switches: Vec::new(),
        named_labels,
        named_depths,
        try_depth: 0,
        kexc,
        params_used: vec![false; f.params],
        local_convs,
        addressed,
        ok: true,
    };
    for call in registrations {
        let mut args = Vec::new();
        for arg in &call.args {
            let v = l.tmp();
            match arg {
                RegistrationArg::Str(bytes) => l.push(Op::Str(v, bytes.clone())),
                RegistrationArg::Symbol(sym) => l.push(Op::SymAddr(v, sym.clone())),
            }
            args.push(Val::R(v));
        }
        l.push(Op::Call { d: None, name: call.callee.into(), args, pops: true });
    }
    l.block(&f.body);
    // Falling off the end returns 0 (unless the body already ends in a `return`).
    if !matches!(l.ops.last(), Some(Op::Ret(_))) {
        l.push(Op::Ret(Some(Val::I(0))));
    }
    if !l.ok {
        return None;
    }
    // Parameters are read from the caller's slots once, on entry.
    let mut ops = Vec::new();
    for i in 0..f.params {
        if l.params_used[i] {
            if !l.addressed[f.slots+i] {
                let v = (f.slots + i) as V;
                ops.push(Op::LoadParam(v, i));
                if f.param_convs[i] != Conv::I64 {
                    ops.push(Op::Ext(f.param_convs[i], v, v));
                }
            }
        }
    }
    if f.variadic && f.slots > 0 {
        // The parser assigns the synthetic `argv` local slot zero. It points just past
        // the fixed arguments and argc in the caller's stack argument area.
        if l.addressed[0] {
            // Memory-backed: every read goes through the frame slot, so fill it.
            let t = l.tmp();
            ops.push(Op::ArgvPtr(t, f.params - 1));
            ops.push(Op::LocalStore(Conv::I64, 0, Val::R(t)));
        } else {
            ops.push(Op::ArgvPtr(0, f.params - 1));
        }
    }
    ops.append(&mut l.ops);
    let nv = l.nv as usize;
    dce(&mut ops, nv);
    Some((ops, nv, l.addressed.len()))
}

fn dump(f: &Func, ops: &[Op], a: &Alloc) {
    let mut s = format!("; {} (params {}, slots {})\n", f.name, f.params, f.slots);
    for (v, sp) in a.span.iter().enumerate() {
        if let Some((x, y)) = sp {
            let p = match a.place[v] {
                Place::Reg(r) => REGS[r][0].to_string(),
                Place::Stack(k) => format!("stack{k}"),
            };
            let call = if a.crosses[v] { "  (live across a call)" } else { "" };
            writeln!(s, ";   v{v:<3} {p:<7} [{x}..{y}]{call}").unwrap();
        }
    }
    for (i, o) in ops.iter().enumerate() {
        writeln!(s, "{i:4}: {o:?}").unwrap();
    }
    eprintln!("{s}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asm_memory_effects_cover_both_exchange_operands_and_read_only_forms() {
        assert_eq!(asm_memory_effect("XCHG", "R13,U64 [RSI]"), Some(true));
        assert_eq!(asm_memory_effect("XCHG", "U64 [RSI],R13"), Some(true));
        assert_eq!(asm_memory_effect("CMOVNZ", "RAX,U64 [RSI]"), Some(false));
        assert_eq!(asm_memory_effect("FADD", "U64 [RAX]"), Some(false));
        assert_eq!(asm_memory_effect("BT", "U64 [RAX],3"), Some(false));
        assert_eq!(asm_memory_effect("UNKNOWN", "U64 [RAX]"), None);
    }

    #[test]
    fn unsigned_local_in_try_uses_unsigned_switch_comparisons() {
        let f = Func {
            name: "SwitchInTry".into(), params: 0, returns_value: false,
            param_convs: vec![], ret_conv: Conv::I64, variadic: false, pops: true,
            body: vec![Stmt::Try {
                body: vec![
                    Stmt::Decl { loc: Loc::Local(0), init: Some(Expr::Num(0)), slots: 1, conv: Conv::U32 },
                    Stmt::Switch {
                        value: Expr::Var(Loc::Local(0)), unsigned: true,
                        body: vec![Stmt::Case { lo: 0, hi: 1, subs: vec![] }],
                    },
                ],
                handler: vec![],
            }],
            slots: 1,
        };
        let (ops, _, _) = lower(&f, &[], false).unwrap();
        assert!(ops.iter().any(|o| matches!(o, Op::CmpJmp(Cc::B, ..))));
        assert!(ops.iter().any(|o| matches!(o, Op::CmpJmp(Cc::Be, ..))));
    }

    #[test]
    fn global_declarations_in_bodies_compile_natively() {
        let f = Func {
            name: "GlobalDecls".into(), params: 0, returns_value: false,
            param_convs: vec![], ret_conv: Conv::I64, variadic: false, pops: true,
            body: vec![
                Stmt::Decl { loc: Loc::Global("g.1".into()), init: Some(Expr::Num(7)), slots: 1, conv: Conv::I64 },
                Stmt::Block(vec![Stmt::Decl { loc: Loc::Global("a.2".into()), init: None, slots: 3, conv: Conv::I64 }]),
            ],
            slots: 0,
        };
        let mut found = Vec::new();
        global_decls(&f.body, &mut found);
        assert_eq!(found, vec![("g.1".to_string(), true, 1), ("a.2".to_string(), false, 3)]);
        let compiled = compile(&f, 0, &mut |_| String::new(), false).expect("global declarations lower natively");
        assert!(compiled.text.contains("hc_g.1") && compiled.text.contains("hc_a.2"), "{}", compiled.text);
    }
}
