//! Runs the text bytecode of `ir/bytecode.rs`, which also describes the format.
//!
//! The program gets its own memory and can only print, read standard input, ask the time, sleep and
//! exit. Every address is checked, and a fault ends the program with a message.

use std::collections::HashMap;
use std::io::{Read, Write};

const MEMORY: usize = 64 << 20;
/// Globals and strings fill the lower part, the stack grows down through the upper one.
const STACK: usize = 16 << 20;
/// Never readable, so that a null pointer is a fault.
const NULL_PAGE: usize = 4096;
/// Function `k` has the address `CODE + 16 * k`, far outside the memory.
const CODE: i64 = 1 << 40;
const MAX_DEPTH: usize = 1 << 20;

#[derive(Clone, Copy, Debug)]
enum Val {
    R(u32),
    I(i64),
}

#[derive(Clone, Copy, Debug)]
enum Conv {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
}

#[derive(Clone, Copy, Debug)]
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

#[derive(Clone, Copy, Debug)]
enum Bin {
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
    FAdd,
    FSub,
    FMul,
    FDiv,
    FRem,
    FEq,
    FNe,
    FLt,
    FLe,
    FGt,
    FGe,
}

/// A decoded instruction. Registers, labels, functions and globals are numbers by now.
#[derive(Clone, Debug)]
enum Ins {
    Mov(u32, Val),
    Bin(Bin, u32, Val, Val),
    Neg(u32, Val),
    FNeg(u32, Val),
    IToF(u32, Val),
    FToI(u32, Val),
    Set(Cc, u32, Val, Val),
    Ext(Conv, u32, Val),
    Load(Conv, u32, Val),
    Store(Conv, Val, Val),
    MemCopy(u32, Val, Val, usize),
    /// The address this many bytes from parameter 0.
    Frame(u32, i64),
    FrameLoad(Conv, u32, i64),
    /// Stores the whole word, as the value narrowed.
    FrameStore(Conv, i64, Val),
    Jmp(u32),
    CmpJmp(Cc, Val, Val, u32),
    TestJmp(Val, bool, u32),
    Call(Option<u32>, u32, Box<[Val]>),
    CallPtr(Option<u32>, Val, Box<[Val]>),
    Ret(Val),
    Try(u32),
    Untry(usize),
    Throw,
    Gosub(u32),
    GosubRet,
    Puts(Box<[u8]>),
    /// Value, base, flags, width.
    PutNum(Val, u64, u32, usize),
    PutStr(Val, u32, usize),
    PutChr(Val, u32, usize),
    /// Value, fraction digits, flags, width.
    PutFlt(Val, u32, u32, usize),
    Sys(u32, Box<[Val]>),
}

#[derive(Debug, Default)]
struct Func {
    name: String,
    regs: usize,
    slots: usize,
    code: Vec<Ins>,
}

struct Frame {
    func: u32,
    pc: usize,
    /// Where its registers start.
    base: usize,
    /// Address of parameter 0; the locals lie below it.
    params: i64,
    /// The stack pointer to go back to.
    sp: usize,
    dest: Option<u32>,
    /// Return addresses of the `gosub`s under way in all frames, before this one.
    gosubs: usize,
}

struct Handler {
    frames: usize,
    gosubs: usize,
    pc: usize,
}

struct Program {
    funcs: Vec<Func>,
    top: u32,
    memory: Vec<u8>,
}

/// Runs `code`, printing to `out`. The result is the exit status, or what went wrong.
pub fn run(code: &str, out: &mut dyn Write) -> Result<u8, String> {
    let program = load(code)?;
    // Standard output is written in blocks; `sys` and the end of the program flush it.
    let mut out = std::io::BufWriter::with_capacity(1 << 16, out);
    let result = Vm::new(program, &mut out).run();
    let flushed = out.flush();
    let status = result?;
    flushed.map_err(|e| format!("vm: {e}"))?;
    Ok(status)
}

// ---------------------------------------------------------------------------------------------
// Decoding
// ---------------------------------------------------------------------------------------------

fn load(code: &str) -> Result<Program, String> {
    let mut names = HashMap::new();
    for l in code.lines() {
        if let Some(rest) = l.strip_prefix("fn ") {
            let name = rest.split(' ').next().unwrap_or("");
            let k = names.len() as u32;
            if names.insert(name, k).is_some() {
                return Err(format!("vm: function `{name}` is there twice"));
            }
        }
    }
    let top = *names.get("__top").ok_or("vm: no function `__top`")?;
    let mut load = Loader { names, globals: HashMap::new(), memory: vec![0; MEMORY], used: NULL_PAGE, labels: HashMap::new(), regs: 0 };
    let mut funcs: Vec<Func> = Vec::new();
    let mut open = false;
    for (k, l) in code.lines().enumerate() {
        let w: Vec<&str> = l.split_whitespace().collect();
        let bad = |why: String| format!("vm: line {}: {why}: {l}", k + 1);
        if k == 0 {
            match w[..] {
                ["hcb", "2" | "3"] => continue,
                ["hcb", v] => return Err(format!("vm: bytecode version {v} is not known")),
                _ => return Err("vm: this is not hcc bytecode".into()),
            }
        }
        match w[..] {
            [] => {}
            ["global", name, size] => {
                let at = load.allocate(num(size).map_err(bad)?).map_err(bad)?;
                load.globals.insert(name, at);
            }
            ["fn", name, _, regs, slots] if !open => {
                open = true;
                load.regs = num(regs).map_err(bad)?;
                funcs.push(Func { name: name.into(), regs: load.regs, slots: num(slots).map_err(bad)?, code: Vec::new() });
                // Labels are known only at the end of the function: number them in order of use.
                load.labels.clear();
            }
            ["end"] if open => {
                open = false;
                let f = funcs.last_mut().unwrap();
                let mut at = vec![None; load.labels.len()];
                for &(n, place) in load.labels.values() {
                    at[n as usize] = place;
                }
                for i in &mut f.code {
                    if let Ins::Jmp(l) | Ins::CmpJmp(.., l) | Ins::TestJmp(.., l) | Ins::Try(l) | Ins::Gosub(l) = i {
                        *l = at[*l as usize].ok_or_else(|| bad(format!("`{}` jumps to a missing label", f.name)))?;
                    }
                }
                // Running off the end is a fault, not a panic.
                f.code.push(Ins::Jmp(u32::MAX));
            }
            ["label", name] if open => {
                let n = load.label(name);
                let here = funcs.last().unwrap().code.len() as u32;
                if load.labels.insert(name, (n, Some(here))).is_some_and(|(_, old)| old.is_some()) {
                    return Err(bad("label used twice".into()));
                }
            }
            _ if open => {
                let i = load.ins(&w).map_err(bad)?;
                funcs.last_mut().unwrap().code.push(i);
            }
            _ => return Err(bad("unexpected line".into())),
        }
    }
    if open {
        return Err("vm: the last function has no `end`".into());
    }
    Ok(Program { funcs, top, memory: load.memory })
}

struct Loader<'a> {
    names: HashMap<&'a str, u32>,
    globals: HashMap<&'a str, usize>,
    memory: Vec<u8>,
    /// The end of the globals and strings so far.
    used: usize,
    /// Number, and the instruction it stands before once that is known.
    labels: HashMap<&'a str, (u32, Option<u32>)>,
    regs: usize,
}

fn num<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| format!("bad number `{s}`"))
}

fn conv(s: &str) -> Result<Conv, String> {
    Ok(match s {
        "i8" => Conv::I8,
        "u8" => Conv::U8,
        "i16" => Conv::I16,
        "u16" => Conv::U16,
        "i32" => Conv::I32,
        "u32" => Conv::U32,
        "i64" => Conv::I64,
        _ => return Err(format!("bad type `{s}`")),
    })
}

fn cc(s: &str) -> Result<Cc, String> {
    Ok(match s {
        "e" => Cc::E,
        "ne" => Cc::Ne,
        "l" => Cc::L,
        "le" => Cc::Le,
        "g" => Cc::G,
        "ge" => Cc::Ge,
        "b" => Cc::B,
        "be" => Cc::Be,
        "a" => Cc::A,
        "ae" => Cc::Ae,
        _ => return Err(format!("bad condition `{s}`")),
    })
}

fn bin(s: &str) -> Option<Bin> {
    Some(match s {
        "add" => Bin::Add,
        "sub" => Bin::Sub,
        "mul" => Bin::Mul,
        "and" => Bin::And,
        "or" => Bin::Or,
        "xor" => Bin::Xor,
        "shl" => Bin::Shl,
        "sar" => Bin::Sar,
        "shr" => Bin::Shr,
        "div" => Bin::Div,
        "rem" => Bin::Rem,
        "udiv" => Bin::UDiv,
        "urem" => Bin::URem,
        "fadd" => Bin::FAdd,
        "fsub" => Bin::FSub,
        "fmul" => Bin::FMul,
        "fdiv" => Bin::FDiv,
        "frem" => Bin::FRem,
        "feq" => Bin::FEq,
        "fne" => Bin::FNe,
        "flt" => Bin::FLt,
        "fle" => Bin::FLe,
        "fgt" => Bin::FGt,
        "fge" => Bin::FGe,
        _ => return None,
    })
}

fn hex(s: &str) -> Result<Vec<u8>, String> {
    if s == "-" {
        return Ok(Vec::new());
    }
    let digits: Option<Vec<u8>> = s.chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect();
    match digits {
        Some(d) if d.len() % 2 == 0 => Ok(d.chunks(2).map(|p| p[0] << 4 | p[1]).collect()),
        _ => Err("bad hex bytes".into()),
    }
}

impl<'a> Loader<'a> {
    fn allocate(&mut self, bytes: usize) -> Result<usize, String> {
        let at = self.used;
        let end = bytes.checked_next_multiple_of(8).and_then(|b| b.checked_add(at)).filter(|&e| e <= MEMORY - STACK);
        self.used = end.ok_or("the globals do not fit in memory")?;
        Ok(at)
    }

    fn label(&mut self, name: &'a str) -> u32 {
        let next = self.labels.len() as u32;
        self.labels.entry(name).or_insert((next, None)).0
    }

    fn reg(&self, s: &str) -> Result<u32, String> {
        let n: u32 = num(s.strip_prefix('r').ok_or_else(|| format!("`{s}` is not a register"))?)?;
        if n as usize >= self.regs {
            return Err(format!("register `{s}` is out of range"));
        }
        Ok(n)
    }

    fn dest(&self, s: &str) -> Result<Option<u32>, String> {
        if s == "-" { Ok(None) } else { self.reg(s).map(Some) }
    }

    fn val(&self, s: &str) -> Result<Val, String> {
        match s.strip_prefix('#') {
            Some(n) => num(n).map(Val::I),
            None => self.reg(s).map(Val::R),
        }
    }

    fn vals(&self, s: &[&str]) -> Result<Box<[Val]>, String> {
        s.iter().map(|s| self.val(s)).collect()
    }

    fn global(&self, s: &str) -> Result<i64, String> {
        self.globals.get(s).map(|&a| a as i64).ok_or_else(|| format!("no global `{s}`"))
    }

    fn func(&self, s: &str) -> Result<u32, String> {
        self.names.get(s).copied().ok_or_else(|| format!("no function `{s}`"))
    }

    fn ins(&mut self, w: &[&'a str]) -> Result<Ins, String> {
        // Local `n` is a word below the parameters, so that an array's elements run upward.
        let local = |s: &str| num::<i64>(s).map(|n| -8 * (n + 1));
        let param = |s: &str| num::<i64>(s).map(|n| 8 * n);
        Ok(match *w {
            ["mov", d, v] => Ins::Mov(self.reg(d)?, self.val(v)?),
            [op, d, x, y] if bin(op).is_some() => Ins::Bin(bin(op).unwrap(), self.reg(d)?, self.val(x)?, self.val(y)?),
            ["neg", d, x] => Ins::Neg(self.reg(d)?, self.val(x)?),
            ["fneg", d, x] => Ins::FNeg(self.reg(d)?, self.val(x)?),
            ["itof", d, x] => Ins::IToF(self.reg(d)?, self.val(x)?),
            ["ftoi", d, x] => Ins::FToI(self.reg(d)?, self.val(x)?),
            ["set", c, d, x, y] => Ins::Set(cc(c)?, self.reg(d)?, self.val(x)?, self.val(y)?),
            ["ext", c, d, x] => Ins::Ext(conv(c)?, self.reg(d)?, self.val(x)?),
            ["load", c, d, a] => Ins::Load(conv(c)?, self.reg(d)?, self.val(a)?),
            ["store", c, a, v] => Ins::Store(conv(c)?, self.val(a)?, self.val(v)?),
            ["memcpy", d, to, from, n] => Ins::MemCopy(self.reg(d)?, self.val(to)?, self.val(from)?, num(n)?),
            ["gaddr", d, g] => Ins::Mov(self.reg(d)?, Val::I(self.global(g)?)),
            ["gload", d, g] => Ins::Load(Conv::I64, self.reg(d)?, Val::I(self.global(g)?)),
            ["gstore", g, v] => Ins::Store(Conv::I64, Val::I(self.global(g)?), self.val(v)?),
            // Each literal is a writable copy of its own.
            ["str", d, b] => {
                let b = hex(b)?;
                let at = self.allocate(b.len() + 1)?;
                self.memory[at..at + b.len()].copy_from_slice(&b);
                Ins::Mov(self.reg(d)?, Val::I(at as i64))
            }
            ["laddr", d, n] => Ins::Frame(self.reg(d)?, local(n)?),
            ["lload", c, d, n] => Ins::FrameLoad(conv(c)?, self.reg(d)?, local(n)?),
            ["lstore", c, n, v] => Ins::FrameStore(conv(c)?, local(n)?, self.val(v)?),
            ["paddr", d, n] => Ins::Frame(self.reg(d)?, param(n)?),
            ["pload", c, d, n] => Ins::FrameLoad(conv(c)?, self.reg(d)?, param(n)?),
            ["pstore", c, n, v] => Ins::FrameStore(conv(c)?, param(n)?, self.val(v)?),
            ["param", d, n] => Ins::FrameLoad(Conv::I64, self.reg(d)?, param(n)?),
            ["jmp", l] => Ins::Jmp(self.label(l)),
            ["cjmp", c, x, y, l] => Ins::CmpJmp(cc(c)?, self.val(x)?, self.val(y)?, self.label(l)),
            ["tjmp", x, nz, l] => Ins::TestJmp(self.val(x)?, nz != "0", self.label(l)),
            ["call", d, name, ref args @ ..] => Ins::Call(self.dest(d)?, self.func(name)?, self.vals(args)?),
            ["callp", d, target, ref args @ ..] => Ins::CallPtr(self.dest(d)?, self.val(target)?, self.vals(args)?),
            ["faddr", d, name] => Ins::Mov(self.reg(d)?, Val::I(CODE + 16 * self.func(name)? as i64)),
            ["ret", v] => Ins::Ret(self.val(v)?),
            ["try", l] => Ins::Try(self.label(l)),
            ["untry", n] => Ins::Untry(num(n)?),
            ["throw"] => Ins::Throw,
            ["gosub", l] => Ins::Gosub(self.label(l)),
            ["gosubret"] => Ins::GosubRet,
            ["puts", b] => Ins::Puts(hex(b)?.into()),
            ["putd", v] => Ins::PutNum(self.val(v)?, 10, 1, 0),
            ["putn", v, base @ ("2" | "8" | "10" | "16"), flags, width] => {
                Ins::PutNum(self.val(v)?, num(base)?, num(flags)?, num(width)?)
            }
            ["putstr", v] => Ins::PutStr(self.val(v)?, 0, 0),
            ["putsf", v, flags, width] => Ins::PutStr(self.val(v)?, num(flags)?, num(width)?),
            ["putc", v] => Ins::PutChr(self.val(v)?, 0, 0),
            ["putcf", v, flags, width] => Ins::PutChr(self.val(v)?, num(flags)?, num(width)?),
            ["putf", v, digits, flags, width] => Ins::PutFlt(self.val(v)?, num(digits)?, num(flags)?, num(width)?),
            ["sys", d, ref args @ ..] if args.len() == 7 => Ins::Sys(self.reg(d)?, self.vals(args)?),
            _ => return Err("unknown instruction".into()),
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Running
// ---------------------------------------------------------------------------------------------

fn narrow(c: Conv, v: i64) -> i64 {
    match c {
        Conv::I8 => v as i8 as i64,
        Conv::U8 => v as u8 as i64,
        Conv::I16 => v as i16 as i64,
        Conv::U16 => v as u16 as i64,
        Conv::I32 => v as i32 as i64,
        Conv::U32 => v as u32 as i64,
        Conv::I64 => v,
    }
}

fn holds(c: Cc, a: i64, b: i64) -> bool {
    match c {
        Cc::E => a == b,
        Cc::Ne => a != b,
        Cc::L => a < b,
        Cc::Le => a <= b,
        Cc::G => a > b,
        Cc::Ge => a >= b,
        Cc::B => (a as u64) < b as u64,
        Cc::Be => a as u64 <= b as u64,
        Cc::A => a as u64 > b as u64,
        Cc::Ae => a as u64 >= b as u64,
    }
}

fn binary(op: Bin, a: i64, b: i64) -> Result<i64, String> {
    let div = |v: Option<i64>| v.ok_or_else(|| if b == 0 { "division by zero".into() } else { "division overflow".to_string() });
    let (fa, fb) = (f64::from_bits(a as u64), f64::from_bits(b as u64));
    let f = |v: f64| v.to_bits() as i64;
    Ok(match op {
        Bin::Add => a.wrapping_add(b),
        Bin::Sub => a.wrapping_sub(b),
        Bin::Mul => a.wrapping_mul(b),
        Bin::And => a & b,
        Bin::Or => a | b,
        Bin::Xor => a ^ b,
        // Shift counts are taken modulo 64, as on x86.
        Bin::Shl => a.wrapping_shl(b as u32),
        Bin::Sar => a.wrapping_shr(b as u32),
        Bin::Shr => (a as u64).wrapping_shr(b as u32) as i64,
        Bin::Div => div(a.checked_div(b))?,
        Bin::Rem => div(a.checked_rem(b))?,
        Bin::UDiv => div((a as u64).checked_div(b as u64).map(|v| v as i64))?,
        Bin::URem => div((a as u64).checked_rem(b as u64).map(|v| v as i64))?,
        Bin::FAdd => f(fa + fb),
        Bin::FSub => f(fa - fb),
        Bin::FMul => f(fa * fb),
        Bin::FDiv => f(fa / fb),
        Bin::FRem => f(fa % fb),
        Bin::FEq => (fa == fb) as i64,
        Bin::FNe => (fa != fb) as i64,
        Bin::FLt => (fa < fb) as i64,
        Bin::FLe => (fa <= fb) as i64,
        Bin::FGt => (fa > fb) as i64,
        Bin::FGe => (fa >= fb) as i64,
    })
}

/// Truncates; what does not fit gives the smallest I64, as `cvttsd2si` does.
fn to_int(v: f64) -> i64 {
    if v >= -9223372036854775808.0 && v < 9223372036854775808.0 { v as i64 } else { i64::MIN }
}

/// The digits of a number: sign, zero padding and base as the native `_print_num`.
fn number(v: i64, base: u64, flags: u32, width: usize) -> Vec<u8> {
    let minus = flags & 1 != 0 && v < 0;
    let mut n = if minus { v.unsigned_abs() } else { v as u64 };
    let digits = if flags & 2 != 0 { b"0123456789ABCDEF" } else { b"0123456789abcdef" };
    let mut s = Vec::new();
    loop {
        s.push(digits[(n % base) as usize]);
        n /= base;
        if n == 0 {
            break;
        }
    }
    finish(s, minus, flags, width)
}

/// `%f`, with the native `_print_flt`'s rounding.
fn float(v: f64, digits: u32, flags: u32, width: usize) -> Vec<u8> {
    let a = v.abs();
    if v.is_nan() || a >= 9223372036854775808.0 {
        let word: &[u8] = if v.is_nan() { b"nan" } else if a.is_infinite() { b"inf" } else { b"huge" };
        let mut s = if v.is_sign_negative() && !v.is_nan() { b"-".to_vec() } else { Vec::new() };
        s.extend(word);
        return s;
    }
    let mut whole = a as i64;
    let scale = 10i64.wrapping_pow(digits);
    let mut frac = to_int(((a - whole as f64) * scale as f64).round_ties_even()) as u64;
    if frac >= scale as u64 {
        frac = frac.wrapping_sub(scale as u64);
        whole += 1;
    }
    let mut s = Vec::new();
    for _ in 0..digits {
        s.push(b'0' + (frac % 10) as u8);
        frac /= 10;
    }
    if digits > 0 {
        s.push(b'.');
    }
    loop {
        s.push(b'0' + (whole % 10) as u8);
        whole /= 10;
        if whole == 0 {
            break;
        }
    }
    finish(s, v.is_sign_negative(), flags, width)
}

/// Turns reversed digits around, after zeros up to `width` and the sign.
fn finish(mut s: Vec<u8>, minus: bool, flags: u32, width: usize) -> Vec<u8> {
    if flags & 8 != 0 {
        while s.len() + (minus as usize) < width {
            s.push(b'0');
        }
    }
    if minus {
        s.push(b'-');
    }
    s.reverse();
    s
}

enum Step {
    Next,
    Exit(u8),
}

struct Vm<'a> {
    funcs: Vec<Func>,
    memory: Vec<u8>,
    /// The registers of every call under way, one after the other.
    regs: Vec<i64>,
    frames: Vec<Frame>,
    handlers: Vec<Handler>,
    gosubs: Vec<usize>,
    sp: usize,
    top: u32,
    out: &'a mut dyn Write,
}

impl<'a> Vm<'a> {
    fn new(p: Program, out: &'a mut dyn Write) -> Vm<'a> {
        Vm {
            funcs: p.funcs,
            memory: p.memory,
            regs: Vec::new(),
            frames: Vec::new(),
            handlers: Vec::new(),
            gosubs: Vec::new(),
            sp: MEMORY,
            top: p.top,
            out,
        }
    }

    fn run(&mut self) -> Result<u8, String> {
        let funcs = std::mem::take(&mut self.funcs);
        let r = self.enter(&funcs, self.top, &[], None).and_then(|()| self.steps(&funcs));
        r.map_err(|e| match self.frames.last() {
            Some(f) => format!("vm: {e}, in `{}`", funcs[f.func as usize].name),
            None => format!("vm: {e}"),
        })
    }

    fn at(&self, a: i64, size: usize) -> Result<usize, String> {
        if a < NULL_PAGE as i64 || a as u64 > (MEMORY - size) as u64 {
            return Err(format!("bad address 0x{a:x}"));
        }
        Ok(a as usize)
    }

    fn read(&self, c: Conv, a: i64) -> Result<i64, String> {
        fn get<const N: usize>(vm: &Vm, a: i64) -> Result<[u8; N], String> {
            let at = vm.at(a, N)?;
            Ok(vm.memory[at..at + N].try_into().unwrap())
        }
        Ok(match c {
            Conv::I8 => get::<1>(self, a)?[0] as i8 as i64,
            Conv::U8 => get::<1>(self, a)?[0] as i64,
            Conv::I16 => i16::from_le_bytes(get(self, a)?) as i64,
            Conv::U16 => u16::from_le_bytes(get(self, a)?) as i64,
            Conv::I32 => i32::from_le_bytes(get(self, a)?) as i64,
            Conv::U32 => u32::from_le_bytes(get(self, a)?) as i64,
            Conv::I64 => i64::from_le_bytes(get(self, a)?),
        })
    }

    fn write(&mut self, c: Conv, a: i64, v: i64) -> Result<(), String> {
        let size = match c {
            Conv::I8 | Conv::U8 => 1,
            Conv::I16 | Conv::U16 => 2,
            Conv::I32 | Conv::U32 => 4,
            Conv::I64 => 8,
        };
        let at = self.at(a, size)?;
        self.memory[at..at + size].copy_from_slice(&v.to_le_bytes()[..size]);
        Ok(())
    }

    fn enter(&mut self, funcs: &[Func], func: u32, args: &[i64], dest: Option<u32>) -> Result<(), String> {
        let f = &funcs[func as usize];
        let params = self.sp - 8 * args.len().min(self.sp / 8);
        let bottom = params.checked_sub(8 * f.slots).filter(|&b| b >= MEMORY - STACK);
        let Some(bottom) = bottom.filter(|_| self.frames.len() < MAX_DEPTH) else {
            return Err("stack overflow".into());
        };
        self.memory[bottom..params].fill(0);
        for (k, a) in args.iter().enumerate() {
            self.memory[params + 8 * k..params + 8 * k + 8].copy_from_slice(&a.to_le_bytes());
        }
        let base = self.regs.len();
        self.regs.resize(base + f.regs, 0);
        let gosubs = self.gosubs.len();
        self.frames.push(Frame { func, pc: 0, base, params: params as i64, sp: self.sp, dest, gosubs });
        self.sp = bottom;
        Ok(())
    }

    fn steps(&mut self, funcs: &[Func]) -> Result<u8, String> {
        let mut args: Vec<i64> = Vec::new();
        'frame: loop {
            let depth = self.frames.len();
            let fr = &self.frames[depth - 1];
            let (base, params, mut pc) = (fr.base, fr.params, fr.pc);
            let code = &funcs[fr.func as usize].code;
            macro_rules! v {
                ($v:expr) => {
                    match $v {
                        Val::R(r) => self.regs[base + r as usize],
                        Val::I(n) => n,
                    }
                };
            }
            macro_rules! set {
                ($d:expr, $v:expr) => {{
                    let v = $v;
                    self.regs[base + $d as usize] = v;
                }};
            }
            loop {
                let Some(i) = code.get(pc) else { return Err("the code has no end".into()) };
                pc += 1;
                match i {
                    Ins::Mov(d, x) => set!(*d, v!(*x)),
                    Ins::Bin(op, d, x, y) => set!(*d, binary(*op, v!(*x), v!(*y))?),
                    Ins::Neg(d, x) => set!(*d, v!(*x).wrapping_neg()),
                    Ins::FNeg(d, x) => set!(*d, v!(*x) ^ i64::MIN),
                    Ins::IToF(d, x) => set!(*d, (v!(*x) as f64).to_bits() as i64),
                    Ins::FToI(d, x) => set!(*d, to_int(f64::from_bits(v!(*x) as u64))),
                    Ins::Set(c, d, x, y) => set!(*d, holds(*c, v!(*x), v!(*y)) as i64),
                    Ins::Ext(c, d, x) => set!(*d, narrow(*c, v!(*x))),
                    Ins::Load(c, d, a) => set!(*d, self.read(*c, v!(*a))?),
                    Ins::Store(c, a, x) => self.write(*c, v!(*a), v!(*x))?,
                    Ins::MemCopy(d, to, from, n) => {
                        let (to, from) = (v!(*to), v!(*from));
                        let (t, f) = (self.at(to, *n)?, self.at(from, *n)?);
                        // Upward, a byte at a time, as `rep movsb`: it matters if they overlap.
                        if t > f && t < f + n {
                            for k in 0..*n {
                                self.memory[t + k] = self.memory[f + k];
                            }
                        } else {
                            self.memory.copy_within(f..f + n, t);
                        }
                        set!(*d, to);
                    }
                    Ins::Frame(d, off) => set!(*d, params + off),
                    Ins::FrameLoad(c, d, off) => set!(*d, self.read(*c, params + off)?),
                    Ins::FrameStore(c, off, x) => self.write(Conv::I64, params + off, narrow(*c, v!(*x)))?,
                    Ins::Jmp(l) => pc = *l as usize,
                    Ins::CmpJmp(c, x, y, l) => {
                        if holds(*c, v!(*x), v!(*y)) {
                            pc = *l as usize;
                        }
                    }
                    Ins::TestJmp(x, nz, l) => {
                        if (v!(*x) != 0) == *nz {
                            pc = *l as usize;
                        }
                    }
                    Ins::Call(..) | Ins::CallPtr(..) => {
                        let (d, func, list) = match i {
                            Ins::Call(d, func, list) => (*d, *func, list),
                            Ins::CallPtr(d, target, list) => {
                                let t = v!(*target);
                                let k = t.wrapping_sub(CODE);
                                if k < 0 || k % 16 != 0 || k / 16 >= funcs.len() as i64 {
                                    return Err(format!("call to bad address 0x{t:x}"));
                                }
                                (*d, (k / 16) as u32, list)
                            }
                            _ => unreachable!(),
                        };
                        args.clear();
                        args.extend(list.iter().map(|a| v!(*a)));
                        self.frames[depth - 1].pc = pc;
                        self.enter(funcs, func, &args, d)?;
                        continue 'frame;
                    }
                    Ins::Ret(x) => {
                        let result = v!(*x);
                        let fr = self.frames.pop().unwrap();
                        self.sp = fr.sp;
                        self.regs.truncate(fr.base);
                        self.gosubs.truncate(fr.gosubs);
                        let Some(caller) = self.frames.last() else { return Ok(0) };
                        if let Some(d) = fr.dest {
                            self.regs[caller.base + d as usize] = result;
                        }
                        continue 'frame;
                    }
                    Ins::Try(l) => {
                        self.handlers.push(Handler { frames: depth, gosubs: self.gosubs.len(), pc: *l as usize })
                    }
                    Ins::Untry(n) => {
                        let left = self.handlers.len().checked_sub(*n).ok_or("`untry` without `try`")?;
                        self.handlers.truncate(left);
                    }
                    Ins::Throw => {
                        let Some(h) = self.handlers.pop() else {
                            self.out.flush().map_err(|e| e.to_string())?;
                            eprintln!("unhandled exception");
                            return Ok(1);
                        };
                        if h.frames > depth {
                            return Err("the function of a `try` has returned".into());
                        }
                        if let Some(gone) = self.frames.get(h.frames) {
                            // The frame above the handler's holds what was in use below it.
                            self.regs.truncate(gone.base);
                            self.sp = gone.sp;
                        }
                        self.frames.truncate(h.frames);
                        self.gosubs.truncate(h.gosubs);
                        self.frames[h.frames - 1].pc = h.pc;
                        continue 'frame;
                    }
                    Ins::Gosub(l) => {
                        if self.gosubs.len() >= MAX_DEPTH {
                            return Err("stack overflow".into());
                        }
                        self.gosubs.push(pc);
                        pc = *l as usize;
                    }
                    Ins::GosubRet => {
                        if self.gosubs.len() <= self.frames[depth - 1].gosubs {
                            return Err("`gosubret` without `gosub`".into());
                        }
                        pc = self.gosubs.pop().unwrap();
                    }
                    Ins::Puts(b) => self.put(b)?,
                    Ins::PutNum(x, base, flags, width) => {
                        let s = number(v!(*x), *base, *flags, *width);
                        self.pad(&s, *flags, *width)?;
                    }
                    Ins::PutStr(x, flags, width) => {
                        let a = v!(*x);
                        let s = if a == 0 { Vec::new() } else { self.string(a)?.to_vec() };
                        self.pad(&s, *flags, *width)?;
                    }
                    Ins::PutChr(x, flags, width) => {
                        let b = v!(*x).to_le_bytes();
                        let n = b.iter().position(|&c| c == 0).unwrap_or(8);
                        self.pad(&b[..n], *flags, *width)?;
                    }
                    Ins::PutFlt(x, digits, flags, width) => {
                        let s = float(f64::from_bits(v!(*x) as u64), *digits, *flags, *width);
                        self.pad(&s, *flags, *width)?;
                    }
                    Ins::Sys(d, list) => {
                        let mut a = [0; 7];
                        for (to, from) in a.iter_mut().zip(list) {
                            *to = v!(*from);
                        }
                        let mut result = 0;
                        if let Step::Exit(status) = self.sys(a, &mut result)? {
                            return Ok(status);
                        }
                        set!(*d, result);
                    }
                }
            }
        }
    }

    /// The NUL-terminated string at `a`.
    fn string(&self, a: i64) -> Result<&[u8], String> {
        let rest = &self.memory[self.at(a, 1)?..];
        let n = rest.iter().position(|&c| c == 0).ok_or("a string runs off the end of memory")?;
        Ok(&rest[..n])
    }

    fn put(&mut self, b: &[u8]) -> Result<(), String> {
        self.out.write_all(b).map_err(|e| e.to_string())
    }

    fn pad(&mut self, s: &[u8], flags: u32, width: usize) -> Result<(), String> {
        let spaces = vec![b' '; width.saturating_sub(s.len())];
        let (first, last) = if flags & 4 != 0 { (s, &spaces[..]) } else { (&spaces[..], s) };
        self.put(first)?;
        self.put(last)
    }

    /// The system calls a program may make. The others fail with ENOSYS.
    fn sys(&mut self, a: [i64; 7], result: &mut i64) -> Result<Step, String> {
        const EBADF: i64 = -9;
        const EFAULT: i64 = -14;
        const ENOSYS: i64 = -38;
        let [n, x, y, z, ..] = a;
        let span = |vm: &Self| {
            let len = usize::try_from(z).ok().filter(|&l| l <= MEMORY)?;
            let at = vm.at(y, len).ok()?;
            Some(at..at + len)
        };
        *result = match n {
            // read
            0 if x == 0 => match span(self) {
                Some(r) => {
                    self.out.flush().map_err(|e| e.to_string())?;
                    std::io::stdin().read(&mut self.memory[r]).map_or(-5, |n| n as i64)
                }
                None => EFAULT,
            },
            // write
            1 if x == 1 || x == 2 => match span(self) {
                Some(r) => {
                    let data = &self.memory[r];
                    if x == 1 {
                        self.out.write_all(data).map_err(|e| e.to_string())?;
                    } else {
                        self.out.flush().map_err(|e| e.to_string())?;
                        let _ = std::io::stderr().write_all(data);
                    }
                    z
                }
                None => EFAULT,
            },
            0 | 1 => EBADF,
            // nanosleep
            35 => {
                let (s, ns) = (self.read(Conv::I64, x)?, self.read(Conv::I64, x.wrapping_add(8))?);
                if s < 0 || !(0..1_000_000_000).contains(&ns) {
                    -22
                } else {
                    self.out.flush().map_err(|e| e.to_string())?;
                    std::thread::sleep(std::time::Duration::new(s as u64, ns as u32));
                    0
                }
            }
            // clock_gettime, of the real-time clock whichever is asked for
            228 => {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
                self.write(Conv::I64, y, now.as_secs() as i64)?;
                self.write(Conv::I64, y.wrapping_add(8), now.subsec_nanos() as i64)?;
                0
            }
            // exit, exit_group
            60 | 231 => return Ok(Step::Exit(x as u8)),
            _ => ENOSYS,
        };
        Ok(Step::Next)
    }
}

#[cfg(test)]
mod tests {
    use super::run;

    fn output(src: &str) -> (Result<u8, String>, String) {
        let code = crate::compile_to_bytecode(src.as_bytes(), None).unwrap();
        let mut out = Vec::new();
        let r = run(&code, &mut out);
        (r, String::from_utf8_lossy(&out).into())
    }

    fn fault(src: &str) -> String {
        output(src).0.unwrap_err()
    }

    #[test]
    fn faults_end_the_program_with_a_message() {
        assert_eq!(fault("U0 F(I64 *p) { *p = 1; } F(NULL);"), "vm: bad address 0x0, in `F`");
        assert_eq!(fault("I64 F(I64 a) { return 5 / a; } F(0);"), "vm: division by zero, in `F`");
        assert!(fault("I64 F(I64 a) { return F(a + 1) + 1; } F(0);").starts_with("vm: stack overflow"));
        assert!(fault("I64 (*f)(I64 a) = 5; f(1);").starts_with("vm: call to bad address 0x5"));
    }

    #[test]
    fn output_before_a_fault_and_exit_status_are_kept() {
        let (r, out) = output("\"a\\n\"; I64 z = 0; \"%d\\n\", 1 / z;");
        assert!(r.is_err());
        assert_eq!(out, "a\n");
        assert_eq!(output("\"b\"; SysExit(7); \"c\";"), (Ok(7), "b".into()));
        assert_eq!(output("\"d\"; throw('X'); \"e\";"), (Ok(1), "d".into()));
    }

    #[test]
    fn files_and_processes_are_out_of_reach() {
        let (r, out) = output("\"%d %d %d\", SysOpen(\"/etc/passwd\"), SysFork(), FileFind(\"/etc/passwd\");");
        assert_eq!((r, out.as_str()), (Ok(0), "-38 -38 0"));
    }

    #[test]
    fn malformed_bytecode_is_refused() {
        for (code, why) in [
            ("", "no function `__top`"),
            ("hcb 9\nfn __top 0 0 0\nend\n", "version 9"),
            ("hcb 3\nfn __top 0 1 0\nmov r1 #0\nend\n", "out of range"),
            ("hcb 3\nfn __top 0 1 0\njmp 4\nend\n", "missing label"),
            ("hcb 3\nfn __top 0 1 0\ncall - F\nend\n", "no function `F`"),
            ("hcb 3\nfn __top 0 1 0\nmov r0 #1\nend\n", "no end"),
            ("hcb 3\nfn __top 0 1 0\nmov r0 #1\n", "no `end`"),
            ("hcb 3\nfn __top 0 1 0\ngosubret\nend\n", "without `gosub`"),
        ] {
            let e = run(code, &mut Vec::new()).unwrap_err();
            assert!(e.contains(why), "{code:?}: {e}");
        }
    }
}
