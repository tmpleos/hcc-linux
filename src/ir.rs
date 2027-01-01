//! A register-allocated code generator for the functions it understands.
//!
//! `compile` lowers a `Func` to a three-address IR over virtual registers (`V`), removes dead
//! code, allocates registers by linear scan over live intervals and prints x86-64. Functions
//! with unsupported constructs use the stack-machine generator in `codegen.rs`.
//!
//! Registers. The calling convention is TempleOS's: a callee may clobber rax, rbx, rcx, rdx, r8
//! and r9 and keeps rsi, rdi and r10-r15. rax, rcx and rdx are scratch here (division, shifts,
//! operands that live on the stack). The allocator hands out
//!   * `rbx r8 r9`, free to use but lost across a call, and
//!   * `rsi rdi r10 r11 r12`, which survive calls but must be saved and restored by this function.
//!
//! Those five are the ones the stack-machine generator saves in every frame, which is what lets
//! `try`/`throw` skip over frames: whoever catches restores them. Using r13-r15 would break that.
//!
//! A value that is live across a call gets one of the kept registers, or a stack slot.
//! F64 values that are not live across a call get one of `xmm2`-`xmm15`; xmm0 and xmm1 are scratch.
//! `opt.rs` improves the ops first.
//! Set `HCC_IR=1` to print each compiled function's IR and its allocation to stderr.
use crate::ast::{BinOp, Conv, Dest, Expr, FOp, Func, Loc, Piece, Spec, Stmt};
use std::collections::HashMap;
use std::fmt::Write;

pub mod bytecode;
mod opt;
use opt::{Base, Mem};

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

impl AOp {
    fn mnemonic(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Sub => "sub",
            Self::Mul => "imul",
            Self::And => "and",
            Self::Or => "or",
            Self::Xor => "xor",
            _ => unreachable!("shift and division have dedicated emitters"),
        }
    }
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
    /// Branch on (a & b) without materializing the masked value.
    MaskJmp(V, Val, bool, usize),
    Ret(Option<Val>),
    FNeg(V, V),
    IToF(V, V),
    FToI(V, V),
    FBin(FOp, V, Val, Val),
    // Only made by `opt.rs`:
    LoadX(Conv, V, Mem),
    ArithMem(AOp, V, V, Mem),
    CmpMemJmp(Conv, Mem, i32, bool, usize),
    StoreX(Conv, Mem, Val),
    /// Jump if the comparison's truth equals the flag.
    FCmpJmp(FOp, V, V, bool, usize),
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
    s.lines().any(|line| line.split_whitespace().next().is_some_and(|op| op.eq_ignore_ascii_case("call")))
}

fn asm_memory_call_address(target: &str) -> bool {
    let Some(addr) = target.strip_prefix("qword ptr ").unwrap_or(target)
        .strip_prefix('[').and_then(|s| s.strip_suffix(']')) else { return false; };
    let addr: String = addr.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    // A translated MOV reg,&Function is LEA reg,[rip + symbol]. Its
    // address never depends on the caller's stack layout.
    if let Some(label) = addr.strip_prefix("rip+") {
        return !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.'));
    }
    let regs: Vec<&str> = REGS.iter().chain(SCRATCH.iter()).map(|names| names[0]).collect();
    regs.iter().copied().chain(["rbp"]).any(|base| {
        let Some(mut rest) = addr.strip_prefix(base) else { return false; };
        if let Some(after_plus) = rest.strip_prefix('+')
            && let Some(after_index) = regs.iter().filter_map(|reg| after_plus.strip_prefix(reg))
                .find(|tail| tail.is_empty() || tail.starts_with(['*', '+', '-']))
        {
            rest = after_index;
            if let Some(after_scale) = rest.strip_prefix('*') {
                let Some(scale) = after_scale.chars().next() else { return false; };
                if !['1', '2', '4', '8'].contains(&scale) { return false; }
                rest = &after_scale[1..];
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

    /// Snapshot a register-backed variable only when a later expression
    /// writes that same variable. Address-taken variables already load into temps.
    fn snap<'e>(&mut self, v: Val, later: impl IntoIterator<Item = &'e Expr>) -> Val {
        if let Val::R(r) = v
            && r < self.nvars
            && later.into_iter().any(|e| self.writes_var(e, r))
        {
            return self.copy(v);
        }
        v
    }

    fn writes_var(&self, e: &Expr, r: V) -> bool {
        let mut written = false;
        visit(e, &mut |x| {
            if let Expr::Set { dest: Dest::Var { loc, .. }, .. } = x {
                written |= match loc {
                    Loc::Local(n) => *n == r as usize,
                    Loc::Param(i) => self.f.slots + *i == r as usize,
                    Loc::Global(_) => false,
                };
            }
        });
        written
    }

    /// Calls push right to left, with variadic arguments before fixed arguments.
    fn call_args(&mut self, args: &[Expr], fixed_after: &[Expr]) -> Vec<Val> {
        let mut values = Vec::with_capacity(args.len());
        for i in (0..args.len()).rev() {
            let v = self.expr(&args[i]);
            values.push(self.snap(v, args[..i].iter().chain(fixed_after)));
        }
        values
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
            Expr::FBin(op,a,b) => { let av=self.expr(a); let av=self.snap(av,[&**b]); let bv=self.expr(b); let av=self.reg(av); let bv=self.reg(bv); let t=self.tmp(); self.push(Op::FBin(*op,t,Val::R(av),Val::R(bv))); Val::R(t) }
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
                let lv = self.snap(lv, [&**r]);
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
                // Fold before large literals are materialized in a register.
                if let (Expr::Num(a), Expr::Num(b)) = (&**l, &**r)
                    && let Some(n) = fold(*op, *a, *b)
                {
                    return self.imm(n);
                }
                let lv = self.expr(l);
                let lv = self.snap(lv, [&**r]);
                let rv = self.expr(r);
                if *op == BinOp::Pow {
                    if let Val::I(n) = rv {
                        // Both operands have already been evaluated, even for x ` 0.
                        if n <= 0 {
                            return Val::I(1);
                        }
                        if let Val::I(base) = lv {
                            return self.imm((base as i64).wrapping_pow(n as u32));
                        }
                        // Start at the leading one bit, then square and multiply.
                        // Bound the expansion for large, dense exponents.
                        let bits = n.ilog2();
                        if bits + n.count_ones() - 1 <= 8 {
                            let base = self.reg(lv);
                            let mut result = base;
                            for bit in (0..bits).rev() {
                                let square = self.tmp();
                                self.push(Op::Arith(AOp::Mul, square, result, Val::R(result)));
                                result = square;
                                if n & (1 << bit) != 0 {
                                    result = self.tmp();
                                    self.push(Op::Arith(AOp::Mul, result, square, Val::R(base)));
                                }
                            }
                            return Val::R(result);
                        }
                    }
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
                // Both sides have run, including any calls and assignments.
                match (*op, rv) {
                    (BinOp::Add | BinOp::Sub | BinOp::BitOr | BinOp::BitXor, Val::I(0))
                    | (BinOp::Mul | BinOp::Div | BinOp::UDiv, Val::I(1))
                    | (BinOp::BitAnd, Val::I(-1)) => return lv,
                    (BinOp::Shl | BinOp::Shr | BinOp::UShr, Val::I(k)) if k & 63 == 0 => return lv,
                    (BinOp::Mul | BinOp::BitAnd, Val::I(0))
                    | (BinOp::Rem | BinOp::URem, Val::I(1)) => return Val::I(0),
                    (BinOp::BitOr, Val::I(-1)) => return Val::I(-1),
                    _ => {}
                }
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
                let d=self.expr(dst); let d=self.snap(d,[&**src]); let d=self.reg(d);
                let s=self.expr(src); let s=self.reg(s); let t=self.tmp(); self.push(Op::MemCopy(t,d,s,*size)); Val::R(t)
            }
            Expr::Call { name, args, pops } => {
                let args = self.call_args(args, &[]);
                let t = self.tmp();
                self.push(Op::Call { d: Some(t), name: name.clone(), args, pops: *pops });
                Val::R(t)
            }
            Expr::CallVar { name, args, extra, pops } => {
                let extra = self.call_args(extra, args);
                let args = self.call_args(args, &[]);
                let t = self.tmp();
                self.push(Op::CallVar { d: Some(t), name: name.clone(), args, extra, pops: *pops });
                Val::R(t)
            }
            Expr::CallPtr { target, args, extra } => {
                let target = self.expr(target);
                let target = self.snap(target, args.iter().chain(extra.iter().flatten()));
                let extra = extra.as_ref().map(|ex| self.call_args(ex, args));
                let args = self.call_args(args, &[]);
                let t = self.tmp();
                self.push(Op::CallPtr { d: Some(t), target, args, extra });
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
                let a = self.snap(a, [value]);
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
                let lv = self.snap(lv, [&**r]);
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
                    let v = self.snap(v, exprs[k + 1..].iter().copied());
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
        // Leave divide-by-zero and MIN / -1 for hardware to report.
        BinOp::Div => a.checked_div(b)?,
        BinOp::Rem => a.checked_rem(b)?,
        BinOp::UDiv => (a as u64).checked_div(b as u64)? as i64,
        BinOp::URem => (a as u64).checked_rem(b as u64)? as i64,
        BinOp::Shl => a.wrapping_shl(b as u32),
        BinOp::Shr => a.wrapping_shr(b as u32),
        BinOp::UShr => (a as u64).wrapping_shr(b as u32) as i64,
        BinOp::BitAnd => a & b,
        BinOp::BitOr => a | b,
        BinOp::BitXor => a ^ b,
        BinOp::Eq => (a == b) as i64,
        BinOp::Ne => (a != b) as i64,
        BinOp::Lt => (a < b) as i64,
        BinOp::Le => (a <= b) as i64,
        BinOp::Gt => (a > b) as i64,
        BinOp::Ge => (a >= b) as i64,
        BinOp::ULt => ((a as u64) < b as u64) as i64,
        BinOp::ULe => ((a as u64) <= b as u64) as i64,
        BinOp::UGt => (a as u64 > b as u64) as i64,
        BinOp::UGe => (a as u64 >= b as u64) as i64,
        BinOp::Pow => return None,
    })
}

// ---------------------------------------------------------------------------------------------
// Uses and definitions, dead code
// ---------------------------------------------------------------------------------------------

fn val_uses(v: &Val, out: &mut dyn FnMut(V)) {
    if let Val::R(r) = v {
        out(*r);
    }
}

fn visit_uses(op: &Op, read: &mut dyn FnMut(V)) {
    match op {
        Op::Imm(..)
        | Op::GLoad(..)
        | Op::GAddr(..)
        | Op::SymAddr(..)
        | Op::Str(..)
        | Op::FnAddr(..)
        | Op::LoadParam(..)
        | Op::LocalLoad(..)
        | Op::LocalAddr(..)
        | Op::ParamLoad(..)
        | Op::ParamAddr(..)
        | Op::ArgvPtr(..) => {}
        Op::Label(_)
        | Op::Jmp(_)
        | Op::CallLabel(_)
        | Op::SubEntry(_)
        | Op::RawRet
        | Op::Asm(_)
        | Op::TryEnter(_)
        | Op::TryExit
        | Op::TryCatch
        | Op::KTryEnter(..)
        | Op::KTryExit
        | Op::UnwindTry(_)
        | Op::Throw => {}
        Op::Mov(_, v) | Op::GStore(_, v) => val_uses(v, read),
        Op::Arith(_, _, a, b) | Op::SetCc(_, _, a, b) | Op::CmpJmp(_, a, b, _) | Op::MaskJmp(a, b, ..) => {
            read(*a);
            val_uses(b, read);
        }
        Op::Neg(_, s) | Op::Ext(_, _, s) | Op::Load(_, _, s) | Op::TestJmp(s, ..) => read(*s),
        Op::Store(_, a, v) => {
            read(*a);
            val_uses(v, read);
        }
        Op::Call { args, .. } => args.iter().for_each(|a| val_uses(a, read)),
        Op::CallVar { args, extra, .. } => args.iter().chain(extra).for_each(|a| val_uses(a, read)),
        Op::CallPtr { target, args, extra, .. } => {
            val_uses(target, read);
            args.iter().for_each(|a| val_uses(a, read));
            extra.iter().flatten().for_each(|a| val_uses(a, read));
        }
        Op::LocalStore(_, _, v) => val_uses(v, read),
        Op::ParamStore(_, _, v) => val_uses(v, read),
        Op::Print(ps) => {
            for p in ps {
                if let PieceOp::Int(v, _) | PieceOp::Str(v, _) | PieceOp::Char(v, _) | PieceOp::Float(v, _, _) = p {
                    read(*v);
                }
            }
        }
        Op::Ret(v) => v.iter().for_each(|a| val_uses(a, read)),
        Op::ExcStore(v) => val_uses(v, read),
        Op::MemCopy(_, d, s, _) => {
            read(*d);
            read(*s);
        }
        Op::FNeg(_, a) | Op::IToF(_, a) | Op::FToI(_, a) => read(*a),
        Op::FBin(_, _, a, b) => {
            val_uses(a, read);
            val_uses(b, read);
        }
        Op::ArithMem(_, _, a, m) => {
            read(*a);
            opt::mem_uses(m, read);
        }
        Op::LoadX(_, _, m) | Op::CmpMemJmp(_, m, ..) => opt::mem_uses(m, read),
        Op::StoreX(_, m, v) => {
            opt::mem_uses(m, read);
            val_uses(v, read);
        }
        Op::FCmpJmp(_, a, b, ..) => {
            read(*a);
            read(*b);
        }
    }
}

// Match either &Op or &mut Op so retargeting and liveness agree on the destination.
macro_rules! destination {
    ($op:expr) => {
        match $op {
            Op::Imm(d, _) | Op::Mov(d, _) | Op::Arith(_, d, ..) | Op::ArithMem(_, d, ..) | Op::Neg(d, _)
            | Op::SetCc(_, d, ..) | Op::Ext(_, d, _) | Op::Load(_, d, _) | Op::LoadX(_, d, _)
            | Op::GLoad(d, _) | Op::GAddr(d, _) | Op::SymAddr(d, _) | Op::Str(d, _) | Op::FnAddr(d, _)
            | Op::LoadParam(d, _) | Op::ArgvPtr(d, _) | Op::MemCopy(d, ..)
            | Op::ParamLoad(_, d, _) | Op::ParamAddr(d, _) | Op::LocalLoad(_, d, _) | Op::LocalAddr(d, _)
            | Op::FNeg(d, _) | Op::IToF(d, _) | Op::FToI(d, _) | Op::FBin(_, d, ..)
            | Op::Call { d: Some(d), .. } | Op::CallPtr { d: Some(d), .. } | Op::CallVar { d: Some(d), .. } => Some(d),
            _ => None,
        }
    };
}

fn def_mut(op: &mut Op) -> Option<&mut V> {
    destination!(op)
}

fn def(op: &Op) -> Option<V> {
    destination!(op).copied()
}

/// Drops operations whose result nothing reads (and the result of a call nobody uses).
fn dce(ops: &mut Vec<Op>, nv: usize) {
    loop {
        let mut cnt = vec![0u32; nv];
        for o in ops.iter() {
            visit_uses(o, &mut |u| cnt[u as usize] += 1);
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
/// `xmm2`-`xmm15`.
const XMMS: usize = 14;
const SCRATCH: [[&str; 4]; 3] = [["rax", "eax", "ax", "al"], ["rcx", "ecx", "cx", "cl"], ["rdx", "edx", "dx", "dl"]];

fn asm_reg_index(token: &str) -> Option<usize> {
    REGS.iter().position(|names| names.contains(&token))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Reg(usize),
    /// `xmm2` and up, counted from 0.
    Xmm(usize),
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

/// Does the code for `o` read its operands before it writes its result?
fn result_after_operands(o: &Op) -> bool {
    matches!(
        o,
        Op::Mov(..) | Op::Arith(..) | Op::ArithMem(..) | Op::Neg(..) | Op::SetCc(..) | Op::Ext(..) | Op::Load(..) | Op::LoadX(..)
            | Op::FNeg(..) | Op::IToF(..) | Op::FToI(..) | Op::FBin(..)
    )
}

fn bit(s: &[u64], i: usize) -> bool {
    s[i / 64] >> (i % 64) & 1 == 1
}
fn set(s: &mut [u64], i: usize) {
    s[i / 64] |= 1 << (i % 64);
}

/// Basic blocks, by the index of their first op, and the registers live at both ends of each.
struct Flow {
    starts: Vec<usize>,
    words: usize,
    live_in: Vec<u64>,
    live_out: Vec<u64>,
    /// For large functions, bit positions only for values read before
    /// definition in at least one block. Otherwise bit v denotes register v.
    registers: Option<Vec<usize>>,
}

impl Flow {
    fn end_of(&self, b: usize, n: usize) -> usize {
        self.starts.get(b + 1).copied().unwrap_or(n)
    }

    fn for_live(&self, sets: &[u64], b: usize, mut visit: impl FnMut(usize)) {
        for (w, &word) in sets[b * self.words..(b + 1) * self.words].iter().enumerate() {
            let mut left = word;
            while left != 0 {
                let i = w * 64 + left.trailing_zeros() as usize;
                visit(self.registers.as_ref().map_or(i, |regs| regs[i]));
                left &= left - 1;
            }
        }
    }
}

fn liveness(ops: &[Op], nv: usize) -> Flow {
    let n = ops.len();
    // Basic blocks.
    let mut leader = vec![false; n + 1];
    leader[0] = true;
    for (i, o) in ops.iter().enumerate() {
        match o {
            Op::Label(_) | Op::SubEntry(_) => leader[i] = true,
            Op::Jmp(_) | Op::CmpJmp(..) | Op::MaskJmp(..) | Op::CmpMemJmp(..) | Op::TestJmp(..) | Op::FCmpJmp(..) | Op::Ret(_) => leader[i + 1] = true,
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
    // A `try` body can be left for its handler at any call or `throw`, which are not ends of blocks:
    // what the handler reads is live throughout the blocks of the body. TempleOS's own handlers
    // return to where the body ends.
    let mut handlers: Vec<Vec<usize>> = vec![Vec::new(); nb];
    let mut resumes: Vec<usize> = Vec::new();
    let mut active: Vec<usize> = Vec::new();
    for b in 0..nb {
        handlers[b].extend(&active);
        for o in &ops[starts[b]..end_of(b)] {
            match o {
                Op::TryEnter(catch) | Op::KTryEnter(catch, _) => {
                    active.push(by_label[catch]);
                    handlers[b].push(by_label[catch]);
                    if let Op::KTryEnter(_, untry) = o {
                        resumes.push(by_label[untry]);
                    }
                }
                Op::TryExit | Op::KTryExit => {
                    active.pop();
                }
                _ => {}
            }
        }
    }
    let succ: Vec<Vec<usize>> = (0..nb)
        .map(|b| {
            let next = (b + 1 < nb).then_some(b + 1);
            let mut out: Vec<usize> = match &ops[end_of(b) - 1] {
                Op::Jmp(l) => vec![by_label[l]],
                Op::CmpJmp(.., l) | Op::MaskJmp(.., l) | Op::CmpMemJmp(.., l) | Op::TestJmp(_, _, l) | Op::FCmpJmp(.., l) => [Some(by_label[l]), next].into_iter().flatten().collect(),
                Op::Ret(_) => vec![],
                _ => next.into_iter().collect(),
            };
            for o in &ops[starts[b]..end_of(b)] {
                match o {
                    Op::CallLabel(l) => out.extend(sub_entry.get(l)),
                    Op::RawRet => out.extend(call_blocks.iter().chain(&resumes)),
                    _ => {}
                }
            }
            out
        })
        .collect();
    // A temporary defined before every read in its block cannot be live
    // across an edge. Avoid a blocks × temporaries matrix for large functions.
    let mut slots = Vec::new();
    let mut registers = None;
    if nv > 64 && nb > 8 {
        slots.resize(nv, usize::MAX);
        let mut regs = Vec::new();
        let mut defined = vec![usize::MAX; nv];
        for b in 0..nb {
            for o in &ops[starts[b]..end_of(b)] {
                visit_uses(o, &mut |v| {
                    let i = v as usize;
                    if defined[i] != b && slots[i] == usize::MAX {
                        slots[i] = regs.len();
                        regs.push(i);
                    }
                });
                if let Some(d) = def(o) {
                    defined[d as usize] = b;
                }
            }
        }
        registers = Some(regs);
    }
    let count = registers.as_ref().map_or(nv, Vec::len);
    let nw = count.div_ceil(64);
    let slot = |v: V| slots.get(v as usize).copied().unwrap_or(v as usize);
    let mut gen_ = vec![0u64; nw * nb];
    let mut kill = vec![0u64; nw * nb];
    for b in 0..nb {
        let row = b * nw..(b + 1) * nw;
        let gen_row = &mut gen_[row.clone()];
        let kill_row = &mut kill[row];
        for o in &ops[starts[b]..end_of(b)] {
            visit_uses(o, &mut |u| {
                let i = slot(u);
                if i < count && !bit(kill_row, i) {
                    set(gen_row, i);
                }
            });
            if let Some(d) = def(o)
                && slot(d) < count
            {
                set(kill_row, slot(d));
            }
        }
    }
    let mut live_in = vec![0u64; nw * nb];
    let mut live_out = vec![0u64; nw * nb];
    loop {
        let mut changed = false;
        for b in (0..nb).rev() {
            // Starting from empty sets, liveness only grows. Accumulate successor
            // bits in place. Only live-in changes can affect a predecessor.
            let out = &mut live_out[b * nw..(b + 1) * nw];
            for &s in &succ[b] {
                for (word, input) in out.iter_mut().zip(&live_in[s * nw..(s + 1) * nw]) {
                    *word |= input;
                }
            }
            for (w, &word) in out.iter().enumerate() {
                let i = b * nw + w;
                let input = live_in[i] | gen_[i] | (word & !kill[i]);
                changed |= input != live_in[i];
                live_in[i] = input;
            }
            for &h in &handlers[b] {
                for w in 0..nw {
                    let read = live_in[h * nw + w];
                    changed |= read & !live_in[b * nw + w] != 0;
                    live_in[b * nw + w] |= read;
                    live_out[b * nw + w] |= read;
                }
            }
        }
        if !changed {
            break;
        }
    }
    Flow { starts, words: nw, live_in, live_out, registers }
}

fn alloc(ops: &[Op], nv: usize, force_stack: bool) -> Alloc {
    let n = ops.len();
    let flow = liveness(ops, nv);
    let plain = opt::plain(ops);
    // What keeping each register on the stack would cost: its uses, those in loops counting more.
    let mut cost = vec![0u64; nv];
    for (o, depth) in ops.iter().zip(opt::depths(ops)) {
        let c = 1 << (3 * depth.min(8));
        let mut charge = |v: V| cost[v as usize] += c;
        visit_uses(o, &mut charge);
        if let Some(d) = def(o) {
            charge(d);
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
    for b in 0..flow.starts.len() {
        flow.for_live(&flow.live_in, b, |v| touch(v, flow.starts[b]));
        flow.for_live(&flow.live_out, b, |v| touch(v, flow.end_of(b, n) - 1));
    }
    for (i, o) in ops.iter().enumerate() {
        visit_uses(o, &mut |u| touch(u as usize, i));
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
    // The same for the XMM registers, all of which a call loses. (Exceptions and `asm` too.)
    let float = if plain && !force_stack { opt::float_class(ops, nv) } else { vec![false; nv] };
    let mut lost = vec![0usize; n + 1];
    for (i, o) in ops.iter().enumerate() {
        lost[i + 1] = lost[i] + opt::clobbers_xmm(o) as usize;
    }
    let in_xmm = |v: usize, (a, z): (usize, usize)| {
        float[v] && lost[z].saturating_sub(lost[a + (def(&ops[a]) == Some(v as V)) as usize]) == 0
    };
    // Linear scan.
    let mut order: Vec<usize> = (0..nv).filter(|&v| span[v].is_some()).collect();
    order.sort_by_key(|&v| span[v].unwrap().0);
    let mut place = vec![Place::Stack(usize::MAX); nv];
    let mut free = [true; REGS.len()];
    let mut free_xmm = [true; XMMS];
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
    // By cost for each op the register would be taken.
    let dearer = |a: usize, b: usize| {
        let len = |v: usize| span[v].map_or(1, |(s, e)| (e - s + 1) as u128);
        (cost[a] as u128 * len(b)).cmp(&(cost[b] as u128 * len(a)))
    };
    let mut active: Vec<usize> = Vec::new();
    for &v in &order {
        if force_stack { continue; }
        let (start, end) = span[v].unwrap();
        // An operand that is read for the last time can hand its register to the result.
        let shares = def(&ops[start]) == Some(v as V) && result_after_operands(&ops[start]);
        let mut handed = Vec::new();
        active.retain(|&w| {
            let last = span[w].unwrap().1;
            if last > start || last == start && !shares {
                return true;
            }
            match place[w] {
                Place::Reg(r) => free[r] = true,
                Place::Xmm(x) => free_xmm[x] = true,
                Place::Stack(_) => {}
            }
            if last == start {
                handed.push((w as V, place[w]));
            }
            false
        });
        // The first operand's is best: then nothing needs to be moved.
        let mut operand = None;
        if !handed.is_empty() {
            visit_uses(&ops[start], &mut |u| { operand.get_or_insert(u); });
        }
        let first = operand.and_then(|u| handed.iter().find(|h| h.0 == u)).map(|h| h.1);
        if in_xmm(v, (start, end)) {
            let hint = first.and_then(|p| if let Place::Xmm(x) = p { Some(x) } else { None });
            if let Some(x) = hint.or_else(|| (0..XMMS).find(|&x| free_xmm[x])) {
                free_xmm[x] = false;
                place[v] = Place::Xmm(x);
                active.push(v);
                continue;
            }
            let victim = active.iter().copied().filter(|&w| matches!(place[w], Place::Xmm(_))).min_by(|&a, &b| dearer(a, b));
            if let Some(w) = victim
                && dearer(w, v).is_lt()
            {
                place[v] = std::mem::replace(&mut place[w], Place::Stack(usize::MAX));
                active.retain(|&x| x != w);
                active.push(v);
            }
            continue;
        }
        let lo = if crosses[v] { NCLOBBER } else { 0 };
        let hint = first.and_then(|p| if let Place::Reg(r) = p { Some(r) } else { None }).filter(|&r| r >= lo && free[r]);
        if let Some(r) = hint.or_else(|| (lo..REGS.len()).find(|&r| free[r])) {
            free[r] = false;
            place[v] = Place::Reg(r);
            active.push(v);
            continue;
        }
        // No register is free: the one that is cheapest to keep in memory goes to the stack.
        let victim = active
            .iter()
            .copied()
            .filter(|&w| matches!(place[w], Place::Reg(r) if r >= lo))
            .min_by(|&a, &b| dearer(a, b));
        if let Some(w) = victim
            && dearer(w, v).is_lt()
        {
            place[v] = std::mem::replace(&mut place[w], Place::Stack(usize::MAX));
            active.retain(|&x| x != w);
            active.push(v);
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

/// The multiplier and shift for signed division by `d` >= 3 (Hacker's Delight, 10-1).
fn magic(d: i64) -> (i64, u32) {
    let d = d as u128;
    let half = 1u128 << 63;
    let nc = half - 1 - half % d;
    let mut p = 64;
    while (1u128 << p) <= nc * (d - (1u128 << p) % d) {
        p += 1;
    }
    let m = ((1u128 << p) + d - (1u128 << p) % d) / d;
    (m as u64 as i64, p - 64)
}

/// Multiplier and shift for a non-power-of-two unsigned divisor (2 < d < 2^31).
/// Rounding 2^(64+s)/d up is exact for every u64 dividend if the excess
/// m*d - 2^(64+s) is at most 2^s. Otherwise one more bit always suffices.
fn unsigned_magic(d: u64) -> (u128, u32) {
    let mut s = d.ilog2();
    let scale = 1u128 << (64 + s);
    let d = d as u128;
    let mut m = scale.div_ceil(d);
    if m * d - scale > 1 << s {
        s += 1;
        m = (scale * 2).div_ceil(d);
    }
    let trim = m.trailing_zeros().min(s);
    (m >> trim, s - trim)
}

struct Em<'a> {
    place: &'a [Place],
    span: &'a [Option<(usize, usize)>],
    out: String,
    uid: usize,
    spill_base: usize,
    frameless: bool,
    /// The preceding instruction left ZF equal to (register == 0).
    zero_flag: Option<V>,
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
    fn param(&self, k: usize) -> String {
        if self.frameless {
            format!("[rsp + {}]", 8 + 8 * k)
        } else {
            format!("[rbp + {}]", 16 + 8 * k)
        }
    }
    fn slot(k: usize) -> String {
        format!("[rbp - {}]", 8 * (k + 1))
    }
    /// A 64-bit operand: a register or a stack slot.
    fn o(&self, v: V) -> String {
        match self.place[v as usize] {
            Place::Reg(r) => REGS[r][0].to_string(),
            Place::Xmm(x) => format!("xmm{}", x + 2),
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
            Place::Xmm(_) => unreachable!("only 64-bit values are in XMM registers"),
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
            Place::Xmm(_) | Place::Stack(_) => "rax".into(),
        }
    }
    /// Store a result computed in `rd` (a no-op unless it lives on the stack).
    fn fin(&mut self, d: V, rd: &str) {
        match self.place[d as usize] {
            Place::Stack(k) => self.line(&format!("mov qword ptr {}, {rd}", Self::slot(self.spill_base + k))),
            Place::Xmm(_) => {
                let o = self.o(d);
                self.line(&format!("movq {o}, {rd}"));
            }
            Place::Reg(_) => {}
        }
    }
    /// A register holding `v`: its own, or rax/rcx loaded from the stack.
    fn in_reg(&mut self, v: V, scratch: &str) -> String {
        if self.is_reg(v) {
            self.o(v)
        } else {
            let o = self.o(v);
            let mv = if self.is_xmm(v) { "movq" } else { "mov" };
            self.line(&format!("{mv} {scratch}, {o}"));
            scratch.to_string()
        }
    }
    fn mov_to(&mut self, d: V, src: &str) {
        let o = self.o(d);
        if o != src {
            let mv = if self.is_xmm(d) { "movq" } else { "mov" };
            self.line(&format!("{mv} {o}, {src}"));
        }
    }
    fn is_xmm(&self, v: V) -> bool {
        matches!(self.place[v as usize], Place::Xmm(_))
    }
    /// The float `v` as the source of an SSE instruction: an XMM register or a stack slot.
    fn fsrc(&mut self, v: V, scratch: &str) -> String {
        let o = self.o(v);
        if !self.is_reg(v) {
            return o;
        }
        self.line(&format!("movq {scratch}, {o}"));
        scratch.to_string()
    }
    /// The float `v` in an XMM register: its own, or `scratch`.
    fn freg(&mut self, v: V, scratch: &str) -> String {
        let o = self.fsrc(v, scratch);
        if o.starts_with("xmm") {
            return o;
        }
        self.line(&format!("movsd {scratch}, {o}"));
        scratch.to_string()
    }
    fn fmov(&mut self, dst: &str, src: &str) {
        if dst != src {
            let mv = if src.starts_with("xmm") { "movaps" } else { "movsd" };
            self.line(&format!("{mv} {dst}, {src}"));
        }
    }
    /// Where to compute a float: its XMM register, or xmm0.
    fn fdef(&self, d: V) -> String {
        if self.is_xmm(d) { self.o(d) } else { "xmm0".into() }
    }
    /// Store a float computed in `fdef(d)`.
    fn ffin(&mut self, d: V) {
        let o = self.o(d);
        match self.place[d as usize] {
            Place::Reg(_) => self.line(&format!("movq {o}, xmm0")),
            Place::Stack(_) => self.line(&format!("movsd {o}, xmm0")),
            Place::Xmm(_) => {}
        }
    }
    fn push_val(&mut self, v: Val) {
        let s = match v {
            Val::R(r) if self.is_xmm(r) => self.in_reg(r, "rax"),
            v => self.vo(v),
        };
        self.line(&format!("push {s}"));
    }
    /// The address `m`, with registers on the stack loaded into rax and rdx.
    fn mem(&mut self, m: &Mem) -> String {
        let mut parts = Vec::new();
        match &m.base {
            Base::None => {}
            Base::R(r) => parts.push(self.in_reg(*r, "rax")),
            Base::Sym(s) => parts.push(format!("rip + hc_{s}")),
        }
        if let Some((r, k)) = m.index {
            let r = self.in_reg(r, "rdx");
            parts.push(if k == 1 { r } else { format!("{r}*{k}") });
        }
        let at = parts.join(" + ");
        match m.disp {
            0 => format!("[{at}]"),
            n if n < 0 => format!("[{at} - {}]", -(n as i64)),
            n => format!("[{at} + {n}]"),
        }
    }
    /// `d = *(conv *)at`
    fn load(&mut self, conv: Conv, d: V, at: &str) {
        if self.is_xmm(d) {
            let o = self.o(d);
            self.line(&format!("movsd {o}, qword ptr {at}"));
            return;
        }
        let rd = self.def_reg(d);
        self.line(&match conv {
            Conv::I8 => format!("movsx {rd}, byte ptr {at}"),
            Conv::U8 => format!("movzx {}, byte ptr {at}", sub(&rd, 4)),
            Conv::I16 => format!("movsx {rd}, word ptr {at}"),
            Conv::U16 => format!("movzx {}, word ptr {at}", sub(&rd, 4)),
            Conv::I32 => format!("movsxd {rd}, dword ptr {at}"),
            Conv::U32 => format!("mov {}, dword ptr {at}", sub(&rd, 4)),
            Conv::I64 => format!("mov {rd}, qword ptr {at}"),
        });
        self.fin(d, &rd);
    }
    /// `*(conv *)at = v`
    fn store(&mut self, conv: Conv, at: &str, v: Val) {
        let size = conv.size();
        let src = match v {
            Val::R(r) if self.is_xmm(r) => {
                let o = self.o(r);
                self.line(&format!("movsd qword ptr {at}, {o}"));
                return;
            }
            Val::R(r) => sub(&self.in_reg(r, "rcx"), size).to_string(),
            // The built-in assembler has no 16-bit immediate store: go through cx.
            Val::I(n) if size == 2 => {
                self.line(&format!("mov ecx, {}", n as u16));
                "cx".to_string()
            }
            Val::I(n) => match size {
                1 => (n as i8).to_string(),
                _ => n.to_string(),
            },
        };
        self.line(&format!("mov {} {at}, {src}", ptr(size)));
    }
    fn label(&self, l: usize) -> String {
        format!(".Li{}_{l}", self.uid)
    }

    fn cmp(&mut self, cc: Cc, a: V, b: Val, zf: Option<V>) {
        if zf == Some(a) && b == Val::I(0) && matches!(cc, Cc::E | Cc::Ne) {
            return;
        }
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

    /// Sets the flags so that `a op b` is "above" (`<`, `>`), "above or equal" or "equal".
    fn fcmp(&mut self, op: FOp, a: V, b: V) {
        let (a, b) = if matches!(op, FOp::Lt | FOp::Le) { (b, a) } else { (a, b) };
        let ao = self.freg(a, "xmm0");
        let bo = self.fsrc(b, "xmm1");
        self.line(&format!("ucomisd {ao}, {bo}"));
    }

    /// Division by a constant that is at least 2, without `div`. The result is left for `mov_to`.
    fn div_const(&mut self, op: AOp, a: V, n: i64) -> &'static str {
        let ao = self.o(a);
        let shift = n.trailing_zeros();
        let power = n.count_ones() == 1;
        match op {
            AOp::UDiv | AOp::URem if power => {
                self.line(&format!("mov rax, {ao}"));
                self.line(&if op == AOp::UDiv { format!("shr rax, {shift}") } else { format!("and rax, {}", n - 1) });
                return "rax";
            }
            AOp::Div | AOp::Rem if power => {
                // A negative number is first moved up by n - 1, as the quotient rounds to 0.
                self.line(&format!("mov rax, {ao}"));
                self.line("cqo");
                self.line(&format!("shr rdx, {}", 64 - shift));
                self.line("add rax, rdx");
                if op == AOp::Div {
                    self.line(&format!("sar rax, {shift}"));
                } else {
                    self.line(&format!("and rax, {}", n - 1));
                    self.line("sub rax, rdx");
                }
                return "rax";
            }
            // Multiply by 2^k / n and keep the high half (Hacker's Delight, chapter 10).
            AOp::Div | AOp::Rem => {
                let (m, s) = magic(n);
                self.line(&format!("mov rax, {m}"));
                self.line(&format!("imul {ao}"));
                if m < 0 {
                    self.line(&format!("add rdx, {ao}"));
                }
                self.line(&format!("mov rax, {ao}"));
                self.line("shr rax, 63");
                if s > 0 {
                    self.line(&format!("sar rdx, {s}"));
                }
                self.line("add rax, rdx");
            }
            _ => {
                let (m, s) = unsigned_magic(n as u64);
                self.line(&format!("mov rax, {}", m as i64));
                self.line(&format!("mul {ao}"));
                if m <= u64::MAX as u128 {
                    if s != 0 {
                        self.line(&format!("shr rdx, {s}"));
                    }
                    if op == AOp::UDiv {
                        return "rdx";
                    }
                    self.line("mov rax, rdx");
                } else {
                    // The implicit 65th bit adds the dividend to the high product.
                    // Average without overflow, consuming one bit of the shift.
                    self.line(&format!("mov rax, {ao}"));
                    self.line("sub rax, rdx");
                    self.line("shr rax, 1");
                    self.line("add rax, rdx");
                    self.line(&format!("shr rax, {}", s - 1));
                }
            }
        }
        if matches!(op, AOp::Div | AOp::UDiv) {
            return "rax";
        }
        self.line(&format!("imul rdx, rax, {n}"));
        self.line(&format!("mov rax, {ao}"));
        self.line("sub rax, rdx");
        "rax"
    }

    fn arith(&mut self, op: AOp, d: V, a: V, b: Val) {
        match op {
            // Leave -1 to IDIV: MIN / -1 must still raise a divide exception.
            // A negative divisor changes only the quotient's sign.
            AOp::Div | AOp::Rem if matches!(b, Val::I(..=-2)) => {
                let Val::I(n) = b else { unreachable!() };
                let res = self.div_const(op, a, -(n as i64));
                if op == AOp::Div {
                    self.line("neg rax");
                }
                self.mov_to(d, res);
            }
            AOp::Div | AOp::Rem | AOp::UDiv | AOp::URem if matches!(b, Val::I(n) if n >= 2) => {
                let Val::I(n) = b else { unreachable!() };
                let res = self.div_const(op, a, n as i64);
                self.mov_to(d, res);
            }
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
                // Shifting by a multiple of 64 leaves the flags unchanged.
                if matches!(b, Val::I(n) if n & 63 != 0) {
                    self.zero_flag = Some(d);
                }
                self.fin(d, &rd);
            }
            _ => {
                let mn = op.mnemonic();
                let rd = self.def_reg(d);
                let mut ao = self.o(a);
                let mut bo = self.vo(b);
                if let (AOp::Mul, Val::I(n)) = (op, b)
                    && (n > 1 && n.count_ones() == 1 || matches!(n, 3 | 5 | 9) && self.is_reg(a))
                {
                    if n.count_ones() == 1 {
                        if rd != ao {
                            self.line(&format!("mov {rd}, {ao}"));
                        }
                        self.line(&format!("shl {rd}, {}", n.trailing_zeros()));
                    } else {
                        self.line(&format!("lea {rd}, [{ao} + {ao}*{}]", n - 1));
                    }
                    self.fin(d, &rd);
                    return;
                }
                if op == AOp::Add && rd != ao && rd != bo && self.is_reg(a) && !matches!(b, Val::R(r) if !self.is_reg(r)) {
                    self.line(&format!("lea {rd}, [{ao} + {bo}]"));
                    self.fin(d, &rd);
                    return;
                }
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
                        self.line(&format!("neg {rd}"));
                        self.line(&format!("add {rd}, {ao}"));
                        self.zero_flag = Some(d);
                        self.fin(d, &rd);
                        return;
                    } else {
                        std::mem::swap(&mut ao, &mut bo);
                    }
                }
                if rd != ao {
                    self.line(&format!("mov {rd}, {ao}"));
                }
                self.line(&format!("{mn} {rd}, {bo}"));
                if op != AOp::Mul {
                    self.zero_flag = Some(d);
                }
                self.fin(d, &rd);
            }
        }
    }

    fn op(&mut self, i: usize, ops: &[Op], strs: &mut dyn FnMut(&[u8]) -> String) {
        // Consume once, including at labels where other control paths can join.
        let zf = self.zero_flag.take();
        match &ops[i] {
            Op::Imm(d, n) => self.imm(*d, *n),
            Op::Mov(d, Val::I(n)) => self.imm(*d, *n as i64),
            Op::Mov(d, Val::R(s)) => {
                let so = self.o(*s);
                if self.is_xmm(*d) {
                    let o = self.o(*d);
                    if self.is_reg(*s) {
                        self.line(&format!("movq {o}, {so}"));
                    } else {
                        self.fmov(&o, &so);
                    }
                } else if self.is_xmm(*s) {
                    let mv = if self.is_reg(*d) { "movq" } else { "movsd" };
                    let o = self.o(*d);
                    self.line(&format!("{mv} {o}, {so}"));
                } else if self.is_reg(*d) || self.is_reg(*s) {
                    self.mov_to(*d, &so);
                } else if self.o(*d) != so {
                    self.line(&format!("mov rax, {so}"));
                    self.fin(*d, "rax");
                }
            }
            Op::Arith(op, d, a, b) => self.arith(*op, *d, *a, *b),
            Op::ArithMem(op, d, a, m) => {
                // The allocator can hand the destination a dying address register.
                // Keep it intact until the load. mem() reserves RAX and RDX.
                let at = self.mem(m);
                let mut rd = self.o(*d);
                let mut overlap = false;
                opt::mem_uses(m, &mut |v| overlap |= self.place[v as usize] == self.place[*d as usize]);
                if overlap || !self.is_reg(*d) {
                    rd = "rcx".into();
                }
                let src = self.o(*a);
                if rd != src {
                    self.line(&format!("mov {rd}, {src}"));
                }
                self.line(&format!("{} {rd}, qword ptr {at}", op.mnemonic()));
                if *op != AOp::Mul {
                    self.zero_flag = Some(*d);
                }
                self.mov_to(*d, &rd);
            }
            Op::CmpMemJmp(conv, m, n, nz, l) => {
                let at = self.mem(m);
                self.line(&format!("cmp {} {at}, {n}", ptr(conv.size())));
                self.line(&format!("j{} {}", if *nz { "ne" } else { "e" }, self.label(*l)));
            }
            Op::Neg(d, s) => {
                let rd = self.def_reg(*d);
                let so = self.o(*s);
                if rd != so {
                    self.line(&format!("mov {rd}, {so}"));
                }
                self.line(&format!("neg {rd}"));
                self.zero_flag = Some(*d);
                self.fin(*d, &rd);
            }
            Op::SetCc(cc, d, a, b) => {
                self.cmp(*cc, *a, *b, zf);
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
                self.load(*conv, *d, &format!("[{ar}]"));
            }
            Op::Store(conv, a, v) => {
                let ar = self.in_reg(*a, "rax");
                self.store(*conv, &format!("[{ar}]"), *v);
            }
            Op::LoadX(conv, d, m) => {
                let at = self.mem(m);
                self.load(*conv, *d, &at);
            }
            Op::StoreX(conv, m, v) => {
                let at = self.mem(m);
                self.store(*conv, &at, *v);
            }
            Op::GLoad(d, sym) => {
                self.load(Conv::I64, *d, &format!("[rip + hc_{sym}]"));
            }
            Op::GStore(sym, v) => match v {
                Val::I(n) => self.line(&format!("mov qword ptr [rip + hc_{sym}], {n}")),
                Val::R(_) => self.store(Conv::I64, &format!("[rip + hc_{sym}]"), *v),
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
                self.load(Conv::I64, *d, &self.param(*k));
            }
            Op::LocalLoad(c, d, n) => self.load(*c, *d, &Self::slot(*n)),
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
            Op::ParamLoad(c, d, n) => self.load(*c, *d, &self.param(*n)),
            Op::ParamStore(c,n,v) => {
                let addr = self.param(*n);
                match v { Val::I(k) if c.size()!=8=>self.line(&format!("mov {} {addr}, {k}",ptr(c.size()))),Val::I(k) if fits(*k as i64)=>self.line(&format!("mov qword ptr {addr}, {k}")),Val::I(k)=>{self.line(&format!("mov rax, {k}"));self.line(&format!("mov qword ptr {addr}, rax"));},Val::R(r)=>{let ro=self.in_reg(*r,"rax");self.line(&format!("mov {} {addr}, {}",ptr(c.size()),sub(&ro,c.size())));}}
            }
            Op::ParamAddr(d, n) | Op::ArgvPtr(d, n) => {
                let rd = self.def_reg(*d);
                self.line(&format!("lea {rd}, {}", self.param(*n)));
                self.fin(*d, &rd);
            }
            Op::Call { d, name, args, pops } => {
                self.snapshot_try_regs();
                for a in args {
                    self.push_val(*a);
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
                for a in extra { self.push_val(*a); }
                self.line(&format!("push {}",extra.len()));
                for a in args { self.push_val(*a); }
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
                if let Some(extra)=extra { for a in extra {self.push_val(*a);} self.line(&format!("push {}",extra.len())); }
                for a in args { self.push_val(*a); }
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
                if opt::falls_to(ops, i + 1, *l) {
                    return;
                }
                let s = self.label(*l);
                self.line(&format!("jmp {s}"));
            }
            Op::CmpJmp(cc, a, b, l) => {
                self.cmp(*cc, *a, *b, zf);
                let s = self.label(*l);
                self.line(&format!("j{} {s}", cc.name()));
            }
            Op::MaskJmp(a, b, nz, l) => {
                // TEST requires a register or immediate on the right. A negative
                // immediate must sign-extend to include bits 32 through 63.
                let (left, right) = match *b {
                    Val::I(n) => {
                        let size = match n { 0..=255 => 1, 256.. => 4, _ => 8 };
                        (self.sized(*a, size), n.to_string())
                    }
                    Val::R(r) if self.is_reg(*a) => (self.o(r), self.o(*a)),
                    Val::R(r) => (self.o(*a), self.in_reg(r, "rax")),
                };
                self.line(&format!("test {left}, {right}"));
                let s = self.label(*l);
                self.line(&format!("j{} {s}", if *nz { "nz" } else { "z" }));
            }
            Op::TestJmp(v, nz, l) => {
                self.cmp(Cc::E, *v, Val::I(0), zf);
                let s = self.label(*l);
                self.line(&format!("j{} {s}", if *nz { "nz" } else { "z" }));
            }
            Op::FNeg(d, a) => {
                let ao = self.in_reg(*a, "rax");
                let rd = self.def_reg(*d);
                if rd != ao {
                    self.line(&format!("mov {rd}, {ao}"));
                }
                self.line(&format!("btc {rd}, 63"));
                self.fin(*d, &rd);
            }
            Op::IToF(d, a) => {
                let ao = self.in_reg(*a, "rax");
                let fd = self.fdef(*d);
                // It leaves the upper half alone: clear it, or it waits for the register's old value.
                self.line(&format!("xorps {fd}, {fd}"));
                self.line(&format!("cvtsi2sd {fd}, {ao}"));
                self.ffin(*d);
            }
            Op::FToI(d, a) => {
                let ao = self.freg(*a, "xmm0");
                let rd = self.def_reg(*d);
                self.line(&format!("cvttsd2si {rd}, {ao}"));
                self.fin(*d, &rd);
            }
            Op::FBin(op, d, a, b) => {
                let (Val::R(a), Val::R(b)) = (*a, *b) else { unreachable!() };
                let ins = match op {
                    FOp::Add => Some("addsd"),
                    FOp::Sub => Some("subsd"),
                    FOp::Mul => Some("mulsd"),
                    FOp::Div => Some("divsd"),
                    _ => None,
                };
                if *op == FOp::Rem {
                    // x87 FPREM computes the same remainder as the legacy backend.
                    self.push_val(Val::R(b));
                    self.push_val(Val::R(a));
                    self.line("fld qword ptr [rsp + 8]");
                    self.line("fld qword ptr [rsp]");
                    let again = format!(".Lfprem{}_{}", self.uid, i);
                    writeln!(self.out, "{again}:").unwrap();
                    for s in ["fprem", "fnstsw ax", "test eax, 0x400"] {
                        self.line(s);
                    }
                    self.line(&format!("jnz {again}"));
                    for s in ["fstp qword ptr [rsp]", "fstp st(0)", "pop rax", "add rsp, 8"] {
                        self.line(s);
                    }
                    self.mov_to(*d, "rax");
                } else if let Some(ins) = ins {
                    let fd = self.fdef(*d);
                    let (mut a, mut b) = (a, b);
                    if self.o(b) == fd && self.o(a) != fd && matches!(op, FOp::Add | FOp::Mul) {
                        std::mem::swap(&mut a, &mut b);
                    }
                    let mut bo = self.fsrc(b, "xmm1");
                    if bo == fd && self.o(a) != fd {
                        self.fmov("xmm1", &bo);
                        bo = "xmm1".into();
                    }
                    let ao = self.fsrc(a, &fd);
                    self.fmov(&fd, &ao);
                    self.line(&format!("{ins} {fd}, {bo}"));
                    self.ffin(*d);
                } else {
                    self.fcmp(*op, a, b);
                    match op {
                        FOp::Lt | FOp::Gt => self.line("seta al"),
                        FOp::Le | FOp::Ge => self.line("setae al"),
                        FOp::Eq => {
                            self.line("sete al");
                            self.line("setnp cl");
                            self.line("and al, cl");
                        }
                        _ => {
                            self.line("setne al");
                            self.line("setp cl");
                            self.line("or al, cl");
                        }
                    }
                    self.line("movzx eax, al");
                    self.mov_to(*d, "rax");
                }
            }
            Op::FCmpJmp(op, a, b, when, l) => {
                self.fcmp(*op, *a, *b);
                let to = self.label(*l);
                // An unordered comparison (NaN) sets ZF, PF and CF: only `!=` holds.
                match (op, when) {
                    (FOp::Lt | FOp::Gt, true) => self.line(&format!("ja {to}")),
                    (FOp::Lt | FOp::Gt, false) => self.line(&format!("jbe {to}")),
                    (FOp::Le | FOp::Ge, true) => self.line(&format!("jae {to}")),
                    (FOp::Le | FOp::Ge, false) => self.line(&format!("jb {to}")),
                    (FOp::Eq, false) | (_, true) if *op != FOp::Eq || !when => {
                        self.line(&format!("jne {to}"));
                        self.line(&format!("jp {to}"));
                    }
                    _ => {
                        let skip = format!(".Lunord{}_{i}", self.uid);
                        self.line(&format!("jp {skip}"));
                        self.line(&format!("je {to}"));
                        writeln!(self.out, "{skip}:").unwrap();
                    }
                }
            }
            Op::Ret(v) => {
                match v {
                    Some(Val::I(0)) => self.line("xor eax, eax"),
                    Some(Val::I(n)) => self.line(&format!("mov rax, {n}")),
                    Some(Val::R(r)) => {
                        let o = self.in_reg(*r, "rax");
                        if o != "rax" {
                            self.line(&format!("mov rax, {o}"));
                        }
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
            Place::Xmm(x) if n == 0 => self.line(&format!("xorps xmm{0}, xmm{0}", x + 2)),
            Place::Xmm(x) => {
                self.line(&format!("mov rax, {n}"));
                self.line(&format!("movq xmm{}, rax", x + 2));
            }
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
    let (mut ops, mut nv, local_space) = lower(f, registrations, kexc)?;
    let plain = opt::plain(&ops);
    if plain {
        opt::optimize(&mut ops, &mut nv, f.slots + f.params);
    }
    // TempleOS restores the registers saved at SysTry entry before running a catch block.
    // Keep virtual values in the frame so writes made inside the try remain visible there.
    // SysTry calls SaveExceptRegs to capture its caller's registers. Its own values must not
    // occupy those registers before that call, or a throw restores the wrong caller state.
    let a = alloc(&ops, nv, kexc && (has_try(&f.body) || f.name == "SysTry"));
    if std::env::var_os("HCC_IR").is_some() {
        dump(f, &ops, &a);
    }
    // Register-only locals and parameters need no home slots. Keep the original
    // layout for inline assembly, exception frames and addressable locals.
    let compact = plain && !kexc && !ops.iter().any(|o| matches!(o, Op::LocalLoad(..) | Op::LocalStore(..) | Op::LocalAddr(..)));
    let local_space = if compact { 0 } else { local_space };
    let frame = ((a.nspill + a.saved.len() + local_space) * 8 + 15) & !15;
    // A leaf with no frame storage can address its arguments directly from RSP.
    let frameless = compact && frame == 0
        && !ops.iter().any(|o| matches!(o, Op::Call { .. } | Op::CallPtr { .. } | Op::CallVar { .. } | Op::Print(_)));
    let mut em = Em {
        place: &a.place, span: &a.span, out: String::new(), uid,
        spill_base: local_space, frameless, zero_flag: None, try_depth: 0, kexc,
    };
    writeln!(em.out, "hcf_{}:", f.name).unwrap();
    if !frameless {
        em.line("push rbp");
        em.line("mov rbp, rsp");
    }
    if frame > 0 {
        em.line(&format!("sub rsp, {frame}"));
    }
    for (k, &r) in a.saved.iter().enumerate() {
        em.line(&format!("mov [rbp - {}], {}", 8 * (local_space + a.nspill + k + 1), REGS[r][0]));
    }
    let tops = opt::aligned_tops(&ops);
    for (i, aligned) in tops.into_iter().enumerate() {
        if aligned {
            em.line(".balign 32");
        }
        em.op(i, &ops, strs);
    }
    writeln!(em.out, ".Lret_i{uid}:").unwrap();
    for (k, &r) in a.saved.iter().enumerate() {
        em.line(&format!("mov {}, [rbp - {}]", REGS[r][0], 8 * (local_space + a.nspill + k + 1)));
    }
    if !frameless {
        em.line("leave");
    }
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
                Stmt::Decl { init: Some(e), .. } => scan_expr(e, addressed, param_base),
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
        if l.params_used[i] && !l.addressed[f.slots + i] {
            let v = (f.slots + i) as V;
            ops.push(Op::LoadParam(v, i));
            if f.param_convs[i] != Conv::I64 {
                ops.push(Op::Ext(f.param_convs[i], v, v));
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
    if ops.is_empty() {
        ops = l.ops;
    } else {
        ops.extend(l.ops);
    }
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
                Place::Xmm(x) => format!("xmm{}", x + 2),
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
    fn large_flow_tracks_only_values_that_can_cross_edges() {
        // More than one word of live registers with holes between them.
        let mut ops = Vec::new();
        for b in 0..10 {
            ops.push(Op::Label(b));
            for i in 0..70 {
                let v = 2 * i;
                if b == 0 {
                    ops.push(Op::Imm(v, 42));
                }
                ops.push(Op::Imm(v + 1, 1));
                ops.push(Op::Arith(AOp::Add, v, v, Val::R(v + 1)));
            }
        }
        ops.push(Op::TestJmp(0, true, 1));
        ops.push(Op::Ret(Some(Val::R(8))));
        let flow = liveness(&ops, 140);
        assert_eq!(flow.words, 2);
        let mut live = Vec::new();
        flow.for_live(&flow.live_out, 9, |v| live.push(v));
        live.sort_unstable();
        assert_eq!(live, (0..140).step_by(2).collect::<Vec<_>>());
        flow.for_live(&flow.live_in, 0, |_| panic!("all values initialized at entry"));
    }

    #[test]
    fn unsigned_division_multipliers_cover_quotient_boundaries() {
        let mut seed = 42u64;
        for d in (3u64..4096).chain((12..31).flat_map(|k| [(1 << k) - 1, (1 << k) + 1])) {
            if d.is_power_of_two() {
                continue;
            }
            let (m, s) = unsigned_magic(d);
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let last = u64::MAX / d * d;
            for x in [0, d - 1, d, d + 1, seed, seed / d * d, last - 1, last, u64::MAX] {
                let high = ((m as u64 as u128 * x as u128) >> 64) as u64;
                let q = if m >> 64 == 0 { high >> s } else { (high + ((x - high) >> 1)) >> (s - 1) };
                assert_eq!(q, x / d, "{x}/{d}");
            }
        }
    }

    #[test]
    fn register_only_leaf_uses_incoming_stack_and_tests_mask_directly() {
        let tokens = crate::lexer::lex("I64 Leaf(I64 a,I64 b) { if (a&8) return b; return a; }").unwrap();
        let program = crate::parser::parse(&tokens).unwrap();
        let leaf = &program.funcs[0];
        let normal = compile(leaf, 1, &mut |_| unreachable!(), false).unwrap().text;
        assert!(normal.contains("[rsp + 8]") && normal.contains("[rsp + 16]"));
        assert!(!normal.contains("rbp") && !normal.contains("leave"));
        assert!(normal.contains("    test ") && !normal.contains("    and "));
        assert!(normal.contains("ret 16"));
        let kernel = compile(leaf, 1, &mut |_| unreachable!(), true).unwrap().text;
        assert!(kernel.contains("push rbp") && kernel.contains("[rbp + 16]") && kernel.contains("leave"));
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
