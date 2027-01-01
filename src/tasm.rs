//! Translates the text of a TempleOS `asm { }` block into the Intel-syntax text that
//! `asm.rs` assembles.
//!
//! Handled: upper-case mnemonics and registers, `NAME::` (exported) and `NAME:` labels,
//! `@@NN` local labels (scoped to the span between two non-`@@` labels), `disp[reg]` and
//! `U64 disp[reg]` memory operands, `&Func` (the address of a HolyC function), `//` comments
//! and the `DU8`/`DU16`/`DU32`/`DU64` data directives.
//!
//! Not handled yet (reported as errors): macros such as `PUSH_C_REGS`, `ALIGN`, `IMPORT`,
//! `USE64`, `REP` string forms and symbolic constants such as `SF_ARG1`.

const SIZES: [(&str, &str); 8] = [
    ("U8", "byte"),
    ("I8", "byte"),
    ("U16", "word"),
    ("I16", "word"),
    ("U32", "dword"),
    ("I32", "dword"),
    ("U64", "qword"),
    ("I64", "qword"),
];

/// `blk` makes local labels unique across blocks.
pub fn translate(text: &str, blk: usize, resolve: Resolver) -> Result<String, String> {
    translate_lines(text, blk, resolve).map(|(asm, _)| asm)
}

/// Also returns which line of `text` (from 0) each line of the result comes from.
pub fn translate_lines(text: &str, blk: usize, resolve: Resolver) -> Result<(String, Vec<usize>), String> {
    let mut from = Vec::new();
    let text = &strip_block_comments(text);
    let mut out = String::new();
    let mut scope = 0usize;
    // A data statement may continue on the next line after a trailing comma.
    let mut lines: Vec<(usize, String)> = Vec::new();
    let mut open = false;
    for (n, raw) in text.lines().enumerate() {
        let code = raw.split("//").next().unwrap_or("").trim();
        if open {
            let last = lines.last_mut().expect("continuation has a first line");
            last.1.push(' ');
            last.1.push_str(code);
        } else {
            lines.push((n, code.to_string()));
        }
        let joined = lines.last().map_or("", |l| l.1.split("//").next().unwrap_or("").trim_end());
        // An operand list or expression may continue on the next line after `,` or a binary operator.
        open = joined.ends_with([',', '|', '&', '+']);
    }
    // `#if COND` ... `#else` ... `#endif` inside the block (MAllocFree's `#if _CFG_HEAP_DBG`): one
    // entry per open `#if`, true while its lines are kept.
    let mut cond: Vec<bool> = Vec::new();
    let mut before = 0;
    for (n, raw) in lines.iter().map(|(n, r)| (*n, r.as_str())) {
        from.resize(out.matches('\n').count(), before);
        before = n;
        let err = |m: String| format!("asm line {}: {m}", n + 1);
        let mut line = raw.split("//").next().unwrap_or("").trim().trim_end_matches(';').trim_end();
        let outer = cond.iter().all(|&c| c);
        if let Some(e) = line.strip_prefix("#if").filter(|e| e.starts_with(char::is_whitespace)) {
            let v = eval(e.trim(), resolve).map_err(|m| err(format!("bad #if '{}': {m}", e.trim())))?;
            cond.push(v.sym.is_none() && v.add != 0);
            continue;
        }
        if line == "#else" {
            let c = cond.last_mut().ok_or_else(|| err("#else without #if".into()))?;
            *c = !*c;
            continue;
        }
        if line == "#endif" {
            cond.pop().ok_or_else(|| err("#endif without #if".into()))?;
            continue;
        }
        if !outer {
            continue;
        }
        // `#assert` is a compile-time check, not an instruction.
        if line.starts_with("#assert") {
            continue;
        }
        // Leading labels.
        while let Some(end) = line.find(':') {
            let name = &line[..end];
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '@')) {
                break;
            }
            let exported = line[end..].starts_with("::");
            line = line[end + if exported { 2 } else { 1 }..].trim();
            if let Some(num) = name.strip_prefix("@@") {
                out.push_str(&format!(".Lasm{blk}_{scope}_{num}:\n"));
            } else {
                scope += 1;
                if exported {
                    out.push_str(&format!(".globl {name}\n"));
                }
                out.push_str(&format!("{name}:\n"));
            }
        }
        if line.is_empty() {
            continue;
        }
        let (mn, rest) = line.split_once(char::is_whitespace).map_or((line, ""), |(a, b)| (a, b.trim()));
        let up = mn.to_ascii_uppercase();
        // `IMPORT sym;` only declares an external symbol, which the assembler resolves anyway.
        if up == "IMPORT" {
            continue;
        }
        if let Some(bits) = up.strip_prefix("DU").and_then(|b| b.parse::<u32>().ok()).filter(|b| matches!(b, 8 | 16 | 32 | 64)) {
            let bytes = (bits / 8) as usize;
            let dir = match bits {
                16 => ".short",
                32 => ".long",
                _ => ".quad",
            };
            let mut vals: Vec<String> = Vec::new();
            let flush = |vals: &mut Vec<String>, out: &mut String| {
                if !vals.is_empty() {
                    out.push_str(&format!("    .byte {}\n", vals.join(",")));
                    vals.clear();
                }
            };
            for v in split_top(rest) {
                let v = v.trim();
                // `DU8 "text"` / `DU8 'c'` emit the characters (a string has no NUL terminator here).
                if let Some(chars) = literal_bytes(v) {
                    if v.starts_with('\'') && chars.len() != 1 {
                        return Err(err(format!("bad {up} value '{v}'")));
                    }
                    vals.extend(chars.iter().map(|b| b.to_string()));
                    continue;
                }
                if let Some(num) = v.strip_prefix("@@") {
                    flush(&mut vals, &mut out);
                    out.push_str(&format!("    {dir} .Lasm{blk}_{scope}_{num}\n"));
                    continue;
                }
                let val = eval(v, resolve).map_err(|m| err(format!("bad {up} value '{v}': {m}")))?;
                match val.sym {
                    None => vals.extend(val.add.to_le_bytes()[..bytes].iter().map(|b| b.to_string())),
                    Some(sym) => {
                        if bits == 8 {
                            return Err(err(format!("a symbol does not fit DU8: '{v}'")));
                        }
                        flush(&mut vals, &mut out);
                        out.push_str(&format!("    {dir} {sym}{}\n", if val.add == 0 { String::new() } else { format!("{:+}", val.add) }));
                    }
                }
            }
            flush(&mut vals, &mut out);
            continue;
        }
        // Accept explicit branch sizes such as `JMP I32 @@30`. The assembler chooses the encoding.
        let branch = up.starts_with('J') || up == "CALL";
        let ops = split_top(rest)
            .iter()
            .map(|o| {
                let o = o.trim();
                let o = match o.split_once(char::is_whitespace) {
                    Some((k, label)) if branch && SIZES.iter().any(|(s, _)| *s == k) && !label.contains('[') => label.trim(),
                    _ => o,
                };
                operand(o, blk, scope, resolve)
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        // `CLI`/`STI` guard against interrupts in the kernel; a Linux process may not execute them
        // (it would fault) and has nothing to guard against, so they are dropped.
        if up == "CLI" || up == "STI" {
            continue;
        }
        // A bare symbol is an address in TempleOS MOV, but a memory operand
        // in GNU Intel syntax. Spell out the address for both assemblers.
        if up == "MOV"
            && let [dst, src] = ops.as_slice()
            && let Some(reg) = crate::asm::address_register(dst)
            && (is_ident(src) || src.starts_with(".Lasm"))
            && !is_reg(src)
        {
            out.push_str(&format!("    lea {reg}, [rip + {src}]\n"));
            continue;
        }
        // TempleOS spellings: `RET1 n` returns and pops n bytes of arguments, `SHL1 RBX` shifts by
        // one, `PUSHFD`/`POPFD` push and pop the 64-bit flags.
        let (mn, ops) = match up.as_str() {
            "RET1" => ("ret".to_string(), ops),
            // `IMUL2` is the two-operand multiply; with a constant it is `imul r,r,imm`.
            "IMUL2" if ops.len() == 2 => {
                let mut ops = ops;
                if ops[1].parse::<i64>().is_ok() {
                    ops.insert(1, ops[0].clone());
                }
                ("imul".to_string(), ops)
            }
            // `REP_STOSB`, `REPE_CMPSB`, `REPNE_SCASB`: a prefixed string instruction.
            _ if up.starts_with("REP") && up.contains('_') && ops.is_empty() => (up.to_ascii_lowercase().replacen('_', " ", 1), ops),
            "PUSHFD" => ("pushfq".to_string(), ops),
            // TempleOS's `IRET` has REX.W in 64-bit code (OpCodes.DD: `IRET 0xCF, 32=`).
            "IRET" => ("iretq".to_string(), ops),
            // x87: `FSTSW` stores the status word in AX; `FMUL ST0,U64 [m]` is `fmul qword ptr [m]`.
            "FSTSW" if ops.is_empty() => ("fstsw".to_string(), vec!["ax".to_string()]),
            "FADD" | "FSUB" | "FSUBR" | "FMUL" | "FDIV" | "FDIVR" | "FCOM" | "FCOMP" if ops.len() == 2 && ops[0] == "st(0)" && ops[1].contains('[') => {
                (up.to_ascii_lowercase(), vec![ops[1].clone()])
            }
            "POPFD" => ("popfq".to_string(), ops),
            "SHL1" | "SHR1" | "SAR1" | "SAL1" | "ROL1" | "ROR1" | "RCL1" | "RCR1" if ops.len() == 1 => {
                (up[..3].to_ascii_lowercase(), vec![ops[0].clone(), "1".to_string()])
            }
            _ => (up.to_ascii_lowercase(), ops),
        };
        if ops.is_empty() {
            out.push_str(&format!("    {mn}\n"));
        } else {
            out.push_str(&format!("    {mn} {}\n", ops.join(", ")));
        }
    }
    if !cond.is_empty() {
        return Err("#if without #endif".into());
    }
    from.resize(out.matches('\n').count(), before);
    Ok((out, from))
}

/// Resolves compile-time names the assembler cannot know: `sizeof X` and `Class.member` offsets.
pub type Resolver<'a> = &'a dyn Fn(&str) -> Option<i64>;

/// A constant plus an optional symbol: `sym + add`.
struct Val {
    sym: Option<String>,
    add: i64,
}

/// Evaluates `1048576+CSysFixedArea.init_fpu_mmx`, `sizeof(CGDT)-1`, `&Func`, `LABEL+8`, ...
fn eval(e: &str, resolve: Resolver) -> Result<Val, String> {
    let e = e.trim();
    // `1.0`, `-1.0`: an F64 constant, as its bits.
    if e.contains('.') && e.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')) && let Ok(f) = e.parse::<f64>() {
        return Ok(Val { sym: None, add: f.to_bits() as i64 });
    }
    // `'OutMem'`: up to eight characters, the first in the lowest byte.
    if e.starts_with('\'') && let Some(b) = literal_bytes(e).filter(|b| !b.is_empty() && b.len() <= 8) {
        let mut v = [0u8; 8];
        v[..b.len()].copy_from_slice(&b);
        return Ok(Val { sym: None, add: i64::from_le_bytes(v) });
    }
    if let Some(inner) = e.strip_prefix('(').and_then(|r| r.strip_suffix(')'))
        && inner.chars().try_fold(0i32, |d, c| match c {
            '(' => Some(d + 1),
            ')' => (d > 0).then_some(d - 1),
            _ => Some(d),
        }) == Some(0)
    {
        return eval(inner, resolve);
    }
    // `|`, `^` and `&` bind loosest (in that order, as in C): split at the last top-level one.
    for op in [b'|', b'^', b'&'] {
        let (mut d, mut at) = (0i32, None);
        let b = e.as_bytes();
        for (i, &c) in b.iter().enumerate() {
            match c {
                b'(' | b'[' => d += 1,
                b')' | b']' => d -= 1,
                _ if c == op && d == 0 && i > 0 && b.get(i + 1) != Some(&op) && b[i - 1] != op => at = Some(i),
                _ => {}
            }
        }
        if let Some(i) = at {
            let (l, r) = (eval(&e[..i], resolve)?, eval(&e[i + 1..], resolve)?);
            if l.sym.is_some() || r.sym.is_some() {
                return Err("a symbol cannot be combined bitwise".into());
            }
            let add = match op {
                b'|' => l.add | r.add,
                b'^' => l.add ^ r.add,
                _ => l.add & r.add,
            };
            return Ok(Val { sym: None, add });
        }
    }
    // Then shifts: split at the last top-level `<<` / `>>`.
    {
        let (mut d, mut at) = (0i32, None);
        let b = e.as_bytes();
        for i in 0..b.len().saturating_sub(1) {
            match b[i] {
                b'(' => d += 1,
                b')' => d -= 1,
                b'<' | b'>' if d == 0 && b[i + 1] == b[i] => at = Some(i),
                _ => {}
            }
        }
        if let Some(i) = at {
            let (l, r) = (eval(&e[..i], resolve)?, eval(&e[i + 2..], resolve)?);
            if r.sym.is_some() || (l.sym.is_some() && l.add != 0) {
                return Err("a symbol cannot be shifted".into());
            }
            let sh = r.add as u32;
            return Ok(Val { sym: None, add: if b[i] == b'<' { l.add.wrapping_shl(sh) } else { l.add.wrapping_shr(sh) } });
        }
    }
    let mut total = Val { sym: None, add: 0 };
    let (mut depth, mut start, mut sign) = (0i32, 0usize, 1i64);
    let e = e.trim();
    let mut terms: Vec<(i64, &str)> = Vec::new();
    let mut quote = false;
    for (i, c) in e.char_indices() {
        match c {
            // Inside a character literal (`'-'`) nothing splits.
            '\'' => quote = !quote,
            _ if quote => {}
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            '+' | '-' if depth == 0 && i > start => {
                terms.push((sign, e[start..i].trim()));
                sign = if c == '-' { -1 } else { 1 };
                start = i + 1;
            }
            '-' if depth == 0 && e[start..i].trim().is_empty() => sign = -sign,
            _ => {}
        }
    }
    terms.push((sign, e[start..].trim().trim_start_matches('-').trim()));
    if e.is_empty() {
        return Err("empty expression".into());
    }
    // `(1)(2)` is a term that is the whole expression: evaluating it again would never end.
    let part = |t: &str| if t == e { Err(format!("cannot evaluate '{t}'")) } else { eval(t, resolve) };
    for (sg, t) in terms {
        if t.is_empty() {
            return Err("empty term".into());
        }
        if t.contains(['*', '/']) && !(t.starts_with('(') && t.ends_with(')') && part(t).is_ok()) {
            // Products and quotients of constants (`MP_VECT_ADDR/16`), left to right.
            let mut acc: Option<i64> = None;
            let mut op = '*';
            let mut cur = String::new();
            let mut pd = 0i32;
            for c in t.chars().chain(std::iter::once('*')) {
                match c {
                    '(' => pd += 1,
                    ')' => pd -= 1,
                    _ => {}
                }
                if matches!(c, '*' | '/') && pd == 0 {
                    if cur.trim() == t {
                        return Err(format!("cannot evaluate '{t}'"));
                    }
                    let v = eval(&cur, resolve)?;
                    if v.sym.is_some() {
                        return Err("a symbol cannot be multiplied or divided".into());
                    }
                    acc = Some(match (acc, op) {
                        (None, _) => v.add,
                        (Some(a), '*') => a.wrapping_mul(v.add),
                        (Some(_), _) if v.add == 0 => return Err("division by zero".into()),
                        (Some(a), _) => a.wrapping_div(v.add),
                    });
                    op = c;
                    cur.clear();
                } else {
                    cur.push(c);
                }
            }
            total.add = total.add.wrapping_add(sg.wrapping_mul(acc.unwrap_or(0)));
        } else if let Some(n) = parse_int(t) {
            total.add = total.add.wrapping_add(sg.wrapping_mul(n));
        } else if t.starts_with('\'') && let Some(b) = literal_bytes(t).filter(|b| !b.is_empty() && b.len() <= 8) {
            let mut v = [0u8; 8];
            v[..b.len()].copy_from_slice(&b);
            total.add += sg * i64::from_le_bytes(v);
        } else if t.starts_with('(') && t.ends_with(')') && let Ok(v) = part(t) {
            // A parenthesised sub-expression: `(MEM_DFT_STK)+CTaskStk.stk_base`.
            if let Some(sym) = v.sym {
                if total.sym.is_some() || sg < 0 {
                    return Err("only one positive symbol is supported".into());
                }
                total.sym = Some(sym);
            }
            total.add = total.add.wrapping_add(sg.wrapping_mul(v.add));
        } else if let Some(inner) = t.strip_prefix('~') {
            let v = eval(inner, resolve)?;
            if v.sym.is_some() {
                return Err("a symbol cannot be complemented".into());
            }
            total.add += sg * !v.add;
        } else if let Some(inner) = t.strip_prefix("sizeof(").and_then(|r| r.strip_suffix(')')) {
            total.add += sg * resolve(&format!("sizeof {}", inner.trim())).ok_or_else(|| format!("unknown sizeof({inner})"))?;
        } else if let Some(path) = t.strip_prefix('&').filter(|n| n.contains('.') && n.split('.').all(is_ident)) {
            // `&cnts.jiffies`: the address of a member of a HolyC global.
            if total.sym.is_some() || sg < 0 {
                return Err("only one positive symbol is supported".into());
            }
            let off = resolve(&format!("&{path}")).ok_or_else(|| format!("unknown global member '{path}'"))?;
            total.sym = Some(format!("hc_{}", path.split('.').next().unwrap_or_default()));
            total.add += off;
        } else if let Some(name) = t.strip_prefix('&').filter(|n| is_ident(n)) {
            if total.sym.is_some() || sg < 0 {
                return Err("only one positive symbol is supported".into());
            }
            total.sym = Some(fn_sym(name));
        } else if is_ident(t) {
            if total.sym.is_some() || sg < 0 {
                return Err("only one positive symbol is supported".into());
            }
            total.sym = Some(t.to_string());
        } else if t.contains('.') && t.split('.').all(is_ident) {
            total.add += sg * resolve(t).ok_or_else(|| format!("unknown member '{t}'"))?;
        } else {
            return Err(format!("cannot evaluate '{t}'"));
        }
    }
    Ok(total)
}

/// Blanks out `/* ... */` comments (Compress.HC keeps a HolyC copy of a routine in one), keeping
/// their newlines so line numbers stay right. Quoted text is left alone.
fn strip_block_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut it = text.chars().peekable();
    let mut quote: Option<char> = None;
    while let Some(c) = it.next() {
        match quote {
            Some(q) => {
                out.push(c);
                if c == '\\' {
                    out.extend(it.next());
                } else if c == q || c == '\n' {
                    quote = None;
                }
            }
            None if c == '/' && it.peek() == Some(&'/') => {
                // A line comment (a `/*` inside it starts nothing): copy it up to the newline.
                out.push(c);
                while let Some(&n) = it.peek().filter(|&&n| n != '\n') {
                    out.push(n);
                    it.next();
                }
            }
            None if c == '/' && it.peek() == Some(&'*') => {
                it.next();
                let mut prev = ' ';
                for n in it.by_ref() {
                    if n == '\n' {
                        out.push('\n');
                    }
                    if prev == '*' && n == '/' {
                        break;
                    }
                    prev = n;
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                }
                out.push(c);
            }
        }
    }
    out
}

/// The symbol of HolyC function `name`. The kernel's `throw()` is compiled as `_throw_fn`, since
/// `throw` is the built-in statement (see the parser).
fn fn_sym(name: &str) -> String {
    format!("hcf_{}", if name == "throw" { "_throw_fn" } else { name })
}

fn is_ident(s: &str) -> bool {
    !s.is_empty() && !s.starts_with(|c: char| c.is_ascii_digit()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The bytes of a `"string"` or `'c'` literal, with HolyC escapes (`$$` is a single `$`).
fn literal_bytes(v: &str) -> Option<Vec<u8>> {
    let q = v.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let inner = v.strip_prefix(q)?.strip_suffix(q)?;
    let mut out = Vec::new();
    let mut it = inner.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\\' => out.push(match it.next()? {
                'n' => b'\n',
                't' => b'\t',
                'r' => b'\r',
                '0' => 0,
                o => o as u8,
            }),
            '$' if it.peek() == Some(&'$') => {
                it.next();
                out.push(b'$');
            }
            // An unescaped quote ends the literal early: `'A'-'a'` is an expression, not one literal.
            c if c == q => return None,
            c => out.push(c as u8),
        }
    }
    Some(out)
}

fn parse_int(s: &str) -> Option<i64> {
    let (neg, s) = s.strip_prefix('-').map_or((false, s), |r| (true, r));
    let n = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => i64::from_str_radix(h, 16).ok()?,
        None => s.parse::<i64>().ok()?,
    };
    Some(if neg { -n } else { n })
}

fn split_top(s: &str) -> Vec<&str> {
    if s.is_empty() {
        return Vec::new();
    }
    let (mut depth, mut start, mut out, mut quoted) = (0, 0, Vec::new(), false);
    let mut chars = s.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            // `"a\"b"`: an escaped quote does not end the string.
            '\\' if quoted => {
                chars.next();
            }
            '"' => quoted = !quoted,
            '[' if !quoted => depth += 1,
            ']' if !quoted => depth -= 1,
            ',' if depth == 0 && !quoted => {
                out.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(s[start..].trim());
    out
}

fn is_reg(s: &str) -> bool {
    const R: [&str; 16] = ["RAX", "RCX", "RDX", "RBX", "RSP", "RBP", "RSI", "RDI", "R8", "R9", "R10", "R11", "R12", "R13", "R14", "R15"];
    let u = s.to_ascii_uppercase();
    R.contains(&u.as_str())
        || (u.starts_with('E') && R.contains(&format!("R{}", &u[1..]).as_str()))
        || matches!(u.as_str(), "AX" | "CX" | "DX" | "BX" | "SI" | "DI" | "AL" | "CL" | "DL" | "BL" | "SIL" | "DIL")
        || (u.starts_with('R') && (u.ends_with('D') || u.ends_with('W') || u.ends_with('B')) && u[1..u.len() - 1].parse::<u8>().is_ok())
}

fn operand(o: &str, blk: usize, scope: usize, resolve: Resolver) -> Result<String, String> {
    let o = o.trim();
    // `FS:U8 CTask.x[RAX]`: a segment override before the size keyword.
    let (seg0, o) = match o.split_once(':') {
        Some((s, r)) if matches!(s.to_ascii_uppercase().as_str(), "FS" | "GS") => (format!("{}:", s.to_ascii_lowercase()), r.trim()),
        _ => (String::new(), o),
    };
    // Optional size keyword before a memory operand.
    let (size, body) = SIZES
        .iter()
        .find_map(|(t, p)| o.strip_prefix(t).filter(|r| r.starts_with(char::is_whitespace)).map(|r| (Some(*p), r.trim())))
        .unwrap_or((None, o));
    if let Some(open) = body.find('[').filter(|_| body.ends_with(']')) {
        let (disp, inner) = (body[..open].trim(), &body[open + 1..body.len() - 1]);
        // `GS:CCPU.addr[RAX]`: a segment override before the displacement.
        let (seg, disp) = match disp.split_once(':') {
            Some((s, d)) if matches!(s.to_ascii_uppercase().as_str(), "FS" | "GS") => (format!("{}:", s.to_ascii_lowercase()), d.trim()),
            _ => (seg0, disp),
        };
        // `U64 [COUNTER+8]`: no register, so an absolute address; a label becomes RIP-relative.
        let has_reg = inner.split(['+', '-', '*']).any(|p| is_reg(p.trim()));
        // `[@@10]`: the address of a local label.
        if let Some(num) = inner.trim().strip_prefix("@@").filter(|n| n.chars().all(|c| c.is_ascii_digit())) {
            let mem = format!("[rip + .Lasm{blk}_{scope}_{num}]");
            return Ok(size.map_or(mem.clone(), |p| format!("{p} ptr {mem}")));
        }
        if !has_reg && disp.is_empty() && seg.is_empty() {
            let v = eval(inner, resolve)?;
            let mem = match v.sym {
                None => format!("[{}]", v.add),
                Some(sym) => format!("[rip + {sym}{}]", if v.add == 0 { String::new() } else { format!(" {} {}", if v.add < 0 { '-' } else { '+' }, v.add.abs()) }),
            };
            return Ok(size.map_or(mem.clone(), |p| format!("{p} ptr {mem}")));
        }
        let inner = inner.split('+').map(|p| p.trim()).map(|p| if is_reg(p) || p.split_once('*').is_some_and(|(a, b)| is_reg(a.trim()) || is_reg(b.trim())) { p.to_ascii_lowercase() } else { p.to_string() }).collect::<Vec<_>>().join(" + ");
        let mem = match disp {
            "" => format!("{seg}[{inner}]"),
            d => match eval(d, resolve) {
                Ok(Val { sym: None, add: n }) => format!("{seg}[{inner} {} {}]", if n < 0 { '-' } else { '+' }, n.abs()),
                _ => return Err(format!("symbolic displacement '{d}' is not supported")),
            },
        };
        return Ok(size.map_or(mem.clone(), |p| format!("{p} ptr {mem}")));
    }
    if size.is_some() {
        // `MOV EBX,U32 _RET`, `PUSH U32 CGDT.ds`: a size keyword before a value without brackets
        // gives the immediate's size; the value is a number or a label's address.
        return match eval(body, resolve) {
            Ok(Val { sym: None, add }) => Ok(add.to_string()),
            Ok(Val { sym: Some(sym), add: 0 }) => Ok(sym),
            Ok(_) => Err(format!("label plus offset as an immediate in '{o}'")),
            Err(_) => Err(format!("size keyword without memory operand in '{o}'")),
        };
    }
    if is_reg(body) {
        return Ok(body.to_ascii_lowercase());
    }
    // `ST0`..`ST7`: x87 stack registers.
    if let Some(i) = body.to_ascii_uppercase().strip_prefix("ST").and_then(|n| n.parse::<u8>().ok()).filter(|i| *i < 8) {
        return Ok(format!("st({i})"));
    }
    if let Some(n) = parse_int(body) {
        return Ok(n.to_string());
    }
    if let Some(name) = body.strip_prefix('&') {
        return Ok(fn_sym(name));
    }
    if let Some(num) = body.strip_prefix("@@") {
        return Ok(format!(".Lasm{blk}_{scope}_{num}"));
    }
    if body.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !body.is_empty() {
        // A label defined in the same block (jump / call target).
        return Ok(body.to_string());
    }
    if let Ok(v) = eval(body, resolve) {
        return Ok(match v.sym {
            None => v.add.to_string(),
            Some(sym) if v.add == 0 => sym,
            Some(sym) => format!("{sym}{:+}", v.add),
        });
    }
    Err(format!("cannot translate operand '{o}'"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_immediates_are_unambiguous_in_gnu_syntax() {
        let asm = translate("MOV RAX,&Five\nMOV EBX,U32 _RET\nMOV R8,RAX\nMOV RCX,[DATA]\n", 0, &|_| None).unwrap();
        assert_eq!(asm, "    lea rax, [rip + hcf_Five]\n    lea rbx, [rip + _RET]\n    mov r8, rax\n    mov rcx, [rip + DATA]\n");
    }

    #[test]
    fn if_else_endif() {
        let t = translate("#if 0\n\tNOP\n#if 1\n\tHLT\n#endif\n#else\n\tRET\n#endif\n#if 2-1\n\tLEAVE\n#endif\n", 0, &|_| None).unwrap();
        assert_eq!(t, "    ret\n    leave\n");
        assert!(translate("#if 1\n\tRET\n", 0, &|_| None).is_err());
        assert!(translate("#endif\n", 0, &|_| None).is_err());
    }

    #[test]
    fn bitwise_constants_ret1_and_block_comments() {
        let t = translate("/* U0 F()\n{ x=a*b; } */\nG::\n\tAND EBX,~0xFF000000&0xFFFFFFFF\n\tOR EAX,1|6^2\n\tRET1 8 // done\n", 0, &|_| None).unwrap();
        assert_eq!(t, ".globl G\nG:\n    and ebx, 16777215\n    or eax, 5\n    ret 8\n");
        assert!(translate("\tMOV RAX,F(C *c)\n", 0, &|_| None).is_err());
        let t = translate("\tMOV RAX,1.0\n\tMOV RAX,-1.0\n\tMOV RAX,'OutMem'\n\tLEA RAX,[@@10]\n@@10:\tRET\n", 2, &|_| None).unwrap();
        assert_eq!(
            t,
            "    mov rax, 4607182418800017408\n    mov rax, -4616189618054758400\n    mov rax, 120281858602319\n    lea rax, [rip + .Lasm2_0_10]\n.Lasm2_0_10:\n    ret\n"
        );
        let t = translate("#assert 1==1\n\tADD RSP,((((1<<9))*512))+8\n\tTEST RAX,1<<1|\n1<<2\n", 0, &|_| None).unwrap();
        assert_eq!(t, "    add rsp, 262152\n    test rax, 6\n");
    }

    #[test]
    fn imul2() {
        let t = translate("\tIMUL2\tRAX,80\n\tIMUL2\tRAX,RCX\n", 0, &|_| None).unwrap();
        assert_eq!(t, "    imul rax, rax, 80\n    imul rax, rcx\n");
    }

    #[test]
    fn translates_labels_and_operands() {
        let t = translate("F::\n\tPUSH RBP\n\tMOV RAX,U64 8[RBP]\n@@05:\tJNZ @@05\n\tCALL &Foo\n\tRET\n", 3, &|_| None).unwrap();
        assert_eq!(
            t,
            ".globl F\nF:\n    push rbp\n    mov rax, qword ptr [rbp + 8]\n.Lasm3_1_05:\n    jnz .Lasm3_1_05\n    call hcf_Foo\n    ret\n"
        );
    }

    #[test]
    fn rejects_unknown_forms() {
        assert!(translate("MOV RAX,U64 SF_ARG1[RBP]\n", 0, &|_| None).is_err());
    }

    #[test]
    fn data_directives() {
        assert_eq!(translate("DU16 1,0x102\n", 0, &|_| None).unwrap(), "    .byte 1,0,2,1\n");
    }

    #[test]
    fn data_string_with_escaped_quote() {
        assert_eq!(split_top(r#""DFGHJKL:\"~",0,"|ZXCV""#), vec![r#""DFGHJKL:\"~""#, "0", r#""|ZXCV""#]);
    }

    #[test]
    fn char_literal_arithmetic() {
        let none: Resolver = &|_| None;
        assert_eq!(eval("'A'-'a'", none).unwrap().add, -32);
        assert_eq!(eval("'a'", none).unwrap().add, 97);
        assert_eq!(eval("'-'", none).unwrap().add, 45);
    }

    #[test]
    fn unbalanced_expressions_end_in_an_error() {
        for e in ["(1)(2)", "(1*2)(3)", ") 0x10", "(", "1)+(2", "((1)"] {
            assert!(eval(e, &|_| None).is_err(), "{e}");
        }
    }

    #[test]
    fn evaluates_constants_symbols_and_offsets() {
        let r = |n: &str| match n {
            "sizeof CGDT" => Some(16),
            "CCPU.addr" => Some(24),
            _ => None,
        };
        // A symbol in DU data becomes a relocation; constants stay bytes.
        assert_eq!(translate("DU32 &Foo\n", 0, &r).unwrap(), "    .long hcf_Foo\n");
        assert_eq!(translate("DU16 sizeof(CGDT)-1\n", 0, &r).unwrap(), "    .byte 15,0\n");
        assert_eq!(translate("DU8 1,\"ab\",'\\n'\n", 0, &r).unwrap(), "    .byte 1,97,98,10\n");
        // A data statement continues after a trailing comma.
        assert_eq!(translate("DU8 1,\n 2\n", 0, &r).unwrap(), "    .byte 1,2\n");
        // Constant arithmetic in operands, segment overrides and absolute memory.
        assert_eq!(translate("MOV RAX,(2+3)*4/2\n", 0, &r).unwrap(), "    mov rax, 10\n");
        assert_eq!(translate("MOV RAX,1<<4\n", 0, &r).unwrap(), "    mov rax, 16\n");
        assert_eq!(translate("MOV RDI,U64 GS:CCPU.addr[RAX]\n", 0, &r).unwrap(), "    mov rdi, qword ptr gs:[rax + 24]\n");
        // A size keyword before a bare value is the immediate's size (KStart64.HC: `MOV EDI,U32 SYS_FIXED_AREA+...`).
        assert_eq!(translate("MOV EAX,U32 4096\n", 0, &r).unwrap(), "    mov eax, 4096\n");
        assert!(translate("DU8 &Foo\n", 0, &r).is_err());
    }
}
