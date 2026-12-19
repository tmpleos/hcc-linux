//! IR -> text bytecode for a sandboxed VM. One instruction per line, fields split by spaces.
//!
//! `fn NAME PARAMS REGS SLOTS` starts a function, `end` closes it. `rN` is a register, `#N` an
//! immediate. Strings are hex bytes. Execution starts at `__top`. Anything not listed in
//! `op` below is a compile error, never silently dropped.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use super::{eligible, lower, Op, PieceOp, Val};
use crate::ast::{Conv, Func, Loc, Program, Spec, Stmt};

pub fn generate(prog: &Program) -> Result<String, String> {
    let top = Func {
        name: "__top".into(),
        params: 0,
        returns_value: false,
        param_convs: Vec::new(),
        ret_conv: Conv::I64,
        variadic: false,
        pops: true,
        body: prog.stmts.clone(),
        slots: 0,
    };
    let mut out = String::from("hcb 2\n");
    let mut globals = BTreeMap::new();
    declared(&prog.stmts, &mut globals);
    for f in &prog.funcs {
        declared(&f.body, &mut globals);
    }
    for (name, bytes) in &globals {
        writeln!(out, "global {name} {bytes}").unwrap();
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
            .ok_or_else(|| format!("vm: no HolyC body for `{name}` (builtins are not supported yet)"))?;
        if f.variadic {
            return Err(format!("vm: `{name}`: variadic functions are not supported yet"));
        }
        function(f, &mut out, &mut wanted)?;
        done.insert(name);
    }
    Ok(out)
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

fn function(f: &Func, out: &mut String, wanted: &mut BTreeSet<String>) -> Result<(), String> {
    let (ops, regs, slots) = Some(f)
        // Native codegen supplies registrations that the text VM cannot represent yet.
        .filter(|f| f.name != "LinuxExportFuns" && eligible(f))
        .and_then(|f| lower(f, &[], false))
        .ok_or_else(|| format!("vm: `{}` uses something the IR does not handle", f.name))?;
    writeln!(out, "fn {} {} {regs} {slots}", f.name, f.params).unwrap();
    for o in &ops {
        if let Op::Call { name, .. } = o {
            wanted.insert(name.clone());
        }
        op(o, out).map_err(|what| format!("vm: `{}`: {what} is not supported yet", f.name))?;
    }
    out.push_str("end\n");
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

fn op(o: &Op, out: &mut String) -> Result<(), String> {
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
        // `args` is in push order (last argument first); the VM gets them first to last.
        Op::Call { d, name, args, .. } => {
            let d = d.map_or("-".into(), |d| format!("r{d}"));
            let args: String = args.iter().rev().map(|a| format!(" {}", val(*a))).collect();
            format!("call {d} {name}{args}")
        }
        Op::Print(pieces) => {
            for p in pieces {
                match p {
                    PieceOp::Lit(b) => writeln!(out, "puts {}", hex(b)).unwrap(),
                    PieceOp::Int(v, s) if *s == Spec::DEC => writeln!(out, "putd r{v}").unwrap(),
                    PieceOp::Str(v, s) if s.width == 0 => writeln!(out, "putstr r{v}").unwrap(),
                    PieceOp::Char(v, _) => writeln!(out, "putc r{v}").unwrap(),
                    _ => return Err("this print conversion".into()),
                }
            }
            return Ok(());
        }
        other => return Err(format!("IR op {other:?}")),
    };
    out.push_str(&line);
    out.push('\n');
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn top_level_declarations_reset_storage() {
        let code = crate::compile_to_bytecode(b"I64 x; I64 a[2];", None).unwrap();
        assert!(code.contains("global x 8\n"));
        assert!(code.contains("global a 16\n"));
        assert!(code.contains("gstore x #0\n"));
        assert!(code.contains("gaddr "));
        assert!(code.contains("store i64 "));
    }
}
