//! A small x86-64 assembler for exactly the Intel-syntax subset that `codegen` emits, plus a
//! static ELF writer, so that `hcc` needs neither `as` nor `ld`.
//!
//! Backward jumps to nearby text labels use short displacements. Forward references
//! use fixed-width fields so one pass plus fix-ups is enough.

use crate::dynlib::Imports;
use std::collections::HashMap;

/// The dynamic loader of a program that uses C libraries.
pub const INTERP: &str = "/lib64/ld-linux-x86-64.so.2";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sec {
    Text,
    Rodata,
    Bss,
    /// Directives for sections that are dropped (`.note.GNU-stack`).
    Null,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Reg {
    n: u8,
    /// Width in bytes (16 for an xmm register).
    size: u8,
}

#[derive(Clone, Debug)]
struct Mem {
    base: Option<u8>,
    index: Option<u8>,
    /// log2 of the index scale (`rax*8` is 3).
    scale: u8,
    disp: i64,
    rip_sym: Option<String>,
    size: Option<u8>,
    /// Segment-override prefix byte (0x64 for `fs:`, 0x65 for `gs:`).
    seg: Option<u8>,
}

#[derive(Clone, Debug)]
enum Op {
    Reg(Reg),
    Imm(i64),
    Mem(Mem),
    Sym(String),
    /// An x87 stack register `st(i)`.
    St(u8),
}

#[derive(Debug)]
struct Fixup {
    sec: Sec,
    /// Where the 32-bit displacement lives, and the offset the CPU measures it from.
    at: usize,
    end: usize,
    sym: String,
    line: usize,
    /// 0 for a displacement; else the width of a `.short`/`.long`/`.quad` field that takes the
    /// symbol's address.
    abs: usize,
}

#[derive(Default, Debug)]
pub struct Asm {
    text: Vec<u8>,
    rodata: Vec<u8>,
    bss: usize,
    syms: HashMap<String, (Sec, usize)>,
    fixups: Vec<Fixup>,
    /// `.extern` symbols, which come from shared libraries.
    externs: Vec<String>,
}

const REGS64: [&str; 16] = [
    "rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15",
];
const REGS32: [&str; 16] = [
    "eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi", "r8d", "r9d", "r10d", "r11d", "r12d", "r13d", "r14d", "r15d",
];
const REGS16: [&str; 16] = [
    "ax", "cx", "dx", "bx", "sp", "bp", "si", "di", "r8w", "r9w", "r10w", "r11w", "r12w", "r13w", "r14w", "r15w",
];
const REGS8: [&str; 16] = [
    "al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil", "r8b", "r9b", "r10b", "r11b", "r12b", "r13b", "r14b", "r15b",
];

fn parse_reg(s: &str) -> Option<Reg> {
    // Select the width before looking up the register number. Symbols and
    // immediates are common here too, especially in address expressions.
    let (tab, size) = match s.as_bytes() {
        [b'x', b'm', b'm', ..] => {
            let n: u8 = s[3..].parse().ok()?;
            return (n < 16).then_some(Reg { n, size: 16 });
        }
        [b'r', b'0'..=b'9', .., b'd'] | [b'e', _, _] => (&REGS32, 4),
        [b'r', b'0'..=b'9', .., b'w'] => (&REGS16, 2),
        [b'r', b'0'..=b'9', .., b'b'] | [_, b'l'] | [_, _, b'l'] => (&REGS8, 1),
        [b'r', _] | [b'r', _, _] => (&REGS64, 8),
        [_, b'x' | b'p' | b'i'] => (&REGS16, 2),
        _ => return None,
    };
    let n = tab.iter().position(|r| *r == s)?;
    Some(Reg { n: n as u8, size })
}

/// Full register for an address immediate. TempleOS also uses 32-bit
/// destinations for labels because its code normally lives below 4 GiB.
pub(crate) fn address_register(s: &str) -> Option<&'static str> {
    parse_reg(s).filter(|r| matches!(r.size, 4 | 8)).map(|r| REGS64[r.n as usize])
}

fn parse_num(s: &str) -> Option<i64> {
    let (neg, t) = match s.strip_prefix('-') {
        Some(t) => (true, t),
        None => (false, s),
    };
    let v = match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        Some(h) => u64::from_str_radix(h, 16).ok()? as i64,
        None => t.parse::<u64>().ok()? as i64,
    };
    Some(if neg { v.wrapping_neg() } else { v })
}

fn parse_mem(inner: &str, size: Option<u8>) -> Result<Mem, String> {
    let mut m = Mem { base: None, index: None, scale: 0, disp: 0, rip_sym: None, size, seg: None };
    let mut sign = 1i64;
    let mut rip = false;
    let mut start = 0;
    for (end, sep) in inner.match_indices(['+', '-']).chain([(inner.len(), "")]) {
        let t = inner[start..end].trim();
        let sg = sign;
        sign = if sep == "-" { -1 } else { 1 };
        start = end + 1;
        if t.is_empty() {
            continue;
        }
        if t == "rip" {
            rip = true;
        } else if let Some((a, b)) = t.split_once('*') {
            // `rax*8` or `8*rax`: a scaled index.
            let (a, b) = (a.trim(), b.trim());
            let (r, k) = match (parse_reg(a), parse_reg(b)) {
                (Some(r), None) => (r, parse_num(b)),
                (None, Some(r)) => (r, parse_num(a)),
                _ => return Err(format!("bad address component '{t}'")),
            };
            let scale = match k {
                Some(1) => 0,
                Some(2) => 1,
                Some(4) => 2,
                Some(8) => 3,
                _ => return Err(format!("bad scale in '{t}'")),
            };
            if sg < 0 || r.size != 8 || r.n == 4 || m.index.is_some() {
                return Err(format!("bad index in '{t}'"));
            }
            (m.index, m.scale) = (Some(r.n), scale);
        } else if let Some(r) = parse_reg(t).filter(|r| r.size == 8) {
            if sg < 0 {
                return Err("a register cannot be subtracted".into());
            }
            if m.base.is_none() {
                m.base = Some(r.n);
            } else if m.index.is_none() && r.n != 4 {
                m.index = Some(r.n);
            } else if m.index.is_none() && m.base != Some(4) {
                // `[rax + rsp]`: rsp cannot be an index, so it becomes the base.
                m.index = m.base.replace(r.n);
            } else {
                return Err("too many registers in address".into());
            }
        } else if let Some(n) = parse_num(t) {
            m.disp += sg * n;
        } else if rip {
            m.rip_sym = Some(t.to_owned());
        } else {
            return Err(format!("bad address component '{t}'"));
        }
    }
    if rip && m.rip_sym.is_none() {
        return Err("rip-relative address needs a symbol".into());
    }
    Ok(m)
}

fn parse_op(s: &str) -> Result<Op, String> {
    let s = s.trim();
    let mut size = None;
    let mut rest = s;
    for (p, n) in [("byte ptr", 1u8), ("word ptr", 2), ("dword ptr", 4), ("qword ptr", 8), ("tbyte ptr", 10)] {
        if let Some(r) = s.strip_prefix(p) {
            size = Some(n);
            rest = r.trim();
        }
    }
    // `fs:[...]` / `gs:[...]`: a segment override.
    let (seg, rest) = match rest.get(..3) {
        Some("fs:") => (Some(0x64), rest[3..].trim()),
        Some("gs:") => (Some(0x65), rest[3..].trim()),
        _ => (None, rest),
    };
    if let Some(inner) = rest.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        let mut m = parse_mem(inner, size)?;
        m.seg = seg;
        return Ok(Op::Mem(m));
    }
    if seg.is_some() {
        return Err(format!("cannot parse operand '{s}'"));
    }
    if let Some(r) = parse_reg(rest) {
        return Ok(Op::Reg(r));
    }
    if rest == "st" {
        return Ok(Op::St(0));
    }
    if let Some(i) = rest.strip_prefix("st(").and_then(|r| r.strip_suffix(')')).and_then(|n| n.parse::<u8>().ok()).filter(|i| *i < 8) {
        return Ok(Op::St(i));
    }
    if let Some(n) = parse_num(rest) {
        return Ok(Op::Imm(n));
    }
    if rest.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '$')) && !rest.is_empty() {
        return Ok(Op::Sym(rest.to_string()));
    }
    Err(format!("cannot parse operand '{s}'"))
}

fn fits8(n: i64) -> bool {
    (-128..=127).contains(&n)
}
fn fits32(n: i64) -> bool {
    i32::try_from(n).is_ok()
}

const CC: [(&str, u8); 30] = [
    ("o", 0), ("no", 1), ("b", 2), ("c", 2), ("nae", 2), ("ae", 3), ("nc", 3), ("nb", 3), ("e", 4), ("z", 4),
    ("ne", 5), ("nz", 5), ("be", 6), ("na", 6), ("a", 7), ("nbe", 7), ("s", 8), ("ns", 9), ("p", 10), ("pe", 10),
    ("np", 11), ("po", 11), ("l", 12), ("nge", 12), ("ge", 13), ("nl", 13), ("le", 14), ("ng", 14), ("g", 15), ("nle", 15),
];

fn cc(name: &str) -> Option<u8> {
    CC.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

/// The `rm` half of a ModRM encoding.
enum Rm<'a> {
    Reg(Reg),
    Mem(&'a Mem),
}

impl Asm {
    fn sec_mut(&mut self, s: Sec) -> Option<&mut Vec<u8>> {
        match s {
            Sec::Text => Some(&mut self.text),
            Sec::Rodata => Some(&mut self.rodata),
            _ => None,
        }
    }

    fn assemble(src: &str) -> Result<Asm, String> {
        let mut a = Asm::default();
        let mut sec = Sec::Text;
        for (i, raw) in src.lines().enumerate() {
            let line = i + 1;
            let mut l = raw.trim();
            if l.is_empty() {
                continue;
            }
            // A leading `label:` (possibly followed by a directive).
            if let Some(colon) = l.find(':')
                && !l[..colon].contains(char::is_whitespace)
                && (!l.starts_with('.') || l.starts_with(".L"))
            {
                let name = l[..colon].to_string();
                let off = match sec {
                    Sec::Text => a.text.len(),
                    Sec::Rodata => a.rodata.len(),
                    Sec::Bss => a.bss,
                    Sec::Null => 0,
                };
                if a.syms.insert(name.clone(), (sec, off)).is_some() {
                    return Err(format!("asm line {line}: duplicate label '{name}'"));
                }
                l = l[colon + 1..].trim();
                if l.is_empty() {
                    continue;
                }
            }
            a.line(&mut sec, l, line).map_err(|e| format!("asm line {line}: {e}: `{raw}`"))?;
        }
        Ok(a)
    }

    fn line(&mut self, sec: &mut Sec, l: &str, line: usize) -> Result<(), String> {
        if let Some(d) = l.strip_prefix('.') {
            let (name, args) = d.split_once(char::is_whitespace).unwrap_or((d, ""));
            let args = args.trim();
            match name {
                "intel_syntax" | "globl" => {}
                "extern" => self.externs.push(args.to_string()),
                "text" => *sec = Sec::Text,
                "data" => *sec = Sec::Rodata,
                "section" => {
                    *sec = match args.split(',').next().unwrap_or("").trim() {
                        ".text" => Sec::Text,
                        ".rodata" => Sec::Rodata,
                        ".bss" => Sec::Bss,
                        _ => Sec::Null,
                    }
                }
                "balign" => {
                    let n = parse_num(args).filter(|n| *n > 0).ok_or("bad .balign")? as usize;
                    match *sec {
                        Sec::Bss => self.bss = self.bss.next_multiple_of(n),
                        s => {
                            if let Some(v) = self.sec_mut(s) {
                                let to = v.len().next_multiple_of(n);
                                v.resize(to, if s == Sec::Text { 0x90 } else { 0 });
                            }
                        }
                    }
                }
                "zero" => {
                    let n = parse_num(args).ok_or("bad .zero")? as usize;
                    match *sec {
                        Sec::Bss => self.bss += n,
                        s => {
                            if let Some(v) = self.sec_mut(s) {
                                v.extend(std::iter::repeat_n(0, n));
                            }
                        }
                    }
                }
                "byte" => {
                    let bytes = self.sec_mut(*sec).ok_or(".byte outside text/rodata")?;
                    for p in args.split(',') {
                        bytes.push(parse_num(p.trim()).ok_or("bad .byte value")? as u8);
                    }
                }
                "short" | "long" | "quad" => {
                    let size = match name {
                        "short" => 2,
                        "long" => 4,
                        _ => 8,
                    };
                    for p in args.split(',').map(str::trim) {
                        // A number, or `sym`, `sym+n`, `sym-n`.
                        let (sym, n) = match parse_num(p) {
                            Some(n) => (None, n),
                            None => {
                                let cut = p.find(['+', '-']).unwrap_or(p.len());
                                let (sym, add) = p.split_at(cut);
                                let n = match add {
                                    "" => Some(0),
                                    _ => parse_num(add.strip_prefix('+').unwrap_or(add)),
                                };
                                if sym.is_empty() {
                                    return Err(format!("bad .{name} value"));
                                }
                                (Some(sym.trim().to_string()), n.ok_or(format!("bad .{name} value"))?)
                            }
                        };
                        let out = self.sec_mut(*sec).ok_or(format!(".{name} outside text/rodata"))?;
                        let at = out.len();
                        out.extend(&n.to_le_bytes()[..size]);
                        if let Some(sym) = sym {
                            self.fixups.push(Fixup { sec: *sec, at, end: at + size, sym, line, abs: size });
                        }
                    }
                }
                "ascii" => {
                    let body = args.strip_prefix('"').and_then(|r| r.strip_suffix('"')).ok_or("bad .ascii")?;
                    let mut bytes = Vec::new();
                    let mut it = body.chars();
                    while let Some(c) = it.next() {
                        if c == '\\' {
                            bytes.push(match it.next() {
                                Some('n') => b'\n',
                                Some('t') => b'\t',
                                Some('\\') => b'\\',
                                Some('"') => b'"',
                                Some('0') => 0,
                                _ => return Err("unknown escape in .ascii".into()),
                            });
                        } else {
                            let mut b = [0u8; 4];
                            bytes.extend(c.encode_utf8(&mut b).as_bytes());
                        }
                    }
                    self.sec_mut(*sec).ok_or(".ascii outside text/rodata")?.extend(bytes);
                }
                _ => return Err(format!("unsupported directive .{name}")),
            }
            return Ok(());
        }
        if *sec != Sec::Text {
            return Err("instruction outside .text".into());
        }
        let (mn, rest) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
        let rest = rest.trim();
        // `lock` (alone on its line, as TempleOS writes it, or before an instruction).
        if mn == "lock" {
            self.text.push(0xF0);
            return if rest.is_empty() { Ok(()) } else { self.line(sec, rest, line) };
        }
        // String instructions, alone or after `rep`/`repe`/`repz` (F3) or `repne`/`repnz` (F2).
        let (prefix, op) = match mn {
            "rep" | "repe" | "repz" => (Some(0xF3), rest),
            "repne" | "repnz" => (Some(0xF2), rest),
            _ => (None, l),
        };
        if let Some(bytes) = string_op(op) {
            self.text.extend(prefix);
            self.text.extend(bytes);
            return Ok(());
        }
        if prefix.is_some() {
            return Err("unsupported rep instruction".into());
        }
        // The supported Intel syntax uses commas only between operands.
        let mut ops = [Op::Imm(0), Op::Imm(0), Op::Imm(0)];
        let mut count = 0;
        for arg in rest.split_terminator(',') {
            let dst = ops.get_mut(count).ok_or("too many operands")?;
            *dst = parse_op(arg)?;
            count += 1;
        }
        self.insn(mn, &ops[..count], line)
    }

    /// Emit prefix, REX, opcode, ModRM (+SIB, displacement). `imm_len` is the size of an immediate
    /// that will follow, needed for RIP-relative displacements.
    #[allow(clippy::too_many_arguments)]
    fn modrm(&mut self, prefix: Option<u8>, w: bool, opcode: &[u8], reg: u8, rm: Rm, imm_len: usize, line: usize, byte_regs: &[Reg]) {
        let (x, b) = match &rm {
            Rm::Reg(r) => (0, r.n >> 3),
            Rm::Mem(m) => (m.index.map_or(0, |n| n >> 3), m.base.map_or(0, |n| n >> 3)),
        };
        let force = byte_regs.iter().any(|r| r.size == 1 && (4..8).contains(&r.n));
        let rex = 0x40 | (w as u8) << 3 | (reg >> 3) << 2 | x << 1 | b;
        if let Rm::Mem(Mem { seg: Some(sp), .. }) = &rm {
            self.text.push(*sp);
        }
        if let Some(p) = prefix {
            self.text.push(p);
        }
        if rex != 0x40 || force {
            self.text.push(rex);
        }
        self.text.extend(opcode);
        let reg = reg & 7;
        match rm {
            Rm::Reg(r) => self.text.push(0xC0 | reg << 3 | (r.n & 7)),
            Rm::Mem(m) => {
                if let Some(sym) = &m.rip_sym {
                    self.text.push(reg << 3 | 5);
                    let at = self.text.len();
                    // The addend (`[rip + sym + 8]`) waits in the field; linking adds the distance.
                    self.text.extend((m.disp as i32).to_le_bytes());
                    self.fixups.push(Fixup { sec: Sec::Text, at, end: at + 4 + imm_len, sym: sym.clone(), line, abs: 0 });
                    return;
                }
                let Some(base) = m.base else {
                    // No base register: `[index*scale + disp32]`, or an absolute `[disp32]`.
                    self.text.push(reg << 3 | 4);
                    self.text.push(m.scale << 6 | m.index.map_or(4, |n| n & 7) << 3 | 5);
                    self.text.extend((m.disp as i32).to_le_bytes());
                    return;
                };
                let need_sib = m.index.is_some() || base & 7 == 4;
                let (md, d8) = if m.disp == 0 && base & 7 != 5 {
                    (0u8, false)
                } else if fits8(m.disp) {
                    (1, true)
                } else {
                    (2, false)
                };
                self.text.push(md << 6 | reg << 3 | if need_sib { 4 } else { base & 7 });
                if need_sib {
                    let idx = m.index.map_or(4, |n| n & 7);
                    self.text.push(m.scale << 6 | idx << 3 | (base & 7));
                }
                match md {
                    1 => self.text.push(if d8 { m.disp as i8 as u8 } else { 0 }),
                    2 => self.text.extend((m.disp as i32).to_le_bytes()),
                    _ => {}
                }
            }
        }
    }

    fn imm(&mut self, n: i64, size: usize) {
        self.text.extend(&n.to_le_bytes()[..size]);
    }

    /// A known label in this section has a fixed distance from the next instruction.
    /// Keep forward jumps wide so alignment and outstanding fix-ups never move.
    fn jump(&mut self, short: u8, near: &[u8], sym: &str, line: usize) {
        if let Some(&(Sec::Text, target)) = self.syms.get(sym)
            && let Ok(disp) = i8::try_from(target as i64 - (self.text.len() as i64 + 2))
        {
            self.text.extend([short, disp as u8]);
        } else {
            self.branch(near, sym, line);
        }
    }

    fn branch(&mut self, opcode: &[u8], sym: &str, line: usize) {
        self.text.extend(opcode);
        let at = self.text.len();
        self.text.extend([0; 4]);
        self.fixups.push(Fixup { sec: Sec::Text, at, end: at + 4, sym: sym.to_string(), line, abs: 0 });
    }

    /// x87 floating point. `None` when `mn` is not an x87 mnemonic.
    fn x87(&mut self, mn: &str, ops: &[Op], line: usize) -> Option<Result<(), String>> {
        use Op::*;
        const NOARG: [(&str, &[u8]); 34] = [
            ("fld1", &[0xD9, 0xE8]), ("fldl2t", &[0xD9, 0xE9]), ("fldl2e", &[0xD9, 0xEA]), ("fldpi", &[0xD9, 0xEB]),
            ("fldlg2", &[0xD9, 0xEC]), ("fldln2", &[0xD9, 0xED]), ("fldz", &[0xD9, 0xEE]), ("fchs", &[0xD9, 0xE0]),
            ("fabs", &[0xD9, 0xE1]), ("ftst", &[0xD9, 0xE4]), ("fxam", &[0xD9, 0xE5]), ("f2xm1", &[0xD9, 0xF0]),
            ("fyl2x", &[0xD9, 0xF1]), ("fptan", &[0xD9, 0xF2]), ("fpatan", &[0xD9, 0xF3]), ("fxtract", &[0xD9, 0xF4]),
            ("fprem1", &[0xD9, 0xF5]), ("fdecstp", &[0xD9, 0xF6]), ("fincstp", &[0xD9, 0xF7]), ("fprem", &[0xD9, 0xF8]),
            ("fyl2xp1", &[0xD9, 0xF9]), ("fsqrt", &[0xD9, 0xFA]), ("fsincos", &[0xD9, 0xFB]), ("frndint", &[0xD9, 0xFC]),
            ("fscale", &[0xD9, 0xFD]), ("fsin", &[0xD9, 0xFE]), ("fcos", &[0xD9, 0xFF]), ("fnop", &[0xD9, 0xD0]),
            ("fcompp", &[0xDE, 0xD9]), ("fninit", &[0xDB, 0xE3]), ("finit", &[0x9B, 0xDB, 0xE3]),
            ("fnclex", &[0xDB, 0xE2]), ("fclex", &[0x9B, 0xDB, 0xE2]), ("fwait", &[0x9B]),
        ];
        // Arithmetic: the /digit in D8/DC memory forms, and the row in the register forms.
        const ARITH: [(&str, u8); 6] = [("fadd", 0), ("fmul", 1), ("fsub", 4), ("fsubr", 5), ("fdiv", 6), ("fdivr", 7)];
        if let Some((_, b)) = NOARG.iter().find(|(n, _)| *n == mn) {
            if !ops.is_empty() {
                return Some(Err(format!("`{mn}` takes no operands")));
            }
            self.text.extend(*b);
            return Some(Ok(()));
        }
        let arith = ARITH.iter().find(|(n, _)| *n == mn).map(|(_, d)| *d);
        let arith_p = mn.strip_suffix('p').and_then(|m| ARITH.iter().find(|(n, _)| *n == m)).map(|(_, d)| *d);
        let mem = |me: &mut Self, opcode: &[u8], digit: u8, m: &self::Mem| me.modrm(None, false, opcode, digit, Rm::Mem(m), 0, line, &[]);
        let bad = || Some(Err(format!("unsupported operands for `{mn}`")));
        let size = |m: &self::Mem| m.size.unwrap_or(0);
        match (mn, ops) {
            ("fstsw" | "fnstsw", [Reg(r)]) if r.n == 0 && r.size == 2 => {
                if mn == "fstsw" {
                    self.text.push(0x9B);
                }
                self.text.extend([0xDF, 0xE0]);
            }
            ("fstsw" | "fnstsw" | "fstcw" | "fnstcw", [Mem(m)]) => {
                if !mn.starts_with("fn") {
                    self.text.push(0x9B);
                }
                let (op, d) = if mn.ends_with("sw") { (0xDD, 7) } else { (0xD9, 7) };
                mem(self, &[op], d, m);
            }
            ("fldcw", [Mem(m)]) => mem(self, &[0xD9], 5, m),
            ("fxsave" | "fxrstor", [Mem(m)]) => mem(self, &[0x0F, 0xAE], (mn == "fxrstor") as u8, m),
            ("fld" | "fst" | "fstp", [Mem(m)]) => {
                let d = match mn {
                    "fld" => 0,
                    "fst" => 2,
                    _ => 3,
                };
                match size(m) {
                    4 => mem(self, &[0xD9], d, m),
                    8 => mem(self, &[0xDD], d, m),
                    10 if d != 2 => mem(self, &[0xDB], if d == 0 { 5 } else { 7 }, m),
                    _ => return bad(),
                }
            }
            ("fild" | "fist" | "fistp" | "fisttp", [Mem(m)]) => {
                let (op, d) = match (mn, size(m)) {
                    ("fild", 2) => (0xDF, 0),
                    ("fild", 4) => (0xDB, 0),
                    ("fild", 8) => (0xDF, 5),
                    ("fist", 2) => (0xDF, 2),
                    ("fist", 4) => (0xDB, 2),
                    ("fistp", 2) => (0xDF, 3),
                    ("fistp", 4) => (0xDB, 3),
                    ("fistp", 8) => (0xDF, 7),
                    ("fisttp", 2) => (0xDF, 1),
                    ("fisttp", 4) => (0xDB, 1),
                    ("fisttp", 8) => (0xDD, 1),
                    _ => return bad(),
                };
                mem(self, &[op], d, m);
            }
            ("fld", [St(i)]) => self.text.extend([0xD9, 0xC0 + i]),
            ("fxch", [St(i)]) => self.text.extend([0xD9, 0xC8 + i]),
            ("fxch", []) => self.text.extend([0xD9, 0xC9]),
            ("fst", [St(i)]) => self.text.extend([0xDD, 0xD0 + i]),
            ("fstp", [St(i)]) => self.text.extend([0xDD, 0xD8 + i]),
            ("ffree", [St(i)]) => self.text.extend([0xDD, 0xC0 + i]),
            ("fcom", [St(i)]) => self.text.extend([0xD8, 0xD0 + i]),
            ("fcomp", [St(i)]) => self.text.extend([0xD8, 0xD8 + i]),
            ("fcom" | "fcomp", [Mem(m)]) => {
                let d = if mn == "fcom" { 2 } else { 3 };
                match size(m) {
                    4 => mem(self, &[0xD8], d, m),
                    8 => mem(self, &[0xDC], d, m),
                    _ => return bad(),
                }
            }
            ("fcomi" | "fcomip" | "fucomi" | "fucomip", [St(0), St(i)]) => {
                let (op, base) = match mn {
                    "fcomi" => (0xDB, 0xF0),
                    "fcomip" => (0xDF, 0xF0),
                    "fucomi" => (0xDB, 0xE8),
                    _ => (0xDF, 0xE8),
                };
                self.text.extend([op, base + i]);
            }
            _ if arith.is_some() => {
                let d = arith.unwrap();
                match ops {
                    [Mem(m)] if size(m) == 4 => mem(self, &[0xD8], d, m),
                    [Mem(m)] if size(m) == 8 => mem(self, &[0xDC], d, m),
                    // st(0) op= st(i)
                    [St(0), St(i)] => self.text.extend([0xD8, 0xC0 + d * 8 + i]),
                    // st(i) op= st(0): DC swaps the sub/subr and div/divr rows.
                    [St(i), St(0)] => self.text.extend([0xDC, 0xC0 + (if d >= 4 { d ^ 1 } else { d }) * 8 + i]),
                    _ => return bad(),
                }
            }
            _ if arith_p.is_some() => {
                let d = arith_p.unwrap();
                match ops {
                    [St(i), St(0)] => self.text.extend([0xDE, 0xC0 + (if d >= 4 { d ^ 1 } else { d }) * 8 + i]),
                    [] => self.text.extend([0xDE, 0xC1 + (if d >= 4 { d ^ 1 } else { d }) * 8]),
                    _ => return bad(),
                }
            }
            _ => return None,
        }
        Some(Ok(()))
    }

    fn insn(&mut self, mn: &str, ops: &[Op], line: usize) -> Result<(), String> {
        use Op::*;
        if let Some(r) = self.x87(mn, ops, line) {
            return r;
        }
        let bad = || Err(format!("unsupported operands for `{mn}`"));
        let alu = ["add", "or", "adc", "sbb", "and", "sub", "xor", "cmp"].iter().position(|m| *m == mn && !m.is_empty());
        // Operand size prefix handling shared by many forms.
        let pw = |size: u8| -> (Option<u8>, bool) { (if size == 2 { Some(0x66) } else { None }, size == 8) };
        if let Some(code) = alu {
            let code = code as u8;
            match ops {
                [Reg(d), Reg(s)] => {
                    let (p, w) = pw(d.size);
                    let op = code * 8 + if d.size == 1 { 0 } else { 1 };
                    self.modrm(p, w, &[op], s.n, Rm::Reg(*d), 0, line, &[*d, *s]);
                }
                [Reg(d), Mem(m)] => {
                    let (p, w) = pw(d.size);
                    let op = code * 8 + if d.size == 1 { 2 } else { 3 };
                    self.modrm(p, w, &[op], d.n, Rm::Mem(m), 0, line, &[*d]);
                }
                [Mem(m), Reg(s)] => {
                    let (p, w) = pw(s.size);
                    let op = code * 8 + if s.size == 1 { 0 } else { 1 };
                    self.modrm(p, w, &[op], s.n, Rm::Mem(m), 0, line, &[*s]);
                }
                [dst @ (Reg(_) | Mem(_)), Imm(n)] => {
                    let (rm, size, regs) = match dst {
                        Reg(r) => (Rm::Reg(*r), r.size, vec![*r]),
                        Mem(m) => (Rm::Mem(m), m.size.ok_or("memory operand needs a size")?, vec![]),
                        _ => unreachable!(),
                    };
                    let (p, w) = pw(size);
                    if size == 1 {
                        self.modrm(p, w, &[0x80], code, rm, 1, line, &regs);
                        self.imm(*n, 1);
                    } else if fits8(*n) {
                        self.modrm(p, w, &[0x83], code, rm, 1, line, &regs);
                        self.imm(*n, 1);
                    } else if size == 2 && (-0x8000..=0xFFFF).contains(n) {
                        self.modrm(p, w, &[0x81], code, rm, 2, line, &regs);
                        self.imm(*n, 2);
                    } else if fits32(*n) && size != 2 {
                        self.modrm(p, w, &[0x81], code, rm, 4, line, &regs);
                        self.imm(*n, 4);
                    } else {
                        return Err("immediate out of range".into());
                    }
                }
                _ => return bad(),
            }
            return Ok(());
        }
        if let Some(c) = mn.strip_prefix("set").and_then(cc) {
            return match ops {
                [Reg(r)] if r.size == 1 => {
                    self.modrm(None, false, &[0x0F, 0x90 + c], 0, Rm::Reg(*r), 0, line, &[*r]);
                    Ok(())
                }
                _ => bad(),
            };
        }
        if let Some(c) = mn.strip_prefix("cmov").and_then(cc) {
            return match ops {
                [Reg(d), Reg(s)] if d.size >= 2 && s.size == d.size => {
                    let (p, w) = pw(d.size);
                    self.modrm(p, w, &[0x0F, 0x40 + c], d.n, Rm::Reg(*s), 0, line, &[]);
                    Ok(())
                }
                [Reg(d), Mem(m)] if d.size >= 2 => {
                    let (p, w) = pw(d.size);
                    self.modrm(p, w, &[0x0F, 0x40 + c], d.n, Rm::Mem(m), 0, line, &[]);
                    Ok(())
                }
                _ => bad(),
            };
        }
        if let Some(c) = mn.strip_prefix('j').and_then(cc) {
            return match ops {
                [Sym(s)] => {
                    self.jump(0x70 + c, &[0x0F, 0x80 + c], s, line);
                    Ok(())
                }
                _ => bad(),
            };
        }
        match (mn, ops) {
            ("ret", []) => self.text.push(0xC3),
            // `ret n` (TempleOS `RET1 n`): return and pop n bytes of arguments.
            ("ret", [Imm(n)]) if (0..=0xFFFF).contains(n) => {
                self.text.push(0xC2);
                self.text.extend((*n as u16).to_le_bytes());
            }
            ("push", [Mem(m)]) => self.modrm(None, false, &[0xFF], 6, Rm::Mem(m), 0, line, &[]),
            ("pop", [Mem(m)]) => self.modrm(None, false, &[0x8F], 0, Rm::Mem(m), 0, line, &[]),
            ("push", [Imm(n)]) if i8::try_from(*n).is_ok() => self.text.extend([0x6A, *n as u8]),
            ("push", [Imm(n)]) if i32::try_from(*n).is_ok() => {
                self.text.push(0x68);
                self.text.extend((*n as i32).to_le_bytes());
            }
            ("nop", []) => self.text.push(0x90),
            ("cld", []) => self.text.push(0xFC),
            ("std", []) => self.text.push(0xFD),
            ("cli", []) => self.text.push(0xFA),
            ("sti", []) => self.text.push(0xFB),
            ("hlt", []) => self.text.push(0xF4),
            ("xlatb", []) => self.text.push(0xD7),
            ("iretq", []) => self.text.extend([0x48, 0xCF]),
            ("pause", []) => self.text.extend([0xF3, 0x90]),
            ("leave", []) => self.text.push(0xC9),
            ("pushfq", []) => self.text.push(0x9C),
            ("cpuid", []) => self.text.extend([0x0F, 0xA2]),
            ("rdmsr", []) => self.text.extend([0x0F, 0x32]),
            ("wrmsr", []) => self.text.extend([0x0F, 0x30]),
            ("rdtsc", []) => self.text.extend([0x0F, 0x31]),
            ("xchg", [a @ (Reg(_) | Mem(_)), b @ (Reg(_) | Mem(_))]) => {
                // `xchg r/m, reg` (86 for bytes, 87 otherwise); either operand may be the register.
                let (rm, r) = match (a, b) {
                    (_, Reg(r)) => (a, r),
                    (Reg(r), _) => (b, r),
                    _ => return bad(),
                };
                let rm = match rm {
                    Reg(x) => Rm::Reg(*x),
                    Mem(m) => Rm::Mem(m),
                    _ => unreachable!(),
                };
                let (p, w) = pw(r.size);
                self.modrm(p, w, &[if r.size == 1 { 0x86 } else { 0x87 }], r.n, rm, 0, line, &[*r]);
            }
            ("popfq", []) => self.text.push(0x9D),
            ("syscall", []) => self.text.extend([0x0F, 0x05]),
            ("cqo", []) => self.text.extend([0x48, 0x99]),
            ("call", [Sym(s)]) => self.branch(&[0xE8], s, line),
            ("jmp", [Sym(s)]) => self.jump(0xEB, &[0xE9], s, line),
            // Emulate LOOP without changing flags. JRCXZ skips exactly five
            // bytes, so the final JMP must always use the near encoding.
            ("loop", [Sym(s)]) => {
                self.text.extend([0x48, 0x8D, 0x49, 0xFF, 0xE3, 0x05]);
                self.branch(&[0xE9], s, line);
            }
            ("jmp", [Mem(m)]) => self.modrm(None, false, &[0xFF], 4, Rm::Mem(m), 0, line, &[]),
            ("call", [Mem(m)]) => self.modrm(None, false, &[0xFF], 2, Rm::Mem(m), 0, line, &[]),
            ("call", [Reg(r)]) => self.modrm(None, false, &[0xFF], 2, Rm::Reg(*r), 0, line, &[]),
            ("jmp", [Reg(r)]) => self.modrm(None, false, &[0xFF], 4, Rm::Reg(*r), 0, line, &[]),
            ("push" | "pop", [Reg(r)]) if r.size == 8 => {
                if r.n >= 8 {
                    self.text.push(0x41);
                }
                self.text.push(if mn == "push" { 0x50 } else { 0x58 } + (r.n & 7));
            }
            ("neg" | "not" | "mul" | "imul" | "div" | "idiv" | "inc" | "dec", [dst @ (Reg(_) | Mem(_))]) => {
                let (rm, size, regs) = match dst {
                    Reg(r) => (Rm::Reg(*r), r.size, vec![*r]),
                    Mem(m) => (Rm::Mem(m), m.size.ok_or("memory operand needs a size")?, vec![]),
                    _ => unreachable!(),
                };
                let (op, n) = match mn {
                    "not" => (0xF7, 2),
                    "neg" => (0xF7, 3),
                    "mul" => (0xF7, 4),
                    "imul" => (0xF7, 5),
                    "div" => (0xF7, 6),
                    "idiv" => (0xF7, 7),
                    "inc" => (0xFF, 0),
                    _ => (0xFF, 1),
                };
                let (p, w) = pw(size);
                self.modrm(p, w, &[if size == 1 { op - 1 } else { op }], n, rm, 0, line, &regs);
            }
            ("test", [Reg(d), Reg(s)]) => {
                let (p, w) = pw(d.size);
                self.modrm(p, w, &[if d.size == 1 { 0x84 } else { 0x85 }], s.n, Rm::Reg(*d), 0, line, &[*d, *s]);
            }
            ("test", [Mem(m), Reg(s)]) => {
                let (p, w) = pw(s.size);
                self.modrm(p, w, &[if s.size == 1 { 0x84 } else { 0x85 }], s.n, Rm::Mem(m), 0, line, &[*s]);
            }
            ("test", [dst @ (Reg(_) | Mem(_)), Imm(n)]) => {
                let (rm, size, regs) = match dst {
                    Reg(r) => (Rm::Reg(*r), r.size, vec![*r]),
                    Mem(m) => (Rm::Mem(m), m.size.ok_or("memory operand needs a size")?, vec![]),
                    _ => unreachable!(),
                };
                let (p, w) = pw(size);
                if size == 1 {
                    self.modrm(p, w, &[0xF6], 0, rm, 1, line, &regs);
                    self.imm(*n, 1);
                } else if fits32(*n) {
                    let k = if size == 2 { 2 } else { 4 };
                    self.modrm(p, w, &[0xF7], 0, rm, k, line, &regs);
                    self.imm(*n, k);
                } else {
                    return Err("immediate out of range".into());
                }
            }
            ("lea", [Reg(d), Mem(m)]) => {
                let (p, w) = pw(d.size);
                self.modrm(p, w, &[0x8D], d.n, Rm::Mem(m), 0, line, &[]);
            }
            // `mov rax, Sym` (TempleOS `MOV RAX,&Break`): the symbol's address, RIP-relative.
            // `mov ebx, Sym` gives the same value, as the program lies below 4 GB.
            ("mov", [Reg(d), Sym(sym)]) if d.size >= 4 => {
                let m = crate::asm::Mem { base: None, index: None, scale: 0, disp: 0, rip_sym: Some(sym.clone()), size: None, seg: None };
                self.modrm(None, true, &[0x8D], d.n, Rm::Mem(&m), 0, line, &[]);
            }
            ("mov", [Reg(d), Reg(s)]) => {
                let (p, w) = pw(d.size);
                self.modrm(p, w, &[if d.size == 1 { 0x88 } else { 0x89 }], s.n, Rm::Reg(*d), 0, line, &[*d, *s]);
            }
            ("mov", [Reg(d), Mem(m)]) => {
                let (p, w) = pw(d.size);
                self.modrm(p, w, &[if d.size == 1 { 0x8A } else { 0x8B }], d.n, Rm::Mem(m), 0, line, &[*d]);
            }
            ("mov", [Mem(m), Reg(s)]) => {
                let (p, w) = pw(s.size);
                self.modrm(p, w, &[if s.size == 1 { 0x88 } else { 0x89 }], s.n, Rm::Mem(m), 0, line, &[*s]);
            }
            ("mov", [Reg(d), Imm(n)]) => match d.size {
                1 => {
                    if d.n >= 8 {
                        self.text.push(0x41);
                    } else if (4..8).contains(&d.n) {
                        self.text.push(0x40);
                    }
                    self.text.push(0xB0 + (d.n & 7));
                    self.imm(*n, 1);
                }
                8 if !(0..=u32::MAX as i64).contains(n) => {
                    if fits32(*n) {
                        self.modrm(None, true, &[0xC7], 0, Rm::Reg(*d), 4, line, &[]);
                        self.imm(*n, 4);
                    } else {
                        self.text.push(0x48 | (d.n >> 3));
                        self.text.push(0xB8 + (d.n & 7));
                        self.imm(*n, 8);
                    }
                }
                4 | 8 => {
                    // `mov r32, imm32` zero-extends into the full register.
                    if d.n >= 8 {
                        self.text.push(0x41);
                    }
                    self.text.push(0xB8 + (d.n & 7));
                    self.imm(*n, 4);
                }
                _ => return bad(),
            },
            ("mov", [Mem(m), Imm(n)]) => {
                let size = m.size.ok_or("memory operand needs a size")?;
                let (p, w) = pw(size);
                match size {
                    1 => {
                        self.modrm(p, w, &[0xC6], 0, Rm::Mem(m), 1, line, &[]);
                        self.imm(*n, 1);
                    }
                    4 | 8 if fits32(*n) || (size == 4 && (0..=u32::MAX as i64).contains(n)) => {
                        self.modrm(p, w, &[0xC7], 0, Rm::Mem(m), 4, line, &[]);
                        self.imm(*n, 4);
                    }
                    _ => return Err("immediate out of range".into()),
                }
            }
            ("movzx" | "movsx", [Reg(d), src @ (Reg(_) | Mem(_))]) => {
                let (rm, ssize, regs) = match src {
                    Reg(r) => (Rm::Reg(*r), r.size, vec![*r]),
                    Mem(m) => (Rm::Mem(m), m.size.ok_or("memory operand needs a size")?, vec![]),
                    _ => unreachable!(),
                };
                let base = if mn == "movzx" { 0xB6 } else { 0xBE };
                let op = match ssize {
                    1 => base,
                    2 => base + 1,
                    _ => return bad(),
                };
                self.modrm(None, d.size == 8, &[0x0F, op], d.n, rm, 0, line, &regs);
            }
            ("movsxd", [Reg(d), src @ (Reg(_) | Mem(_))]) => {
                let rm = match src {
                    Reg(r) => Rm::Reg(*r),
                    Mem(m) => Rm::Mem(m),
                    _ => unreachable!(),
                };
                self.modrm(None, true, &[0x63], d.n, rm, 0, line, &[]);
            }
            ("imul", [Reg(d), src @ (Reg(_) | Mem(_))]) => {
                let rm = match src {
                    Reg(r) => Rm::Reg(*r),
                    Mem(m) => Rm::Mem(m),
                    _ => unreachable!(),
                };
                self.modrm(None, d.size == 8, &[0x0F, 0xAF], d.n, rm, 0, line, &[]);
            }
            ("imul", [Reg(d), Reg(s), Imm(n)]) => {
                if fits8(*n) {
                    self.modrm(None, d.size == 8, &[0x6B], d.n, Rm::Reg(*s), 1, line, &[]);
                    self.imm(*n, 1);
                } else if fits32(*n) {
                    self.modrm(None, d.size == 8, &[0x69], d.n, Rm::Reg(*s), 4, line, &[]);
                    self.imm(*n, 4);
                } else {
                    return Err("immediate out of range".into());
                }
            }
            ("shl" | "shr" | "sar" | "sal" | "rol" | "ror" | "rcl" | "rcr", [Reg(d), amount]) => {
                let n = match mn {
                    "rol" => 0,
                    "ror" => 1,
                    "rcl" => 2,
                    "rcr" => 3,
                    "shl" | "sal" => 4,
                    "shr" => 5,
                    _ => 7,
                };
                let (p, w) = pw(d.size);
                match amount {
                    Reg(c) if c.n == 1 && c.size == 1 => {
                        self.modrm(p, w, &[if d.size == 1 { 0xD2 } else { 0xD3 }], n, Rm::Reg(*d), 0, line, &[*d])
                    }
                    Imm(k) => {
                        self.modrm(p, w, &[if d.size == 1 { 0xC0 } else { 0xC1 }], n, Rm::Reg(*d), 1, line, &[*d]);
                        self.imm(*k, 1);
                    }
                    _ => return bad(),
                }
            }
            ("bt" | "bts" | "btr" | "btc", [dst @ (Reg(_) | Mem(_)), src @ (Imm(_) | Reg(_))]) => {
                let n = match mn {
                    "bt" => 4,
                    "bts" => 5,
                    "btr" => 6,
                    _ => 7,
                };
                let (rm, size) = match dst {
                    Reg(r) => (Rm::Reg(*r), r.size),
                    Mem(m) => (Rm::Mem(m), m.size.or(if let Reg(r) = src { Some(r.size) } else { None }).ok_or("memory operand needs a size")?),
                    _ => unreachable!(),
                };
                let (p, w) = pw(size);
                match src {
                    Imm(k) => {
                        self.modrm(p, w, &[0x0F, 0xBA], n, rm, 1, line, &[]);
                        self.imm(*k, 1);
                    }
                    Reg(r) => self.modrm(p, w, &[0x0F, 0xA3 + 8 * (n - 4)], r.n, rm, 0, line, &[]),
                    _ => unreachable!(),
                }
            }
            ("bsf" | "bsr", [Reg(d), Reg(s)]) if d.size == s.size && matches!(d.size, 4 | 8) => {
                let op = if mn == "bsf" { 0xBC } else { 0xBD };
                self.modrm(None, d.size == 8, &[0x0F, op], d.n, Rm::Reg(*s), 0, line, &[]);
            }
            ("bswap", [Reg(r)]) if matches!(r.size, 4 | 8) => {
                if r.size == 8 || r.n >= 8 {
                    self.text.push(0x40 | if r.size == 8 { 8 } else { 0 } | (r.n >> 3));
                }
                self.text.extend([0x0F, 0xC8 + (r.n & 7)]);
            }
            ("movdqu", [Reg(d), Mem(m)]) if d.size == 16 => {
                self.modrm(Some(0xF3), false, &[0x0F, 0x6F], d.n, Rm::Mem(m), 0, line, &[]);
            }
            ("movdqu", [Mem(m), Reg(s)]) if s.size == 16 => {
                self.modrm(Some(0xF3), false, &[0x0F, 0x7F], s.n, Rm::Mem(m), 0, line, &[]);
            }
            ("pcmpeqb", [Reg(d), Reg(s)]) if d.size == 16 && s.size == 16 => {
                self.modrm(Some(0x66), false, &[0x0F, 0x74], d.n, Rm::Reg(*s), 0, line, &[]);
            }
            ("pmovmskb", [Reg(d), Reg(s)]) if d.size == 4 && s.size == 16 => {
                self.modrm(Some(0x66), false, &[0x0F, 0xD7], d.n, Rm::Reg(*s), 0, line, &[]);
            }
            ("addsd" | "subsd" | "mulsd" | "divsd" | "sqrtsd", [Reg(d), src @ (Reg(_) | Mem(_))]) if d.size == 16 => {
                let op = match mn {
                    "addsd" => 0x58,
                    "mulsd" => 0x59,
                    "sqrtsd" => 0x51,
                    "subsd" => 0x5C,
                    _ => 0x5E,
                };
                let rm = match src {
                    Reg(r) if r.size == 16 => Rm::Reg(*r),
                    Mem(m) => Rm::Mem(m),
                    _ => return bad(),
                };
                self.modrm(Some(0xF2), false, &[0x0F, op], d.n, rm, 0, line, &[]);
            }
            ("cmpxchg", [Mem(m), Reg(r)]) if r.size == 8 => self.modrm(None, true, &[0x0F, 0xB1], r.n, Rm::Mem(m), 0, line, &[]),
            ("movsd", [Reg(d), Mem(m)]) if d.size == 16 => self.modrm(Some(0xF2), false, &[0x0F, 0x10], d.n, Rm::Mem(m), 0, line, &[]),
            ("movsd", [Mem(m), Reg(s)]) if s.size == 16 => self.modrm(Some(0xF2), false, &[0x0F, 0x11], s.n, Rm::Mem(m), 0, line, &[]),
            ("movaps" | "xorps", [Reg(d), Reg(s)]) if d.size == 16 && s.size == 16 => {
                self.modrm(None, false, &[0x0F, if mn == "movaps" { 0x28 } else { 0x57 }], d.n, Rm::Reg(*s), 0, line, &[]);
            }
            ("ucomisd", [Reg(d), Mem(m)]) if d.size == 16 => self.modrm(Some(0x66), false, &[0x0F, 0x2E], d.n, Rm::Mem(m), 0, line, &[]),
            ("ucomisd", [Reg(d), Reg(s)]) => self.modrm(Some(0x66), false, &[0x0F, 0x2E], d.n, Rm::Reg(*s), 0, line, &[]),
            ("cvtsi2sd", [Reg(d), Reg(s)]) => self.modrm(Some(0xF2), s.size == 8, &[0x0F, 0x2A], d.n, Rm::Reg(*s), 0, line, &[]),
            ("cvttsd2si" | "cvtsd2si", [Reg(d), Reg(s)]) => {
                let op = if mn == "cvttsd2si" { 0x2C } else { 0x2D };
                self.modrm(Some(0xF2), d.size == 8, &[0x0F, op], d.n, Rm::Reg(*s), 0, line, &[]);
            }
            ("movq", [Reg(d), Reg(s)]) if d.size == 16 && s.size == 8 => {
                self.modrm(Some(0x66), true, &[0x0F, 0x6E], d.n, Rm::Reg(*s), 0, line, &[])
            }
            ("movq", [Reg(d), Reg(s)]) if d.size == 8 && s.size == 16 => {
                self.modrm(Some(0x66), true, &[0x0F, 0x7E], s.n, Rm::Reg(*d), 0, line, &[])
            }
            _ => return bad(),
        }
        Ok(())
    }

    /// Resolve every symbol reference and lay the sections out as a static ELF executable:
    /// `.text` (R+X), data (`.data` and `.rodata`, RW) and `.bss` (RW), each in its own page-aligned segment.
    /// Fill in every fix-up for sections loaded at `addr`. Returns `(address, value)` of each
    /// 64-bit field that holds an address, which a shared object has to relocate.
    fn resolve(&mut self, addr: &dyn Fn(Sec, usize) -> u64) -> Result<Vec<(u64, u64)>, String> {
        let mut absolute = Vec::new();
        let fixups = std::mem::take(&mut self.fixups);
        for f in &fixups {
            let &(ts, to) = self.syms.get(&f.sym).ok_or(format!("asm line {}: undefined symbol '{}'", f.line, f.sym))?;
            if f.abs > 0 {
                let field = &mut self.sec_mut(f.sec).expect("fixup section")[f.at..f.end];
                let mut b = [0; 8];
                b[..f.abs].copy_from_slice(field);
                let v = addr(ts, to).wrapping_add_signed(i64::from_le_bytes(b) << (64 - 8 * f.abs) >> (64 - 8 * f.abs));
                if f.abs < 8 && v >> (8 * f.abs) != 0 {
                    return Err(format!("asm line {}: address of '{}' out of range", f.line, f.sym));
                }
                field.copy_from_slice(&v.to_le_bytes()[..f.abs]);
                absolute.push((f.sec, f.at, f.abs, v, f.line));
                continue;
            }
            let addend = i32::from_le_bytes(self.text[f.at..f.at + 4].try_into().unwrap()) as i64;
            let rel = addr(ts, to) as i64 - addr(f.sec, f.end) as i64 + addend;
            let rel = i32::try_from(rel).map_err(|_| format!("asm line {}: displacement out of range", f.line))?;
            self.text[f.at..f.at + 4].copy_from_slice(&rel.to_le_bytes());
        }
        Ok(absolute
            .into_iter()
            .map(|(sec, at, width, v, line)| {
                // Marked unusable for a shared object with address 0.
                let ok = width == 8 && sec == Sec::Rodata;
                (if ok { addr(sec, at) } else { 0 }, if ok { v } else { line as u64 })
            })
            .collect())
    }

    /// Take out the words that hold an `.extern` symbol's address: `(offset in data, symbol)`. The
    /// loader fills them in.
    fn take_externs(&mut self) -> Result<Vec<(usize, String)>, String> {
        let (ours, rest): (Vec<Fixup>, Vec<Fixup>) =
            std::mem::take(&mut self.fixups).into_iter().partition(|f| self.externs.contains(&f.sym) && !self.syms.contains_key(&f.sym));
        self.fixups = rest;
        ours.into_iter()
            .map(|f| match (f.sec, f.abs) {
                (Sec::Rodata, 8) => Ok((f.at, f.sym)),
                _ => Err(format!("asm line {}: '{}' is only usable as a 64-bit word in data", f.line, f.sym)),
            })
            .collect()
    }

    fn link_so(
        mut self,
        exports: &[&str],
        data: &[(String, String, usize)],
        soname: &str,
        imports: Option<&Imports>,
    ) -> Result<Vec<u8>, String> {
        const PAGE: usize = 0x1000;
        const PHNUM: usize = 7;
        // Dynamic string and symbol tables. Symbol 0 is the null symbol.
        let mut dynstr = vec![0u8];
        let mut intern = |s: &str| {
            let at = dynstr.len() as u32;
            dynstr.extend(s.bytes());
            dynstr.push(0);
            at
        };
        let soname_at = intern(soname);
        let all: Vec<&str> = exports.iter().copied().chain(data.iter().map(|d| d.0.as_str())).collect();
        let names: Vec<u32> = all.iter().map(|n| intern(n)).collect();
        let extern_words = self.take_externs()?;
        // Imported symbols follow the exported ones.
        let imp = imports.map(|i| ImportTables::new(i, all.len() + 1, &mut intern));
        // SysV hash table with one bucket per symbol.
        let nsym = all.len() + 1 + imports.map_or(0, |i| i.symbols.len());
        let mut buckets = vec![0u32; nsym];
        let mut chains = vec![0u32; nsym];
        for (i, name) in all.iter().enumerate() {
            let b = sysv_hash(name) as usize % nsym;
            chains[i + 1] = buckets[b];
            buckets[b] = i as u32 + 1;
        }
        let hash: Vec<u8> = [nsym as u32, nsym as u32].iter().chain(&buckets).chain(&chains).flat_map(|w| w.to_le_bytes()).collect();
        // The slot for the thread-local `try` handler head, if the code has one.
        let tls = self.syms.get("hc__tls").copied();
        let nrela = self.fixups.iter().filter(|f| f.abs > 0).count() + tls.is_some() as usize + extern_words.len();

        // Four loads: tables (R), text (RX), data and `.dynamic` (RW), bss (RW).
        let hash_off = 64 + 56 * PHNUM;
        let sym_off = (hash_off + hash.len()).next_multiple_of(8);
        let str_off = sym_off + 24 * nsym;
        let rela_off = (str_off + dynstr.len()).next_multiple_of(8);
        let versym_off = rela_off + 24 * nrela;
        let verneed_off = (versym_off + imp.as_ref().map_or(0, |i| i.versym.len())).next_multiple_of(8);
        let tables_end = imp.as_ref().map_or(versym_off, |i| verneed_off + i.verneed.len());
        let text_off = tables_end.next_multiple_of(PAGE);
        let ro_off = (text_off + self.text.len()).next_multiple_of(PAGE);
        let dyn_off = (ro_off + self.rodata.len()).next_multiple_of(8);
        let dyn_size = 16 * (12 + imp.as_ref().map_or(0, |i| i.dynamic(0, 0).len()));
        let bss_off = (dyn_off + dyn_size).next_multiple_of(PAGE);
        let addr = |sec: Sec, off: usize| -> u64 {
            (match sec {
                Sec::Text => text_off,
                Sec::Rodata => ro_off,
                _ => bss_off,
            } + off) as u64
        };
        let relocs = self.resolve(&addr)?;
        if let Some(&(_, line)) = relocs.iter().find(|r| r.0 == 0) {
            return Err(format!("asm line {line}: a shared library cannot hold this address (only 64-bit words in data)"));
        }
        let text_sym = |name: &str| match self.syms.get(name) {
            Some(&(Sec::Text, o)) => Ok(addr(Sec::Text, o)),
            _ => Err(format!("no label '{name}' in .text")),
        };

        let mut dynsym = vec![0u8; 24];
        for (name, at) in exports.iter().zip(&names) {
            dynsym.extend(at.to_le_bytes());
            dynsym.extend([0x12, 0]); // global function, default visibility
            dynsym.extend(5u16.to_le_bytes()); // section .text
            dynsym.extend(text_sym(name)?.to_le_bytes());
            dynsym.extend(0u64.to_le_bytes());
        }
        // `(name, label, size)` of data objects, in `.data` or `.bss`.
        for ((_, label, size), at) in data.iter().zip(&names[exports.len()..]) {
            let (section, value) = match self.syms.get(label.as_str()) {
                Some(&(Sec::Text, _)) | None => return Err(format!("no data label '{label}'")),
                Some(&(Sec::Rodata, o)) => (6u16, addr(Sec::Rodata, o)),
                Some(&(sec, o)) => (8u16, addr(sec, o)),
            };
            dynsym.extend(at.to_le_bytes());
            dynsym.extend([0x11, 0]); // global object, default visibility
            dynsym.extend(section.to_le_bytes());
            dynsym.extend(value.to_le_bytes());
            dynsym.extend((*size as u64).to_le_bytes());
        }
        let mut rela: Vec<u8> = relocs.iter().flat_map(|&(at, v)| [at, 8 /* R_X86_64_RELATIVE */, v]).flat_map(u64::to_le_bytes).collect();
        if let Some((sec, o)) = tls {
            // R_X86_64_TPOFF64 without a symbol: where this library's TLS block is, from `fs`.
            rela.extend([addr(sec, o), 18, 0].into_iter().flat_map(u64::to_le_bytes));
        }
        if let Some(i) = &imp {
            dynsym.extend(&i.dynsym);
            for (at, symbol) in &extern_words {
                rela.extend(i.reloc(addr(Sec::Rodata, *at), symbol)?);
            }
        }
        let dynamic: Vec<u8> = imp
            .as_ref()
            .map_or(Vec::new(), |i| i.dynamic(versym_off as u64, verneed_off as u64))
            .into_iter()
            .chain([
            (14, soname_at as u64),            // DT_SONAME
            (4, hash_off as u64),              // DT_HASH
            (5, str_off as u64),               // DT_STRTAB
            (6, sym_off as u64),               // DT_SYMTAB
            (10, dynstr.len() as u64),         // DT_STRSZ
            (11, 24),                          // DT_SYMENT
            (7, rela_off as u64),              // DT_RELA
            (8, rela.len() as u64),            // DT_RELASZ
            (9, 24),                           // DT_RELAENT
            (12, text_sym("hc__init")?),       // DT_INIT
            (30, if tls.is_some() { 0x10 } else { 0 }), // DT_FLAGS: DF_STATIC_TLS
            (0, 0),
        ])
        .flat_map(|(t, v): (u64, u64)| [t, v])
        .flat_map(u64::to_le_bytes)
        .collect();
        debug_assert_eq!(dynamic.len(), dyn_size);

        // Section headers, which `ld` needs to link against the library.
        let shstr = b"\0.hash\0.dynsym\0.dynstr\0.rela.dyn\0.text\0.data\0.dynamic\0.bss\0.shstrtab\0";
        let shstr_off = dyn_off + dyn_size;
        let sh_off = (shstr_off + shstr.len()).next_multiple_of(8);
        // (name, type, flags, address, offset, size, link, info, align, entry size)
        let sections: [[u64; 10]; 10] = [
            [0; 10],
            [1, 5, 2, hash_off as u64, hash_off as u64, hash.len() as u64, 2, 0, 8, 4],
            [7, 11, 2, sym_off as u64, sym_off as u64, dynsym.len() as u64, 3, 1, 8, 24],
            [15, 3, 2, str_off as u64, str_off as u64, dynstr.len() as u64, 0, 0, 1, 0],
            [23, 4, 2, rela_off as u64, rela_off as u64, rela.len() as u64, 2, 0, 8, 24],
            [33, 1, 6, text_off as u64, text_off as u64, self.text.len() as u64, 0, 0, 16, 0],
            [39, 1, 3, ro_off as u64, ro_off as u64, self.rodata.len() as u64, 0, 0, 8, 0],
            [45, 6, 3, dyn_off as u64, dyn_off as u64, dyn_size as u64, 3, 0, 8, 16],
            [54, 8, 3, bss_off as u64, shstr_off as u64, self.bss as u64, 0, 0, 8, 0],
            [59, 3, 0, 0, shstr_off as u64, shstr.len() as u64, 0, 0, 1, 0],
        ];

        let mut out = Vec::new();
        out.extend([0x7F, b'E', b'L', b'F', 2, 1, 1, 0]);
        out.extend([0u8; 8]);
        out.extend(3u16.to_le_bytes()); // ET_DYN
        out.extend(62u16.to_le_bytes()); // EM_X86_64
        out.extend(1u32.to_le_bytes());
        out.extend(0u64.to_le_bytes()); // e_entry
        out.extend(64u64.to_le_bytes()); // e_phoff
        out.extend((sh_off as u64).to_le_bytes());
        out.extend(0u32.to_le_bytes());
        for h in [64, 56, PHNUM as u16, 64, sections.len() as u16, sections.len() as u16 - 1] {
            out.extend(h.to_le_bytes());
        }
        let rw_len = dyn_off + dyn_size - ro_off;
        // (type, flags, offset and address, file size, memory size, align)
        let headers: [(u32, u32, usize, usize, usize, usize); PHNUM] = [
            (1, 4, 0, tables_end, tables_end, PAGE),
            (1, 5, text_off, self.text.len(), self.text.len(), PAGE),
            (1, 6, ro_off, rw_len, rw_len, PAGE),
            (1, 6, bss_off, 0, self.bss, PAGE),
            (2, 6, dyn_off, dyn_size, dyn_size, 8), // PT_DYNAMIC
            (0x6474_E551, 6, 0, 0, 0, 16),          // PT_GNU_STACK: not executable
            (if tls.is_some() { 7 } else { 0 }, 4, bss_off, 0, 32, 8), // PT_TLS: 32 zero bytes
        ];
        for (kind, flags, off, filesz, memsz, align) in headers {
            out.extend(kind.to_le_bytes());
            out.extend(flags.to_le_bytes());
            // A load with nothing in the file must not point past its end.
            let file_off = if filesz == 0 { 0 } else { off };
            for v in [file_off, off, off, filesz, memsz, align] {
                out.extend((v as u64).to_le_bytes());
            }
        }
        for (off, bytes) in [
            (hash_off, &hash[..]),
            (sym_off, &dynsym),
            (str_off, &dynstr),
            (rela_off, &rela),
            (versym_off, imp.as_ref().map_or(&[], |i| &i.versym)),
            (if imp.is_some() { verneed_off } else { versym_off }, imp.as_ref().map_or(&[], |i| &i.verneed)),
            (text_off, &self.text),
            (ro_off, &self.rodata),
            (dyn_off, &dynamic),
            (shstr_off, shstr),
        ] {
            out.resize(off, 0);
            out.extend(bytes);
        }
        out.resize(sh_off, 0);
        for s in sections {
            for (i, v) in s.into_iter().enumerate() {
                // name, type, link and info are 32 bits wide.
                let width = if matches!(i, 0 | 1 | 6 | 7) { 4 } else { 8 };
                out.extend(&v.to_le_bytes()[..width]);
            }
        }
        Ok(out)
    }

    /// Like `link`, for a program that uses shared libraries: the dynamic loader maps them and
    /// writes the `.extern` addresses.
    fn link_dynamic(mut self, imports: &Imports) -> Result<Vec<u8>, String> {
        const BASE: usize = 0x40_0000;
        const PAGE: usize = 0x1000;
        const PHNUM: usize = 7;
        let mut dynstr = vec![0u8];
        let mut intern = |s: &str| {
            let at = dynstr.len() as u32;
            dynstr.extend(s.bytes());
            dynstr.push(0);
            at
        };
        let imp = ImportTables::new(imports, 1, &mut intern);
        let externs = self.take_externs()?;
        let nsym = 1 + imports.symbols.len();
        // Nothing is looked up in the program, so its hash table has one, empty bucket.
        let hash: Vec<u8> = [1, nsym as u32].into_iter().chain(vec![0; 1 + nsym]).flat_map(u32::to_le_bytes).collect();
        let interp = format!("{INTERP}\0");

        let interp_off = 64 + 56 * PHNUM;
        let hash_off = (interp_off + interp.len()).next_multiple_of(8);
        let sym_off = (hash_off + hash.len()).next_multiple_of(8);
        let str_off = sym_off + 24 * nsym;
        let versym_off = (str_off + dynstr.len()).next_multiple_of(8);
        let verneed_off = (versym_off + imp.versym.len()).next_multiple_of(8);
        let rela_off = (verneed_off + imp.verneed.len()).next_multiple_of(8);
        let rela_size = 24 * externs.len();
        let text_off = (rela_off + rela_size).next_multiple_of(PAGE);
        let ro_off = (text_off + self.text.len()).next_multiple_of(PAGE);
        let dyn_off = (ro_off + self.rodata.len()).next_multiple_of(8);
        let at = |off: usize| (BASE + off) as u64;
        let dynamic: Vec<u8> = imp
            .dynamic(at(versym_off), at(verneed_off))
            .into_iter()
            .chain([
                (4, at(hash_off)),            // DT_HASH
                (5, at(str_off)),             // DT_STRTAB
                (6, at(sym_off)),             // DT_SYMTAB
                (10, dynstr.len() as u64),    // DT_STRSZ
                (11, 24),                     // DT_SYMENT
                (7, at(rela_off)),            // DT_RELA
                (8, rela_size as u64),        // DT_RELASZ
                (9, 24),                      // DT_RELAENT
                (21, 0),                      // DT_DEBUG, for debuggers
                (0, 0),
            ])
            .flat_map(|(t, v)| [t, v])
            .flat_map(u64::to_le_bytes)
            .collect();
        let bss_off = (dyn_off + dynamic.len()).next_multiple_of(PAGE);
        let addr = |sec: Sec, off: usize| -> u64 {
            at(match sec {
                Sec::Text => text_off,
                Sec::Rodata => ro_off,
                _ => bss_off,
            } + off)
        };
        self.resolve(&addr)?;
        let mut rela = Vec::new();
        for (word, symbol) in &externs {
            rela.extend(imp.reloc(addr(Sec::Rodata, *word), symbol)?);
        }
        let entry = match self.syms.get("_start") {
            Some(&(Sec::Text, o)) => addr(Sec::Text, o),
            _ => return Err("no _start label".into()),
        };
        let mut out = Vec::new();
        out.extend([0x7F, b'E', b'L', b'F', 2, 1, 1, 0]);
        out.extend([0u8; 8]);
        out.extend(2u16.to_le_bytes()); // ET_EXEC
        out.extend(62u16.to_le_bytes()); // EM_X86_64
        out.extend(1u32.to_le_bytes());
        out.extend(entry.to_le_bytes());
        out.extend(64u64.to_le_bytes()); // e_phoff
        out.extend(0u64.to_le_bytes()); // e_shoff
        out.extend(0u32.to_le_bytes());
        for h in [64, 56, PHNUM as u16, 0, 0, 0] {
            out.extend(h.to_le_bytes());
        }
        let rw_len = dyn_off + dynamic.len() - ro_off;
        // (type, flags, offset, file size, memory size, align)
        let headers: [(u32, u32, usize, usize, usize, usize); PHNUM] = [
            (3, 4, interp_off, interp.len(), interp.len(), 1), // PT_INTERP
            (1, 4, 0, rela_off + rela_size, rela_off + rela_size, PAGE),
            (1, 5, text_off, self.text.len(), self.text.len(), PAGE),
            (1, 6, ro_off, rw_len, rw_len, PAGE),
            (1, 6, bss_off, 0, self.bss, PAGE),
            (2, 6, dyn_off, dynamic.len(), dynamic.len(), 8), // PT_DYNAMIC
            (0x6474_E551, 6, 0, 0, 0, 16),                    // PT_GNU_STACK: not executable
        ];
        for (kind, flags, off, filesz, memsz, align) in headers {
            out.extend(kind.to_le_bytes());
            out.extend(flags.to_le_bytes());
            let file_off = if filesz == 0 { 0 } else { off };
            for v in [file_off, BASE + off, BASE + off, filesz, memsz, align] {
                out.extend((v as u64).to_le_bytes());
            }
        }
        let mut dynsym = vec![0u8; 24];
        dynsym.extend(&imp.dynsym);
        for (off, bytes) in [
            (interp_off, interp.as_bytes()),
            (hash_off, &hash),
            (sym_off, &dynsym),
            (str_off, &dynstr),
            (versym_off, &imp.versym),
            (verneed_off, &imp.verneed),
            (rela_off, &rela),
            (text_off, &self.text),
            (ro_off, &self.rodata),
            (dyn_off, &dynamic),
        ] {
            out.resize(off, 0);
            out.extend(bytes);
        }
        Ok(out)
    }

    fn link(mut self) -> Result<Vec<u8>, String> {
        const BASE: u64 = 0x40_0000;
        const PAGE: usize = 0x1000;
        let text_off = PAGE;
        let ro_off = (text_off + self.text.len()).next_multiple_of(PAGE);
        let bss_off = (ro_off + self.rodata.len()).next_multiple_of(PAGE);
        let addr = |sec: Sec, off: usize| -> u64 {
            BASE + match sec {
                Sec::Text => text_off,
                Sec::Rodata => ro_off,
                _ => bss_off,
            } as u64
                + off as u64
        };
        self.resolve(&addr)?;
        let entry = match self.syms.get("_start") {
            Some(&(Sec::Text, o)) => addr(Sec::Text, o),
            _ => return Err("no _start label".into()),
        };
        let mut loads = vec![(text_off, self.text.len(), self.text.len(), 5u32)];
        if !self.rodata.is_empty() {
            loads.push((ro_off, self.rodata.len(), self.rodata.len(), 6));
        }
        if self.bss > 0 {
            loads.push((bss_off, 0, self.bss, 6));
        }
        let mut out = Vec::new();
        out.extend([0x7F, b'E', b'L', b'F', 2, 1, 1, 0]);
        out.extend([0u8; 8]);
        out.extend(2u16.to_le_bytes()); // ET_EXEC
        out.extend(62u16.to_le_bytes()); // EM_X86_64
        out.extend(1u32.to_le_bytes());
        out.extend(entry.to_le_bytes());
        out.extend(64u64.to_le_bytes()); // e_phoff
        out.extend(0u64.to_le_bytes()); // e_shoff
        out.extend(0u32.to_le_bytes());
        out.extend(64u16.to_le_bytes());
        out.extend(56u16.to_le_bytes());
        out.extend((loads.len() as u16).to_le_bytes());
        out.extend([0u8; 6]); // shentsize, shnum, shstrndx
        for &(off, filesz, memsz, flags) in &loads {
            out.extend(1u32.to_le_bytes()); // PT_LOAD
            out.extend(flags.to_le_bytes());
            out.extend((off as u64).to_le_bytes());
            out.extend((BASE + off as u64).to_le_bytes());
            out.extend((BASE + off as u64).to_le_bytes());
            out.extend((filesz as u64).to_le_bytes());
            out.extend((memsz as u64).to_le_bytes());
            out.extend((PAGE as u64).to_le_bytes());
        }
        out.resize(text_off, 0);
        out.extend(&self.text);
        if !self.rodata.is_empty() {
            out.resize(ro_off, 0);
            out.extend(&self.rodata);
        }
        Ok(out)
    }
}

/// Assemble `src` (as produced by `codegen`) into a Linux x86-64 ELF executable.
/// `imports`: where its `.extern` functions are, if it has any.
pub fn assemble_elf(src: &str, imports: Option<&Imports>) -> Result<Vec<u8>, String> {
    let asm = Asm::assemble(src)?;
    match imports {
        Some(i) => asm.link_dynamic(i),
        None => asm.link(),
    }
}

/// The dynamic-linking tables that describe the imported functions.
struct ImportTables {
    /// `DT_NEEDED` entries, as offsets in the string table.
    needed: Vec<u64>,
    /// Symbol table entries, from symbol number `first` on.
    dynsym: Vec<u8>,
    first: usize,
    symbols: Vec<String>,
    /// The version of every symbol, those before `first` included.
    versym: Vec<u8>,
    /// The versions needed of each library, and of how many libraries.
    verneed: Vec<u8>,
    verneed_num: u64,
}

impl ImportTables {
    fn new(imports: &Imports, first: usize, intern: &mut dyn FnMut(&str) -> u32) -> ImportTables {
        let needed: Vec<u32> = imports.needed.iter().map(|n| intern(n)).collect();
        // Version numbers: 0 is the null symbol's, 1 an unversioned symbol's.
        let mut versions: Vec<(usize, &str)> = Vec::new();
        let mut versym: Vec<u16> = vec![1; first];
        versym[0] = 0;
        let mut dynsym = Vec::new();
        for s in &imports.symbols {
            dynsym.extend(intern(&s.symbol).to_le_bytes());
            dynsym.extend([0x12, 0]); // global function, default visibility
            dynsym.extend([0; 18]); // undefined
            versym.push(match &s.version {
                None => 1,
                Some(v) => {
                    let key = (s.lib, v.as_str());
                    let i = versions.iter().position(|k| *k == key).unwrap_or_else(|| {
                        versions.push(key);
                        versions.len() - 1
                    });
                    i as u16 + 2
                }
            });
        }
        let libs: Vec<usize> = (0..needed.len()).filter(|l| versions.iter().any(|v| v.0 == *l)).collect();
        let mut verneed = Vec::new();
        for (k, &lib) in libs.iter().enumerate() {
            let own: Vec<(usize, &str)> = versions.iter().enumerate().filter(|(_, v)| v.0 == lib).map(|(i, v)| (i + 2, v.1)).collect();
            verneed.extend(1u16.to_le_bytes());
            verneed.extend((own.len() as u16).to_le_bytes());
            let next = if k + 1 == libs.len() { 0 } else { 16 + 16 * own.len() as u32 };
            for v in [needed[lib], 16, next] {
                verneed.extend(v.to_le_bytes());
            }
            for (j, (number, name)) in own.iter().enumerate() {
                verneed.extend(sysv_hash(name).to_le_bytes());
                verneed.extend(0u16.to_le_bytes());
                verneed.extend((*number as u16).to_le_bytes());
                verneed.extend(intern(name).to_le_bytes());
                verneed.extend((if j + 1 == own.len() { 0 } else { 16u32 }).to_le_bytes());
            }
        }
        ImportTables {
            needed: needed.into_iter().map(u64::from).collect(),
            dynsym,
            first,
            symbols: imports.symbols.iter().map(|s| s.symbol.clone()).collect(),
            versym: versym.into_iter().flat_map(u16::to_le_bytes).collect(),
            verneed,
            verneed_num: libs.len() as u64,
        }
    }

    /// The `.dynamic` entries, with the version tables at these addresses.
    fn dynamic(&self, versym: u64, verneed: u64) -> Vec<(u64, u64)> {
        let mut out: Vec<(u64, u64)> = self.needed.iter().map(|&n| (1, n)).collect();
        if self.verneed_num > 0 {
            // DT_VERSYM, DT_VERNEED, DT_VERNEEDNUM
            out.extend([(0x6FFF_FFF0, versym), (0x6FFF_FFFE, verneed), (0x6FFF_FFFF, self.verneed_num)]);
        }
        out
    }

    /// The relocation (R_X86_64_64) that puts the address of `symbol` at `at`.
    fn reloc(&self, at: u64, symbol: &str) -> Result<Vec<u8>, String> {
        let i = self.symbols.iter().position(|s| s == symbol).ok_or(format!("undefined symbol '{symbol}'"))?;
        Ok([at, ((self.first + i) as u64) << 32 | 1, 0].into_iter().flat_map(u64::to_le_bytes).collect())
    }
}

fn sysv_hash(name: &str) -> u32 {
    name.bytes().fold(0u32, |h, c| {
        let h = (h << 4).wrapping_add(c as u32);
        (h ^ ((h >> 24) & 0xF0)) & 0x0FFF_FFFF
    })
}

/// Assemble `src` into an x86-64 ELF shared object that exports the `.text` labels `exports`
/// and runs `hc__init` when loaded.
pub fn assemble_so(src: &str, exports: &[&str], data: &[(String, String, usize)], soname: &str, imports: Option<&Imports>) -> Result<Vec<u8>, String> {
    Asm::assemble(src)?.link_so(exports, data, soname, imports)
}

/// `movsb`, `stosq`, `lodsb`, `scasb`, `cmpsw`, ...: their encoding (operand-size prefix and REX.W included).
fn string_op(op: &str) -> Option<Vec<u8>> {
    let (base, len) = match op.get(..4)? {
        "movs" => (0xA4, 4),
        "cmps" => (0xA6, 4),
        "stos" => (0xAA, 4),
        "lods" => (0xAC, 4),
        "scas" => (0xAE, 4),
        "outs" => (0x6E, 4),
        _ if op.starts_with("ins") => (0x6C, 3),
        _ => return None,
    };
    // Port string instructions have no 64-bit form.
    if base < 0xA0 && op.ends_with('q') {
        return None;
    }
    Some(match &op[len..] {
        "b" => vec![base],
        "w" => vec![0x66, base + 1],
        "d" => vec![base + 1],
        "q" => vec![0x48, base + 1],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Assemble a lone `.text` fragment and return its bytes.
    fn enc(line: &str) -> Vec<u8> {
        let a = Asm::assemble(&format!(".text\n_start:\n{line}\n")).unwrap();
        a.text
    }

    #[test]
    fn known_encodings() {
        let cases: &[(&str, &[u8])] = &[
            ("mov rax, rcx", &[0x48, 0x89, 0xC8]),
            ("mov eax, 60", &[0xB8, 60, 0, 0, 0]),
            ("mov rax, -1", &[0x48, 0xC7, 0xC0, 0xFF, 0xFF, 0xFF, 0xFF]),
            ("mov rax, 0x1122334455667788", &[0x48, 0xB8, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11]),
            ("mov rax, [rbp - 8]", &[0x48, 0x8B, 0x45, 0xF8]),
            ("mov [rsp + 8], rbp", &[0x48, 0x89, 0x6C, 0x24, 0x08]),
            ("mov r9d, 5", &[0x41, 0xB9, 5, 0, 0, 0]),
            ("mov [rdi], dl", &[0x88, 0x17]),
            ("mov [rdi], sil", &[0x40, 0x88, 0x37]),
            ("mov byte ptr [rdi], 48", &[0xC6, 0x07, 0x30]),
            ("mov qword ptr [rbp - 72], 0", &[0x48, 0xC7, 0x45, 0xB8, 0, 0, 0, 0]),
            ("mov rax, [r13]", &[0x49, 0x8B, 0x45, 0x00]),
            ("mov rax, [r12]", &[0x49, 0x8B, 0x04, 0x24]),
            ("ret 24", &[0xC2, 0x18, 0x00]),
            ("adc rbx, rax", &[0x48, 0x11, 0xC3]),
            ("sbb ecx, 1", &[0x83, 0xD9, 0x01]),
            ("lea rdx, qword ptr [rdx + rax*8]", &[0x48, 0x8D, 0x14, 0xC2]),
            ("mov rax, [rbx + 4*r9 + 16]", &[0x4A, 0x8B, 0x44, 0x8B, 0x10]),
            ("mov rax, [rcx*8 + 64]", &[0x48, 0x8B, 0x04, 0xCD, 0x40, 0x00, 0x00, 0x00]),
            ("mov eax, dword ptr [4660]", &[0x8B, 0x04, 0x25, 0x34, 0x12, 0x00, 0x00]),
            ("test dword ptr [rax + 16], ebx", &[0x85, 0x58, 0x10]),
            ("test byte ptr [rsi], 1", &[0xF6, 0x06, 0x01]),
            ("test qword ptr [rbp - 8], 256", &[0x48, 0xF7, 0x45, 0xF8, 0x00, 0x01, 0x00, 0x00]),
            ("cmovl rax, rcx", &[0x48, 0x0F, 0x4C, 0xC1]),
            ("cmovnz r8d, dword ptr [rdi + 4]", &[0x44, 0x0F, 0x45, 0x47, 0x04]),
            ("xchg qword ptr [rdx], rax", &[0x48, 0x87, 0x02]),
            ("xchg al, byte ptr [rdi]", &[0x86, 0x07]),
            ("xchg ecx, ebx", &[0x87, 0xD9]),
            ("cpuid", &[0x0F, 0xA2]),
            ("wrmsr", &[0x0F, 0x30]),
            ("jmp rbx", &[0xFF, 0xE3]),
            ("iretq", &[0x48, 0xCF]),
            ("mov rax, _start", &[0x48, 0x8D, 0x05, 0, 0, 0, 0]),
            ("mov ebx, _start", &[0x48, 0x8D, 0x1D, 0, 0, 0, 0]),
            ("jmp r11", &[0x41, 0xFF, 0xE3]),
            ("rep insw", &[0xF3, 0x66, 0x6D]),
            ("rep outsb", &[0xF3, 0x6E]),
            ("insd", &[0x6D]),
            ("mov rdi, qword ptr fs:[rax + 976]", &[0x64, 0x48, 0x8B, 0xB8, 0xD0, 0x03, 0x00, 0x00]),
            ("mov qword ptr gs:[8], rax", &[0x65, 0x48, 0x89, 0x04, 0x25, 0x08, 0x00, 0x00, 0x00]),
            ("lock", &[0xF0]),
            ("cmpxchg qword ptr [rdi], rcx", &[0x48, 0x0F, 0xB1, 0x0F]),
            ("lock bts qword ptr [rdi], 3", &[0xF0, 0x48, 0x0F, 0xBA, 0x2F, 0x03]),
            ("lodsb", &[0xAC]),
            ("xlatb", &[0xD7]),
            ("scasb", &[0xAE]),
            ("movsq", &[0x48, 0xA5]),
            ("rep stosw", &[0xF3, 0x66, 0xAB]),
            ("rep stosd", &[0xF3, 0xAB]),
            ("repe cmpsb", &[0xF3, 0xA6]),
            ("repne scasb", &[0xF2, 0xAE]),
            ("pushfq", &[0x9C]),
            ("popfq", &[0x9D]),
            ("rol rax, 1", &[0x48, 0xC1, 0xC0, 0x01]),
            ("rcl rbx, 1", &[0x48, 0xC1, 0xD3, 0x01]),
            ("ror ecx, cl", &[0xD3, 0xC9]),
            ("push qword ptr [rbp - 24]", &[0xFF, 0x75, 0xE8]),
            ("pop qword ptr [rax]", &[0x8F, 0x00]),
            ("push 5", &[0x6A, 0x05]),
            ("push 1000", &[0x68, 0xE8, 0x03, 0x00, 0x00]),
            ("add rax, rcx", &[0x48, 0x01, 0xC8]),
            ("sub rsp, 96", &[0x48, 0x83, 0xEC, 0x60]),
            ("sub rsp, 256", &[0x48, 0x81, 0xEC, 0x00, 0x01, 0x00, 0x00]),
            ("cmp byte ptr [rsi + rdx], 0", &[0x80, 0x3C, 0x16, 0x00]),
            ("test r9b, 1", &[0x41, 0xF6, 0xC1, 0x01]),
            ("test rax, rax", &[0x48, 0x85, 0xC0]),
            ("lea rdi, [rsp + 80]", &[0x48, 0x8D, 0x7C, 0x24, 0x50]),
            ("movzx eax, al", &[0x0F, 0xB6, 0xC0]),
            ("movsx rax, word ptr [rax]", &[0x48, 0x0F, 0xBF, 0x00]),
            ("movsxd rax, eax", &[0x48, 0x63, 0xC0]),
            ("imul rax, rcx", &[0x48, 0x0F, 0xAF, 0xC1]),
            ("imul rsi, rsi, 10", &[0x48, 0x6B, 0xF6, 0x0A]),
            ("imul rax, rax, 80", &[0x48, 0x6B, 0xC0, 0x50]),
            ("shl rax, cl", &[0x48, 0xD3, 0xE0]),
            ("shr rdx, 63", &[0x48, 0xC1, 0xEA, 0x3F]),
            ("btr rax, 63", &[0x48, 0x0F, 0xBA, 0xF0, 0x3F]),
            ("btr qword ptr [rsi + 136], 0", &[0x48, 0x0F, 0xBA, 0xB6, 0x88, 0x00, 0x00, 0x00, 0x00]),
            ("bt rax, rcx", &[0x48, 0x0F, 0xA3, 0xC8]),
            ("bts dword ptr [rdi], 3", &[0x0F, 0xBA, 0x2F, 0x03]),
            ("btc qword ptr [rdi], rdx", &[0x48, 0x0F, 0xBB, 0x17]),
            ("sete al", &[0x0F, 0x94, 0xC0]),
            ("push rbp", &[0x55]),
            ("pop r12", &[0x41, 0x5C]),
            ("idiv rcx", &[0x48, 0xF7, 0xF9]),
            ("neg rax", &[0x48, 0xF7, 0xD8]),
            ("cqo", &[0x48, 0x99]),
            ("rep stosq", &[0xF3, 0x48, 0xAB]),
            ("bswap r9", &[0x49, 0x0F, 0xC9]),
            ("bswap eax", &[0x0F, 0xC8]),
            ("bsr rax, rcx", &[0x48, 0x0F, 0xBD, 0xC1]),
            ("bsf eax, edx", &[0x0F, 0xBC, 0xC2]),
            ("movdqu [r8], xmm0", &[0xF3, 0x41, 0x0F, 0x7F, 0x00]),
            ("movdqu xmm8, [r9]", &[0xF3, 0x45, 0x0F, 0x6F, 0x01]),
            ("pcmpeqb xmm0, xmm1", &[0x66, 0x0F, 0x74, 0xC1]),
            ("pmovmskb eax, xmm8", &[0x66, 0x41, 0x0F, 0xD7, 0xC0]),
            ("addsd xmm0, xmm1", &[0xF2, 0x0F, 0x58, 0xC1]),
            ("ucomisd xmm1, xmm0", &[0x66, 0x0F, 0x2E, 0xC8]),
            ("addsd xmm9, qword ptr [rbx + r8*8]", &[0xF2, 0x46, 0x0F, 0x58, 0x0C, 0xC3]),
            ("ucomisd xmm9, qword ptr [rbx]", &[0x66, 0x44, 0x0F, 0x2E, 0x0B]),
            ("movsd xmm2, qword ptr [rbp - 8]", &[0xF2, 0x0F, 0x10, 0x55, 0xF8]),
            ("movsd qword ptr [r12 + 8], xmm15", &[0xF2, 0x45, 0x0F, 0x11, 0x7C, 0x24, 0x08]),
            ("movaps xmm2, xmm15", &[0x41, 0x0F, 0x28, 0xD7]),
            ("xorps xmm8, xmm8", &[0x45, 0x0F, 0x57, 0xC0]),
            ("imul rbx", &[0x48, 0xF7, 0xEB]),
            ("mul r9", &[0x49, 0xF7, 0xE1]),
            ("cvtsi2sd xmm0, rax", &[0xF2, 0x48, 0x0F, 0x2A, 0xC0]),
            ("cvttsd2si rax, xmm0", &[0xF2, 0x48, 0x0F, 0x2C, 0xC0]),
            ("movq xmm0, rax", &[0x66, 0x48, 0x0F, 0x6E, 0xC0]),
            ("movq rax, xmm0", &[0x66, 0x48, 0x0F, 0x7E, 0xC0]),
            ("jmp [rsp + 16]", &[0xFF, 0x64, 0x24, 0x10]),
        ];
        for (src, want) in cases {
            assert_eq!(&enc(src), want, "{src}");
        }
    }

    /// x87 forms, with the bytes GNU as produces for them.
    #[test]
    fn x87_encodings() {
        let cases: &[(&str, &[u8])] = &[
            ("fld qword ptr [rdx]", &[0xDD, 0x02]),
            ("fld qword ptr [rbp + 16]", &[0xDD, 0x45, 0x10]),
            ("fld dword ptr [rax]", &[0xD9, 0x00]),
            ("fld st(0)", &[0xD9, 0xC0]),
            ("fstp qword ptr [rbp + 16]", &[0xDD, 0x5D, 0x10]),
            ("fst qword ptr [rbp + 16]", &[0xDD, 0x55, 0x10]),
            ("fstp st(1)", &[0xDD, 0xD9]),
            ("fmul st(0), st(0)", &[0xD8, 0xC8]),
            ("fmul qword ptr [rbx + 16]", &[0xDC, 0x4B, 0x10]),
            ("fsub qword ptr [rbx + 8]", &[0xDC, 0x63, 0x08]),
            ("fsubr qword ptr [rbx]", &[0xDC, 0x2B]),
            ("fdivr qword ptr [rax + 8]", &[0xDC, 0x78, 0x08]),
            ("fadd qword ptr [rax]", &[0xDC, 0x00]),
            ("faddp st(1), st(0)", &[0xDE, 0xC1]),
            ("fsubp st(1), st(0)", &[0xDE, 0xE9]),
            ("fsubrp st(1), st(0)", &[0xDE, 0xE1]),
            ("fmulp st(1), st(0)", &[0xDE, 0xC9]),
            ("fdivp st(2), st(0)", &[0xDE, 0xFA]),
            ("fdivrp st(1), st(0)", &[0xDE, 0xF1]),
            ("fsub st(0), st(3)", &[0xD8, 0xE3]),
            ("fsub st(3), st(0)", &[0xDC, 0xEB]),
            ("fdiv st(2), st(0)", &[0xDC, 0xFA]),
            ("fcomip st(0), st(1)", &[0xDF, 0xF1]),
            ("fucomip st(0), st(2)", &[0xDF, 0xEA]),
            ("fcomi st(0), st(1)", &[0xDB, 0xF1]),
            ("ffree st(0)", &[0xDD, 0xC0]),
            ("fxch st(1)", &[0xD9, 0xC9]),
            ("fstsw ax", &[0x9B, 0xDF, 0xE0]),
            ("fnstsw ax", &[0xDF, 0xE0]),
            ("fstcw word ptr [rbp - 8]", &[0x9B, 0xD9, 0x7D, 0xF8]),
            ("fldcw word ptr [rbp - 8]", &[0xD9, 0x6D, 0xF8]),
            ("fisttp qword ptr [rbp - 16]", &[0xDD, 0x4D, 0xF0]),
            ("fild qword ptr [rbp - 16]", &[0xDF, 0x6D, 0xF0]),
            ("fistp qword ptr [rbp - 16]", &[0xDF, 0x7D, 0xF0]),
            ("fxsave [rax]", &[0x0F, 0xAE, 0x00]),
            ("fxrstor [rax]", &[0x0F, 0xAE, 0x08]),
            ("fld1", &[0xD9, 0xE8]),
            ("fldl2t", &[0xD9, 0xE9]),
            ("fsqrt", &[0xD9, 0xFA]),
            ("fninit", &[0xDB, 0xE3]),
            ("fclex", &[0x9B, 0xDB, 0xE2]),
            // GNU as picks the shorter accumulator form `66 25 iw`; this one is equivalent.
            ("and ax, -3073", &[0x66, 0x81, 0xE0, 0xFF, 0xF3]),
        ];
        for (line, want) in cases {
            assert_eq!(enc(line), *want, "{line}");
        }
    }

    #[test]
    fn register_names_have_the_right_width_and_number() {
        for (names, size) in [(REGS64, 8), (REGS32, 4), (REGS16, 2), (REGS8, 1)] {
            for (n, name) in names.into_iter().enumerate() {
                assert_eq!(parse_reg(name), Some(Reg { n: n as u8, size }));
            }
        }
        assert_eq!(parse_reg("xmm15"), Some(Reg { n: 15, size: 16 }));
        assert_eq!(parse_reg("xmm16"), None);
    }

    #[test]
    fn short_jumps_use_distance_from_instruction_end() {
        let a = Asm::assemble("top: .zero 126\n jne top\n jmp top\n here: jmp here\n call here").unwrap();
        assert_eq!(&a.text[126..], &[0x75, 0x80, 0xE9, 0, 0, 0, 0, 0xEB, 0xFE, 0xE8, 0, 0, 0, 0]);
        assert_eq!(a.fixups.len(), 2);
        let a = Asm::assemble("top: .zero 127\n je top\n loop top").unwrap();
        assert_eq!(&a.text[127..129], &[0x0F, 0x84]);
        assert_eq!(&a.text[137..140], &[0xE3, 5, 0xE9]);
        let a = Asm::assemble(".section .rodata\n msg: .byte 0\n .text\n jmp msg").unwrap();
        assert_eq!(a.text[0], 0xE9);
    }

    #[test]
    fn branches_and_symbols_resolve() {
        let src = ".text\n.globl _start\n_start:\n    jmp .Lx\n    call .Lx\n.Lx:\n    lea rax, [rip + msg]\n    ret\n.section .rodata\nmsg: .ascii \"hi\\n\"\n";
        let a = Asm::assemble(src).unwrap();
        assert_eq!(a.fixups.len(), 3);
        let elf = a.link().unwrap();
        // jmp rel32 skips the 5-byte call; call rel32 is 0.
        assert_eq!(&elf[0x1000..0x100A], &[0xE9, 5, 0, 0, 0, 0xE8, 0, 0, 0, 0]);
        assert_eq!(&elf[..4], b"\x7fELF");
        // .rodata sits one page after .text (which is one page long here).
        let rel = i32::from_le_bytes(elf[0x1000 + 13..0x1000 + 17].try_into().unwrap());
        assert_eq!(rel, 0x2000 - (0x1000 + 17));
        assert_eq!(&elf[0x2000..0x2003], b"hi\n");
    }

    #[test]
    fn data_words_take_symbol_addresses() {
        let src = "_start:\n    ret\nt:\n    .long t\n    .quad t+8,5\n    .long t-1\n";
        let elf = assemble_elf(src, None).unwrap();
        let t = 0x40_1001u64;
        let mut want = (t as u32).to_le_bytes().to_vec();
        want.extend((t + 8).to_le_bytes());
        want.extend(5u64.to_le_bytes());
        want.extend((t as u32 - 1).to_le_bytes());
        assert_eq!(&elf[0x1001..0x1001 + want.len()], want);
        assert!(assemble_elf("_start:\n    .short _start\n", None).unwrap_err().contains("out of range"));
    }

    #[test]
    fn errors_are_reported() {
        assert!(Asm::assemble("_start:\n    frobnicate rax\n").unwrap_err().contains("line 2"));
        assert!(Asm::assemble("_start:\n    jmp nowhere\n").and_then(Asm::link).unwrap_err().contains("undefined symbol"));
        assert!(Asm::assemble("a:\na:\n").unwrap_err().contains("duplicate label"));
    }
}
