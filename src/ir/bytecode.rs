//! IR -> text bytecode for a sandboxed VM (`src/vm.rs` runs it; `hcc vmrun`).
//!
//! One instruction per line, fields split by spaces. `fn NAME PARAMS REGS SLOTS` starts a
//! function, `end` closes it. `rN` is a register, `#N` an immediate. Strings are hex bytes, `-` if
//! empty. Execution starts at `__top`. Anything `op` below cannot write is a compile error, never
//! silently dropped.
//!
//! Arguments are 8-byte words in memory, the first at the lowest address, and a function's locals
//! lie below them. A `...` function gets its fixed arguments, the count of the others, then those.
//!
//! The first line is `hcb VERSION`: 3 if the program uses any of these, else 2.
//!   * `fadd fsub fmul fdiv frem feq fne flt fle fgt fge D A B`, `fneg D A`, `itof D A`,
//!     `ftoi D A` (truncates; out of range gives the smallest I64). Floats are F64 bit patterns.
//!   * `faddr D NAME`: a function's address. `callp D TARGET ARGS...`: call through one.
//!   * `try L`: a throw from here on, also in a called function, continues at label L of this call.
//!     `untry N` drops the N newest. `throw` takes the newest one away and goes there. The thrown
//!     value is in the global `_exc_val`.
//!   * `gosub L` and `gosubret`: a subroutine inside the function (`start:` in a `switch`).
//!   * `putn V BASE FLAGS WIDTH`, `putsf V FLAGS WIDTH`, `putcf V FLAGS WIDTH`,
//!     `putf V DIGITS FLAGS WIDTH`: padded prints. FLAGS: 1 signed, 2 upper case, 4 left, 8 zeros.
//!   * `sys D N A B C D E F`: a Linux system call, as far as the VM allows it.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Write;

use super::{eligible, lower, Op, PieceOp, Val};
use crate::ast::{Conv, Expr, Func, Loc, Program, Spec, Stmt};

/// The text so far, and whether it needs version 3.
struct Out {
    text: String,
    v3: bool,
}

/// `library`: the functions that come from the prelude.
pub fn generate(prog: &Program, library: &HashSet<&str>) -> Result<String, String> {
    let has = |n: &str| prog.funcs.iter().any(|f| f.name == n);
    if has("SysTry") && has("SysUntry") && has("_throw_fn") {
        return Err("vm: a program with its own SysTry, SysUntry and throw is not supported".into());
    }
    let top = Func {
        name: "__top".into(),
        params: 0,
        returns_value: false,
        param_convs: Vec::new(),
        ret_conv: Conv::I64,
        variadic: false,
        pops: true,
        body: fresh(&prog.stmts),
        slots: 0,
    };
    let mut out = Out { text: String::new(), v3: false };
    let mut globals = BTreeMap::new();
    declared(&prog.stmts, &mut globals);
    for f in &prog.funcs {
        declared(&f.body, &mut globals);
    }
    let mut wanted = BTreeSet::new();
    let mut done = BTreeSet::new();
    function(&top, &mut out, &mut wanted)?;
    // Only functions reachable from the top level are emitted.
    while let Some(name) = wanted.difference(&done).next().cloned() {
        let f = prog
            .funcs
            .iter()
            .rfind(|f| f.name == name)
            .ok_or_else(|| format!("vm: no HolyC body for `{name}`"))?;
        // The library's only assembly is the system call itself.
        if matches!(f.name.as_str(), "Syscall" | "hcp_Syscall") && library.contains(f.name.as_str()) {
            syscall(f, &mut out);
        } else {
            function(f, &mut out, &mut wanted)?;
        }
        done.insert(name);
    }
    if mentions(&out.text, EXC) {
        globals.insert(EXC.into(), 8);
    }
    let mut code = format!("hcb {}\n", if out.v3 { 3 } else { 2 });
    for (name, bytes) in &globals {
        writeln!(code, "global {name} {bytes}").unwrap();
    }
    code.push_str(&out.text);
    Ok(code)
}

/// The global holding the value last thrown.
const EXC: &str = "_exc_val";

fn mentions(text: &str, global: &str) -> bool {
    text.lines().any(|l| l.starts_with('g') && l.split(' ').any(|w| w == global))
}

fn syscall(f: &Func, out: &mut Out) {
    out.v3 = true;
    writeln!(out.text, "fn {} 7 8 0", f.name).unwrap();
    for i in 0..7 {
        writeln!(out.text, "param r{i} {i}").unwrap();
    }
    out.text.push_str("sys r7 r0 r1 r2 r3 r4 r5 r6\nret r7\nend\n");
}

/// The top-level statements without the clearing of variables that are still as the VM made them:
/// those declared before anything that could write them. That spares the heap's arena.
fn fresh(ss: &[Stmt]) -> Vec<Stmt> {
    let mut seen = HashSet::new();
    let untouched = ss.iter().take_while(|s| match s {
        Stmt::Decl { loc: Loc::Global(name), init, .. } => {
            matches!(init, None | Some(Expr::Num(_) | Expr::FNum(_) | Expr::Str(_))) && seen.insert(name)
        }
        _ => false,
    });
    let n = untouched.count();
    let cleared = |s: &&Stmt| matches!(s, Stmt::Decl { init: None, .. });
    ss[..n].iter().filter(|s| !cleared(s)).chain(&ss[n..]).cloned().collect()
}

/// Every global declared in `ss`, with its size in bytes.
fn declared(ss: &[Stmt], out: &mut BTreeMap<String, usize>) {
    for s in ss {
        match s {
            Stmt::Decl { loc: Loc::Global(name), slots, .. } => {
                let bytes = out.entry(name.clone()).or_insert(0);
                *bytes = (*bytes).max(8 * *slots);
            }
            Stmt::If { then, els, .. } => {
                declared(then, out);
                if let Some(e) = els {
                    declared(e, out);
                }
            }
            Stmt::While { body, step, .. } => {
                declared(body, out);
                declared(step, out);
            }
            Stmt::DoWhile { body, .. } | Stmt::Block(body) | Stmt::Switch { body, .. } => declared(body, out),
            Stmt::Try { body, handler } => {
                declared(body, out);
                declared(handler, out);
            }
            _ => {}
        }
    }
}

fn has_asm(ss: &[Stmt]) -> bool {
    ss.iter().any(|s| match s {
        Stmt::Asm(_) => true,
        Stmt::If { then, els, .. } => has_asm(then) || els.as_ref().is_some_and(|e| has_asm(e)),
        Stmt::While { body, step, .. } => has_asm(body) || has_asm(step),
        Stmt::DoWhile { body, .. } | Stmt::Block(body) | Stmt::Switch { body, .. } => has_asm(body),
        Stmt::Try { body, handler } => has_asm(body) || has_asm(handler),
        _ => false,
    })
}

fn function(f: &Func, out: &mut Out, wanted: &mut BTreeSet<String>) -> Result<(), String> {
    let (ops, regs, slots) = Some(f)
        // Native codegen supplies registrations that the text VM cannot represent yet.
        .filter(|f| f.name != "LinuxExportFuns" && eligible(f))
        .and_then(|f| lower(f, &[], false))
        .ok_or_else(|| {
            let what = if has_asm(&f.body) { "inline assembly is not supported" } else { "the IR does not handle something in it" };
            format!("vm: `{}`: {what}", f.name)
        })?;
    writeln!(out.text, "fn {} {} {regs} {slots}", f.name, f.params).unwrap();
    for o in &ops {
        if let Op::Call { name, .. } | Op::CallVar { name, .. } | Op::FnAddr(_, name) = o
            && name != crate::CODE_END
        {
            wanted.insert(name.clone());
        }
        op(o, out).map_err(|what| format!("vm: `{}`: {what} is not supported", f.name))?;
    }
    out.text.push_str("end\n");
    Ok(())
}

fn val(v: Val) -> String {
    match v {
        Val::R(r) => format!("r{r}"),
        Val::I(n) => format!("#{n}"),
    }
}

fn conv(c: Conv) -> String {
    format!("{c:?}").to_lowercase()
}

fn hex(b: &[u8]) -> String {
    if b.is_empty() {
        return "-".into();
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Arguments come in push order (last first); the VM gets them first to last.
fn args(list: &[Val], extra: Option<&[Val]>) -> String {
    let mut s = String::new();
    for a in list.iter().rev() {
        write!(s, " {}", val(*a)).unwrap();
    }
    if let Some(extra) = extra {
        write!(s, " #{}", extra.len()).unwrap();
        s.push_str(&args(extra, None));
    }
    s
}

fn dest(d: Option<u32>) -> String {
    d.map_or("-".into(), |d| format!("r{d}"))
}

fn op(o: &Op, out: &mut Out) -> Result<(), String> {
    let line = match o {
        Op::Imm(d, n) => format!("mov r{d} #{n}"),
        Op::Mov(d, v) => format!("mov r{d} {}", val(*v)),
        Op::Arith(a, d, x, y) => format!("{a:?} r{d} r{x} {}", val(*y)).to_lowercase(),
        Op::Neg(d, x) => format!("neg r{d} r{x}"),
        Op::SetCc(c, d, x, y) => format!("set {} r{d} r{x} {}", c.name(), val(*y)),
        Op::Ext(c, d, x) => format!("ext {} r{d} r{x}", conv(*c)),
        Op::GLoad(d, g) => format!("gload r{d} {g}"),
        Op::GStore(g, v) => format!("gstore {g} {}", val(*v)),
        Op::GAddr(d, g) => format!("gaddr r{d} {g}"),
        Op::Str(d, b) => format!("str r{d} {}", hex(b)),
        Op::Load(c, d, a) => format!("load {} r{d} r{a}", conv(*c)),
        Op::Store(c, a, v) => format!("store {} r{a} {}", conv(*c), val(*v)),
        Op::MemCopy(d, to, from, n) => format!("memcpy r{d} r{to} r{from} {n}"),
        Op::LocalAddr(d, n) => format!("laddr r{d} {n}"),
        Op::ParamAddr(d, i) => format!("paddr r{d} {i}"),
        Op::ParamLoad(c, d, i) => format!("pload {} r{d} {i}", conv(*c)),
        Op::ParamStore(c, i, v) => format!("pstore {} {i} {}", conv(*c), val(*v)),
        Op::LoadParam(d, i) => format!("param r{d} {i}"),
        Op::LocalLoad(c, d, n) => format!("lload {} r{d} {n}", conv(*c)),
        Op::LocalStore(c, n, v) => format!("lstore {} {n} {}", conv(*c), val(*v)),
        Op::Label(l) => format!("label {l}"),
        Op::Jmp(l) => format!("jmp {l}"),
        Op::CmpJmp(c, x, y, l) => format!("cjmp {} r{x} {} {l}", c.name(), val(*y)),
        Op::TestJmp(x, nz, l) => format!("tjmp r{x} {} {l}", *nz as u8),
        Op::Ret(v) => format!("ret {}", val(v.unwrap_or(Val::I(0)))),
        Op::Call { d, name, args: a, .. } => format!("call {} {name}{}", dest(*d), args(a, None)),
        Op::CallVar { d, name, args: a, extra, .. } => format!("call {} {name}{}", dest(*d), args(a, Some(extra))),
        // The extra arguments start where a parameter for their address would be.
        Op::ArgvPtr(d, i) => format!("paddr r{d} {i}"),
        Op::ExcStore(v) => format!("gstore {EXC} {}", val(*v)),
        // The VM keeps a frame's registers, so a handler has nothing to restore.
        Op::TryCatch | Op::UnwindTry(0) => return Ok(()),
        Op::Print(pieces) => {
            for p in pieces {
                let line = match p {
                    PieceOp::Lit(b) => format!("puts {}", hex(b)),
                    PieceOp::Int(v, s) if *s == Spec::DEC => format!("putd r{v}"),
                    PieceOp::Str(v, s) if s.width == 0 => format!("putstr r{v}"),
                    PieceOp::Char(v, s) if s.width == 0 => format!("putc r{v}"),
                    _ => {
                        out.v3 = true;
                        match p {
                            PieceOp::Int(v, s) => format!("putn r{v} {} {} {}", s.base, s.flags(), s.width),
                            PieceOp::Str(v, s) => format!("putsf r{v} {} {}", s.flags() & 4, s.width),
                            PieceOp::Char(v, s) => format!("putcf r{v} {} {}", s.flags() & 4, s.width),
                            PieceOp::Float(v, s, digits) => format!("putf r{v} {digits} {} {}", s.flags() & 12, s.width),
                            PieceOp::Lit(_) => unreachable!(),
                        }
                    }
                };
                writeln!(out.text, "{line}").unwrap();
            }
            return Ok(());
        }
        other => {
            out.v3 = true;
            op3(other)?
        }
    };
    writeln!(out.text, "{line}").unwrap();
    Ok(())
}

/// The instructions version 3 added.
fn op3(o: &Op) -> Result<String, String> {
    Ok(match o {
        Op::FNeg(d, x) => format!("fneg r{d} r{x}"),
        Op::IToF(d, x) => format!("itof r{d} r{x}"),
        Op::FToI(d, x) => format!("ftoi r{d} r{x}"),
        Op::FBin(f, d, x, y) => format!("f{f:?} r{d} {} {}", val(*x), val(*y)).to_lowercase(),
        Op::FnAddr(d, name) if name == crate::CODE_END => format!("mov r{d} #{}", i64::MAX),
        Op::FnAddr(d, name) => format!("faddr r{d} {name}"),
        Op::CallPtr { d, target, args: a, extra } => {
            format!("callp {} {}{}", dest(*d), val(*target), args(a, extra.as_deref()))
        }
        Op::TryEnter(l) => format!("try {l}"),
        Op::TryExit => "untry 1".into(),
        Op::UnwindTry(n) => format!("untry {n}"),
        Op::Throw => "throw".into(),
        Op::CallLabel(l) => format!("gosub {l}"),
        Op::SubEntry(l) => format!("label {l}"),
        Op::RawRet => "gosubret".into(),
        Op::Asm(_) => return Err("inline assembly".into()),
        other => return Err(format!("IR op {other:?}")),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn top_level_declarations_reset_storage() {
        let code = crate::compile_to_bytecode(b"U0 F() {} F; I64 x; I64 a[2];", None).unwrap();
        assert!(code.contains("global x 8\n"));
        assert!(code.contains("global a 16\n"));
        assert!(code.contains("gstore x #0\n"));
        assert!(code.contains("gaddr "));
        assert!(code.contains("store i64 "));
    }

    #[test]
    fn storage_nothing_has_written_is_not_cleared() {
        let code = crate::compile_to_bytecode(b"I64 a[2]; I64 x = 5; U0 F() { a[1] = x; } F;", None).unwrap();
        assert!(code.contains("global a 16\n") && code.contains("gstore x #5\n"));
        assert!(!code.contains("cjmp "), "{code}");
        // The second declaration clears again.
        let code = crate::compile_to_bytecode(b"I64 a[2]; U0 F() { a[1] = 3; } F; while (a[1]) { I64 b[9]; break; }", None).unwrap();
        assert!(code.contains("cjmp "), "{code}");
    }

    #[test]
    fn only_programs_that_need_the_new_instructions_ask_for_them() {
        let version = |src: &str| crate::compile_to_bytecode(src.as_bytes(), None).unwrap().lines().next().unwrap().to_string();
        assert_eq!(version("U0 F(I64 n, ...) { \"%d %s\\n\", argv[0], \"a\"; } F(1, 2); Free(MAlloc(3));"), "hcb 2");
        assert_eq!(version("F64 x = 1; x = x + 2;"), "hcb 3");
        assert_eq!(version("\"%5d\", 3;"), "hcb 3");
        assert_eq!(version("try { throw(1); } catch { \"c\"; }"), "hcb 3");
    }
}
