use crate::ast::BinOp;
use crate::error::{Error, SourceMap};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tok {
    Str(Vec<u8>),
    /// Raw text of an `asm { ... }` block (without the braces).
    Asm(String),
    Ident(String),
    /// `extern "C"`, or `extern "C" "symbol"` for a C function known here by another name.
    CImport(Option<String>),
    Int(i64),
    /// A floating-point literal, as the bits of an `f64`.
    Float(u64),
    Semi,
    Comma,
    Assign,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    LParen,
    RParen,
    LBrace,
    RBrace,
    EqEq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    AndAnd,
    OrOr,
    Bang,
    /// `~`
    Tilde,
    Amp,
    Colon,
    /// `...`, as in `case 1...5:`.
    Ellipsis,
    /// `` ` ``, the integer power operator.
    Backtick,
    /// `.` and `->`: class member access.
    Dot,
    Arrow,
    /// `+=`, `<<=` and friends.
    AssignOp(BinOp),
    PlusPlus,
    MinusMinus,
    Pipe,
    Caret,
    CaretCaret,
    Shl,
    Shr,
    LBracket,
    RBracket,
    /// `#`, only used while preprocessing.
    Hash,
    /// `reg R13` before a local's name (`I64 reg R13 c`): the register the local lives in, which
    /// matters to asm code that names it. Moved after any `*`s, right before the declarator name.
    RegHint(String),
    /// A `\` at the end of a line (continues a directive onto the next line); removed by `preprocess`.
    Cont,
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub tok: Tok,
    pub line: usize,
    pub col: usize,
}


type Defs = std::collections::HashMap<String, Vec<Token>>;

/// Constants of TempleOS's KernelA.HH that programs use without including it.
const CONSTS: &[(&str, i64)] = &[
    ("TRUE", 1), ("FALSE", 0), ("NULL", 0), ("ON", 1), ("OFF", 0), ("CH_SPACE", 0x20), ("CH_SHIFT_SPACE", 0x1F),
    ("I8_MIN", -0x80), ("I8_MAX", 0x7F), ("U8_MIN", 0), ("U8_MAX", 0xFF),
    ("I16_MIN", -0x8000), ("I16_MAX", 0x7FFF), ("U16_MIN", 0), ("U16_MAX", 0xFFFF),
    ("I32_MIN", -0x8000_0000), ("I32_MAX", 0x7FFF_FFFF), ("U32_MIN", 0), ("U32_MAX", 0xFFFF_FFFF),
    ("I64_MIN", i64::MIN), ("I64_MAX", i64::MAX), ("U64_MIN", 0), ("U64_MAX", -1),
    ("INVALID_PTR", i64::MAX), ("STR_LEN", 144), ("JIFFY_FREQ", 1000), ("CDATE_FREQ", 49710),
    ("CH_BACKSPACE", 8), ("CH_ESC", 0x1B), ("CH_SHIFT_ESC", 0x1C),
    ("SUF_REM_CTRL_CHARS", 1), ("SUF_REM_LEADING", 2), ("SUF_REM_TRAILING", 4), ("SUF_REM_SPACES", 8),
    ("SUF_SINGLE_SPACE", 0x10), ("SUF_TO_UPPER", 0x20), ("SUF_TO_LOWER", 0x40),
    ("SFF_IGNORE_CASE", 1), ("SFF_WHOLE_LABELS_BEFORE", 2), ("SFF_WHOLE_LABELS_AFTER", 4), ("SFG_WHOLE_LABELS", 6),
    ("LMF_IGNORE_CASE", 1), ("LMF_EXACT", 2), ("HTT_DEFINE_STR", 4), ("HTT_GLBL_VAR", 8), ("HTT_CLASS", 0x10), ("HTT_FUN", 0x40),
    ("HTT_WORD", 0x80), ("HTT_DICT_WORD", 0x100), ("HTT_KEYWORD", 0x200), ("HTT_FILE", 0x2000), ("HTT_FRAME_PTR", 0x10000),
];
const FCONSTS: &[(&str, f64)] = &[
    ("pi", std::f64::consts::PI), ("inf", f64::INFINITY), ("exp_1", std::f64::consts::E),
    ("log2_10", std::f64::consts::LOG2_10), ("log2_e", std::f64::consts::LOG2_E),
    ("log10_2", std::f64::consts::LOG10_2), ("loge_2", std::f64::consts::LN_2),
    ("loge_10", std::f64::consts::LN_10), ("sqrt2", std::f64::consts::SQRT_2),
    ("F64_MAX", f64::MAX), ("F64_MIN", f64::MIN),
];

/// Does the program use `n` for something of its own: a variable, function or member?
fn declared(toks: &[Token], n: &str) -> bool {
    toks.iter().enumerate().any(|(i, t)| {
        matches!(&t.tok, Tok::Ident(x) if x == n)
            && (matches!(toks.get(i + 1).map(|t| &t.tok), Some(Tok::Assign | Tok::LBracket | Tok::Dot | Tok::Arrow))
                || i > 0
                    && match &toks[i - 1].tok {
                        Tok::Dot | Tok::Arrow => true,
                        Tok::Ident(p) => matches!(p.as_str(), "F64" | "I64" | "U64" | "I32" | "U32" | "I16" | "U16" | "I8" | "U8" | "U0" | "Bool"),
                        _ => false,
                    })
    })
}

/// The value of an `#if` expression, with HolyC's precedence. Names that are not defined are 0.
fn const_expr(toks: &[Token], defs: &Defs) -> Option<i64> {
    fn flat(toks: &[Token], defs: &Defs, depth: usize, out: &mut Vec<Tok>) -> Option<()> {
        let mut i = 0;
        while i < toks.len() {
            match &toks[i].tok {
                Tok::Ident(d) if d == "defined" => {
                    let paren = toks.get(i + 1)?.tok == Tok::LParen;
                    let Tok::Ident(n) = &toks.get(i + 1 + paren as usize)?.tok else { return None };
                    if paren && toks.get(i + 3)?.tok != Tok::RParen {
                        return None;
                    }
                    out.push(Tok::Int(defs.contains_key(n) as i64));
                    i += 1 + 2 * paren as usize;
                }
                Tok::Ident(n) => match defs.get(n) {
                    Some(b) if depth < 32 => {
                        flat(b, defs, depth + 1, out)?;
                    }
                    Some(_) => return None,
                    None => out.push(Tok::Int(0)),
                },
                t => out.push(t.clone()),
            }
            i += 1;
        }
        Some(())
    }
    fn unary(t: &[Tok], i: &mut usize) -> Option<i64> {
        *i += 1;
        Some(match t.get(*i - 1)? {
            Tok::Int(n) => *n,
            Tok::Minus => unary(t, i)?.wrapping_neg(),
            Tok::Plus => unary(t, i)?,
            Tok::Bang => (unary(t, i)? == 0) as i64,
            Tok::Tilde => !unary(t, i)?,
            Tok::LParen => {
                let v = binary(t, i, 0)?;
                *i += 1;
                (t.get(*i - 1) == Some(&Tok::RParen)).then_some(v)?
            }
            _ => return None,
        })
    }
    fn level(t: &Tok) -> Option<u8> {
        Some(match t {
            Tok::OrOr => 1,
            Tok::CaretCaret => 2,
            Tok::AndAnd => 3,
            Tok::EqEq | Tok::Ne => 4,
            Tok::Lt | Tok::Le | Tok::Gt | Tok::Ge => 5,
            Tok::Plus | Tok::Minus => 6,
            Tok::Pipe => 7,
            Tok::Caret => 8,
            Tok::Amp => 9,
            Tok::Star | Tok::Slash | Tok::Percent => 10,
            Tok::Shl | Tok::Shr => 11,
            _ => return None,
        })
    }
    fn binary(t: &[Tok], i: &mut usize, min: u8) -> Option<i64> {
        let mut a = unary(t, i)?;
        while let Some(l) = t.get(*i).and_then(level).filter(|l| *l >= min) {
            let op = &t[*i];
            *i += 1;
            let b = binary(t, i, l + 1)?;
            a = match op {
                Tok::OrOr => (a != 0 || b != 0) as i64,
                Tok::CaretCaret => ((a != 0) != (b != 0)) as i64,
                Tok::AndAnd => (a != 0 && b != 0) as i64,
                Tok::EqEq => (a == b) as i64,
                Tok::Ne => (a != b) as i64,
                Tok::Lt => (a < b) as i64,
                Tok::Le => (a <= b) as i64,
                Tok::Gt => (a > b) as i64,
                Tok::Ge => (a >= b) as i64,
                Tok::Plus => a.wrapping_add(b),
                Tok::Minus => a.wrapping_sub(b),
                Tok::Pipe => a | b,
                Tok::Caret => a ^ b,
                Tok::Amp => a & b,
                Tok::Star => a.wrapping_mul(b),
                Tok::Slash => a.checked_div(b)?,
                Tok::Percent => a.checked_rem(b)?,
                Tok::Shl => a.wrapping_shl(b as u32),
                _ => a.wrapping_shr(b as u32),
            };
        }
        Some(a)
    }
    let mut t = Vec::new();
    flat(toks, defs, 0, &mut t)?;
    let mut i = 0;
    binary(&t, &mut i, 0).filter(|_| i == t.len())
}

/// Days since 1970-01-01 as (year, month, day).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1)
}

/// `__FILE__`, `__LINE__`, `__DIR__`, `__DATE__` and `__TIME__` (UTC, or `SOURCE_DATE_EPOCH`).
fn builtin_macro(n: &str, line: usize, map: &SourceMap) -> Option<Tok> {
    let (file, l) = map.locate(line).unwrap_or(("", line));
    let now = || {
        std::env::var("SOURCE_DATE_EPOCH").ok().and_then(|s| s.parse().ok()).unwrap_or_else(|| {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
        })
    };
    let s = match n {
        "__LINE__" => return Some(Tok::Int(l as i64)),
        "__CMD_LINE__" => return Some(Tok::Int(0)),
        "__FILE__" => file.to_string(),
        "__DIR__" => {
            let full = std::path::Path::new(file).canonicalize().unwrap_or_else(|_| file.into());
            full.parent().map(|p| p.display().to_string()).unwrap_or_default()
        }
        "__DATE__" => {
            let (y, m, d) = civil(now().div_euclid(86_400));
            format!("{m:02}/{d:02}/{:02}", y % 100)
        }
        "__TIME__" => {
            let s = now().rem_euclid(86_400);
            format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
        }
        _ => return None,
    };
    Some(Tok::Str(s.into_bytes()))
}

/// Runs an `#exe { ... }` block, which sees the `#define`s so far but not the program's functions,
/// and returns what it gave to `StreamPrint`: source text to compile in the block's place. What it
/// prints goes to the terminal.
fn run_exe(block: Vec<Token>, defs: &Defs, map: &mut SourceMap) -> Result<Vec<u8>, String> {
    let at = |e: Error| e.msg;
    let mut toks = preprocess_with(block, defs.clone(), map).map_err(at)?;
    let mut all = crate::prelude::needed(&toks).map_err(at)?;
    all.append(&mut toks);
    let prog = crate::parser::parse(&all).map_err(at)?;
    if !prog.cimports.is_empty() {
        return Err("it cannot call C functions".into());
    }
    let elf = crate::asm::assemble_elf(&crate::codegen::generate(&prog), None)?;
    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("hcc-exe-{}-{n}", std::process::id()));
    std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let out = (|| {
        use std::os::unix::fs::PermissionsExt;
        let exe = dir.join("exe");
        std::fs::write(&exe, elf)?;
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o700))?;
        // `StreamPrint` writes to fd 2. stdout may be where `hcc asm` prints.
        std::process::Command::new(&exe).stdout(std::io::stderr()).stderr(std::process::Stdio::piped()).output()
    })();
    let _ = std::fs::remove_dir_all(&dir);
    let out = out.map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("it ended with {}", out.status));
    }
    Ok(out.stderr)
}

/// Handle `#define NAME body` (body runs to the end of the line) and substitute uses of NAME.
fn preprocess(toks: Vec<Token>, map: &mut SourceMap) -> Result<Vec<Token>, Error> {
    let mut defs = Defs::new();
    let used: std::collections::HashSet<&str> =
        toks.iter().filter_map(|t| if let Tok::Ident(n) = &t.tok { Some(n.as_str()) } else { None }).collect();
    let consts = CONSTS.iter().map(|(n, v)| (*n, Tok::Int(*v)));
    for (n, tok) in consts.chain(FCONSTS.iter().map(|(n, v)| (*n, Tok::Float(v.to_bits())))) {
        if used.contains(n) && !declared(&toks, n) {
            defs.insert(n.into(), vec![Token { tok, line: 0, col: 0 }]);
        }
    }
    preprocess_with(toks, defs, map)
}

fn preprocess_with(mut toks: Vec<Token>, mut defs: Defs, map: &mut SourceMap) -> Result<Vec<Token>, Error> {
    let mut out = Vec::new();
    let mut i = 0;
    // Conditional-compilation stack: (parent active, a branch was taken, this branch active).
    let mut conds: Vec<(bool, bool, bool)> = Vec::new();
    while i < toks.len() {
        let t = &toks[i].clone();
        if t.tok == Tok::Cont {
            i += 1;
            continue;
        }
        let active = conds.last().is_none_or(|c| c.2);
        if t.tok == Tok::Hash
            && let Some(Token { tok: Tok::Ident(d), line, .. }) = toks.get(i + 1)
            && *line == t.line
            && matches!(d.as_str(), "ifdef" | "ifndef" | "if" | "ifaot" | "ifaexe" | "ifjit" | "else" | "endif")
        {
            let (l, c, d) = (t.line, t.col, d.clone());
            i += 2;
            let mut rest = Vec::new();
            let mut cl = l;
            while i < toks.len() && toks[i].tok != Tok::Eof && (toks[i].line == cl || toks[i - 1].tok == Tok::Cont) {
                cl = toks[i].line;
                if toks[i].tok != Tok::Cont {
                    rest.push(toks[i].clone());
                }
                i += 1;
            }
            match d.as_str() {
                "endif" => {
                    if conds.pop().is_none() {
                        return Err(Error::new(l, c, "#endif without #if"));
                    }
                }
                "else" => {
                    let Some(top) = conds.last_mut() else {
                        return Err(Error::new(l, c, "#else without #if"));
                    };
                    top.2 = top.0 && !top.1;
                    top.1 = true;
                }
                _ => {
                    let v = match (d.as_str(), rest.as_slice()) {
                        ("ifdef", [Token { tok: Tok::Ident(n), .. }]) => defs.contains_key(n),
                        ("ifndef", [Token { tok: Tok::Ident(n), .. }]) => !defs.contains_key(n),
                        // hcc compiles ahead of time.
                        ("ifaot", _) => true,
                        ("ifaexe" | "ifjit", _) => false,
                        ("if", [Token { tok: Tok::Int(n), .. }]) => *n != 0,
                        ("if", [Token { tok: Tok::Ident(n), .. }]) => {
                            // Follow `#define A B` chains (`#define _CFG_HEAP_DBG FALSE`).
                            let mut body = defs.get(n);
                            for _ in 0..defs.len() {
                                let Some([Token { tok: Tok::Ident(m), .. }]) = body.map(Vec::as_slice) else { break };
                                body = defs.get(m);
                            }
                            match body.map(Vec::as_slice) {
                                Some([Token { tok: Tok::Int(n), .. }]) => *n != 0,
                                Some(_) => const_expr(&rest, &defs).is_none_or(|v| v != 0),
                                None => false,
                            }
                        }
                        ("if", _) => match const_expr(&rest, &defs) {
                            Some(v) => v != 0,
                            None => return Err(Error::new(l, c, "#if needs an integer constant expression")),
                        },
                        _ => return Err(Error::new(l, c, format!("expected a name after #{d}"))),
                    };
                    conds.push((active, v, active && v));
                }
            }
            continue;
        }
        if !active {
            i += 1;
            continue;
        }
        if t.tok == Tok::Hash {
            let (l, c) = (t.line, t.col);
            match toks.get(i + 1) {
                Some(Token { tok: Tok::Ident(d), line, .. }) if d == "define" && *line == l => {}
                // Compile-time-only directives (assertions, compiler options, help indexing) have
                // no effect on the generated code: drop the rest of the line.
                Some(Token { tok: Tok::Ident(d), line, .. })
                    if matches!(d.as_str(), "assert" | "exe" | "help_index" | "help_file") && *line == l =>
                {
                    let exe = d == "exe";
                    i += 2;
                    if exe && toks.get(i).is_some_and(|t| t.tok == Tok::LBrace) {
                        let from = i;
                        let mut depth = 0;
                        while i < toks.len() && toks[i].tok != Tok::Eof {
                            match toks[i].tok {
                                Tok::LBrace => depth += 1,
                                Tok::RBrace => depth -= 1,
                                _ => {}
                            }
                            i += 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        // It runs at compile time. One that neither prints nor makes source only sets
                        // TempleOS's compiler options.
                        let block = &toks[from..i];
                        if !block.iter().any(|t| matches!(&t.tok, Tok::Str(_)) || matches!(&t.tok, Tok::Ident(n) if n == "StreamPrint" || n == "Print")) {
                            continue;
                        }
                        let mut block = block.to_vec();
                        block.push(Token { tok: Tok::Eof, line: l, col: c });
                        match run_exe(block, &defs, map) {
                            Ok(text) => {
                                let mut new = lex_file("<#exe output>", &text, map)?;
                                new.pop(); // Eof
                                toks.splice(i..i, new);
                            }
                            // TempleOS's own blocks look into its kernel and compiler.
                            Err(why) => map.notes.push(Error::new(l, c, format!("#exe block left out: {why}"))),
                        }
                        continue;
                    }
                    let mut cl = l;
                    while i < toks.len() && toks[i].tok != Tok::Eof && (toks[i].line == cl || toks[i - 1].tok == Tok::Cont) {
                        cl = toks[i].line;
                        i += 1;
                    }
                    continue;
                }
                _ => return Err(Error::new(l, c, "unknown preprocessor directive")),
            }
            // `#define "Help/Index"` in KernelA.HH is a (mistyped) help index: ignore the line.
            if let Some(Token { tok: Tok::Str(_), line, .. }) = toks.get(i + 2)
                && *line == l
            {
                i += 3;
                continue;
            }
            let Some(Token { tok: Tok::Ident(name), line, .. }) = toks.get(i + 2) else {
                return Err(Error::new(l, c, "expected a name after #define"));
            };
            if *line != l {
                return Err(Error::new(l, c, "expected a name after #define"));
            }
            let name = name.clone();
            i += 3;
            let mut body = Vec::new();
            let mut cl = l;
            while i < toks.len() && toks[i].tok != Tok::Eof && (toks[i].line == cl || toks[i - 1].tok == Tok::Cont) {
                cl = toks[i].line;
                if toks[i].tok != Tok::Cont {
                    body.push(toks[i].clone());
                }
                i += 1;
            }
            defs.insert(name, body);
            continue;
        }
        if let Tok::Ident(n) = &t.tok
            && n.starts_with("__")
            && let Some(tok) = builtin_macro(n, t.line, map)
        {
            out.push(Token { tok, line: t.line, col: t.col });
            i += 1;
            continue;
        }
        if let Tok::Asm(text) = &t.tok {
            out.push(Token { tok: Tok::Asm(subst_asm(text, &defs)), line: t.line, col: t.col });
            i += 1;
            continue;
        }
        // The intrinsic after `_intern` names it (`_intern IC_FS CTask *Fs();`), even where the
        // compiler's headers `#define` IC_FS as its intermediate-code number.
        if let Tok::Ident(n) = &t.tok
            && defs.contains_key(n)
            && !matches!(out.last(), Some(Token { tok: Tok::Ident(k), .. }) if k == "_intern")
        {
            expand(n, t, &defs, &mut out, 0, map)?;
            i += 1;
            continue;
        }
        out.push(t.clone());
        i += 1;
    }
    if !conds.is_empty() {
        return Err(Error::new(0, 0, "#if without #endif"));
    }
    // `reg` / `noreg` (optionally with a register name: `I64 reg R12 i`) only hint at register
    // allocation, which this compiler decides itself.
    let is_regname = |n: &str| {
        matches!(n, "RAX" | "RBX" | "RCX" | "RDX" | "RSI" | "RDI" | "RBP" | "RSP")
            || n.strip_prefix('R').is_some_and(|d| d.parse::<u8>().is_ok_and(|v| (8..=15).contains(&v)))
    };
    let mut k = 0;
    let mut kept = Vec::with_capacity(out.len());
    let mut hint: Option<Token> = None; // a `reg RSI` waiting for its declarator name
    while k < out.len() {
        // Only a hint when a declarator follows (`I64 reg i`); `reg` alone is also a member name.
        if matches!(&out[k].tok, Tok::Ident(n) if n == "reg" || n == "noreg")
            && matches!(out.get(k + 1).map(|t| &t.tok), Some(Tok::Ident(_) | Tok::Star))
        {
            let is_reg = matches!(&out[k].tok, Tok::Ident(n) if n == "reg");
            k += 1;
            if let Some(Tok::Ident(r)) = out.get(k).map(|t| &t.tok)
                && is_regname(r)
                && matches!(out.get(k + 1).map(|t| &t.tok), Some(Tok::Ident(_) | Tok::Star))
            {
                if is_reg {
                    hint = Some(Token { tok: Tok::RegHint(r.clone()), ..out[k].clone() });
                }
                k += 1;
            }
            continue;
        }
        if matches!(out[k].tok, Tok::Ident(_)) {
            kept.extend(hint.take());
        } else if out[k].tok != Tok::Star {
            hint = None;
        }
        kept.push(out[k].clone());
        k += 1;
    }
    let mut out = kept;
    // `extern "C" ["symbol"]` before a prototype becomes one token.
    for k in 0..out.len() {
        if matches!(&out[k].tok, Tok::Ident(n) if n == "extern")
            && matches!(out.get(k + 1).map(|t| &t.tok), Some(Tok::Str(s)) if c_text(s) == "C")
        {
            let symbol = match out.get(k + 2).map(|t| &t.tok) {
                Some(Tok::Str(s)) => Some(c_text(s)),
                _ => None,
            };
            // The strings go when literals are concatenated below.
            out[k + 1].tok = Tok::Cont;
            if symbol.is_some() {
                out[k + 2].tok = Tok::Cont;
            }
            out[k].tok = Tok::CImport(symbol);
        }
    }
    out.retain(|t| t.tok != Tok::Cont);
    // `_intern` (compiler intrinsic) and `extern` function prototypes are declarations only:
    // treat them like `_extern`, which the parser skips. `extern T name;` is a plain global.
    for k in 0..out.len() {
        match &out[k].tok {
            Tok::Ident(n) if n == "_intern" => out[k].tok = Tok::Ident("_extern".into()),
            Tok::Ident(n) if (n == "extern" || n == "import") && !matches!(out.get(k + 1), Some(Token { tok: Tok::Ident(c), .. }) if c == "class") => {
                // A function prototype has `(` right after its name; `T (*fp)(...)` is a variable.
                let decl: Vec<&Token> = out[k + 1..]
                    .iter()
                    .take_while(|t| !matches!(t.tok, Tok::Semi | Tok::LBrace | Tok::Eof))
                    .collect();
                let is_fn = decl.iter().position(|t| t.tok == Tok::LParen).is_some_and(|p| decl.get(p + 1).is_none_or(|n| n.tok != Tok::Star));
                out[k].tok = if is_fn { Tok::Ident("_extern".into()) } else { Tok::Ident("_extvar".into()) };
            }
            _ => {}
        }
    }
    // Adjacent string literals concatenate (`"a" MACRO "b"`).
    let mut merged: Vec<Token> = Vec::with_capacity(out.len());
    for t in out {
        // `public` only controls symbol visibility in TempleOS's hash table. (`argpop` and
        // `noargpop` are kept: they decide who pops a call's arguments.)
        if matches!(&t.tok, Tok::Ident(n) if matches!(n.as_str(), "public" | "interrupt" | "haserrcode")) {
            continue;
        }
        if let (Tok::Str(b), Some(Token { tok: Tok::Str(a), .. })) = (&t.tok, merged.last_mut()) {
            a.extend_from_slice(b);
            continue;
        }
        merged.push(t);
    }
    Ok(merged)
}

fn c_text(s: &[u8]) -> String {
    String::from_utf8_lossy(s.strip_suffix(&[0]).unwrap_or(s)).into_owned()
}

/// Replace whole-word uses of integer `#define`s (like `SF_ARG1`) inside asm text.
fn subst_asm(text: &str, defs: &std::collections::HashMap<String, Vec<Token>>) -> String {
    subst_asm_depth(text, defs, 0)
}

/// The text of a define made only of numbers, other such defines and `+ - * /` / parentheses.
fn define_text(body: &[Token], defs: &std::collections::HashMap<String, Vec<Token>>, depth: usize) -> Option<String> {
    let mut out = String::new();
    for t in body {
        match &t.tok {
            Tok::Int(n) => out.push_str(&n.to_string()),
            Tok::Ident(n) if depth < 8 => out.push_str(&subst_asm_depth(n, defs, depth + 1)),
            Tok::Plus => out.push('+'),
            Tok::Minus => out.push('-'),
            Tok::Star => out.push('*'),
            Tok::Slash => out.push('/'),
            Tok::Shl => out.push_str("<<"),
            Tok::Shr => out.push_str(">>"),
            Tok::LParen => out.push('('),
            Tok::RParen => out.push(')'),
            _ => return None,
        }
    }
    Some(out)
}

fn subst_asm_depth(text: &str, defs: &std::collections::HashMap<String, Vec<Token>>, depth: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        // `#define PUSH_C_REGS PUSH RAX PUSH RCX ...`: TempleOS asm needs no line breaks between
        // instructions; the translator does, so each `PUSH reg`/`POP reg` gets its own line.
        if let Some(body) = defs.get(word.as_str())
            && body.len() >= 2
            && body.len() % 2 == 0
            && body.chunks(2).all(|p| matches!((&p[0].tok, &p[1].tok), (Tok::Ident(m), Tok::Ident(_)) if m == "PUSH" || m == "POP"))
        {
            let lines: Vec<String> =
                body.chunks(2).map(|p| format!("{} {}", define_text(&p[..1], defs, depth).unwrap_or_default(), define_text(&p[1..], defs, depth).unwrap_or_default())).collect();
            out.push_str(&lines.join("\n\t"));
            word.clear();
            return;
        }
        if let Some(body) = defs.get(word.as_str())
            && let Some(t) = define_text(body, defs, depth)
        {
            if let [Token { tok: Tok::Int(_), .. }] = body.as_slice() {
                out.push_str(&t);
            } else {
                out.push('(');
                out.push_str(&t);
                out.push(')');
            }
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

fn expand(
    name: &str,
    at: &Token,
    defs: &std::collections::HashMap<String, Vec<Token>>,
    out: &mut Vec<Token>,
    depth: usize,
    map: &SourceMap,
) -> Result<(), Error> {
    if depth > 32 {
        return Err(Error::new(at.line, at.col, format!("macro '{name}' expands recursively")));
    }
    for b in &defs[name] {
        match &b.tok {
            Tok::Ident(n) if n.starts_with("__") && builtin_macro(n, at.line, map).is_some() => {
                out.extend(builtin_macro(n, at.line, map).map(|tok| Token { tok, line: at.line, col: at.col }))
            }
            Tok::Ident(n) if defs.contains_key(n) => expand(n, at, defs, out, depth + 1, map)?,
            _ => out.push(Token { tok: b.tok.clone(), line: at.line, col: at.col }),
        }
    }
    Ok(())
}

/// Decode the escape letter after a backslash.
fn escape(c: u8) -> Option<u8> {
    Some(match c {
        b'n' => b'\n',
        b't' => b'\t',
        b'r' => b'\r',
        b'0' => 0,
        b'\\' => b'\\',
        b'"' => b'"',
        b'\'' => b'\'',
        b'`' => b'`',
        b'$' | b'd' => b'$',
        _ => return None,
    })
}

/// The escape at `b[i]`, the byte after the backslash: its value and its length. `\x41` takes up to
/// two hex digits.
fn escape_at(b: &[u8], i: usize) -> Option<(u8, usize)> {
    if !matches!(b.get(i), Some(b'x' | b'X')) {
        return b.get(i).copied().and_then(escape).map(|v| (v, 1));
    }
    let digits: Vec<u8> = b[i + 1..].iter().take(2).map_while(|c| (*c as char).to_digit(16)).map(|d| d as u8).collect();
    (!digits.is_empty()).then(|| (digits.iter().fold(0, |v, d| v << 4 | d), 1 + digits.len()))
}

/// ASCII slice of the source (numeric literals only).
fn txt(b: &[u8], a: usize, e: usize) -> &str {
    std::str::from_utf8(&b[a..e]).unwrap_or("")
}

/// Lex source bytes (TempleOS files are CP437, not UTF-8).
pub fn lex<S: AsRef<[u8]> + ?Sized>(src: &S) -> Result<Vec<Token>, Error> {
    lex_in(src, None)
}

/// Like `lex`, but `#include "file"` is resolved relative to `base`.
pub fn lex_in<S: AsRef<[u8]> + ?Sized>(src: &S, base: Option<&std::path::Path>) -> Result<Vec<Token>, Error> {
    lex_files(&[("", src.as_ref())], base, &mut SourceMap::default())
}

/// Lex several files as one translation unit (later files see earlier definitions). Each file,
/// and each file it includes, gets its own line range in `map` (see `SourceMap`).
pub fn lex_files(files: &[(&str, &[u8])], base: Option<&std::path::Path>, map: &mut SourceMap) -> Result<Vec<Token>, Error> {
    let mut raw = Vec::new();
    for (name, src) in files {
        raw.pop(); // Eof of the previous file
        raw.extend(lex_file(name, src, map)?);
    }
    let raw = include(raw, base, 0, map)?;
    preprocess(raw, map)
}

/// `lex_raw`, with the file's line numbers moved into a range of their own in `map`.
fn lex_file(name: &str, src: &[u8], map: &mut SourceMap) -> Result<Vec<Token>, Error> {
    let off = map.add(name, src.iter().filter(|&&c| c == b'\n').count() + 1);
    let mut toks = lex_raw(src).map_err(|e| Error { line: e.line + off, ..e })?;
    for t in &mut toks {
        t.line += off;
    }
    Ok(toks)
}

fn include(toks: Vec<Token>, base: Option<&std::path::Path>, depth: usize, map: &mut SourceMap) -> Result<Vec<Token>, Error> {
    let mut out = Vec::with_capacity(toks.len());
    let mut i = 0;
    while i < toks.len() {
        let is_inc = toks[i].tok == Tok::Hash
            && matches!(toks.get(i + 1), Some(Token { tok: Tok::Ident(d), line, .. }) if d == "include" && *line == toks[i].line);
        if !is_inc {
            out.push(toks[i].clone());
            i += 1;
            continue;
        }
        let (l, c) = (toks[i].line, toks[i].col);
        let Some(Token { tok: Tok::Str(name), line, .. }) = toks.get(i + 2) else {
            return Err(Error::new(l, c, "expected a quoted file name after #include"));
        };
        if *line != l {
            return Err(Error::new(l, c, "expected a quoted file name after #include"));
        }
        let (Some(base), true) = (base, depth < 16) else {
            return Err(Error::new(l, c, "#include is not available here (or nested too deeply)"));
        };
        let name = String::from_utf8_lossy(name).into_owned();
        // TempleOS adds the extension, and finds a compressed file (`.Z`) by its plain name or the other way round.
        let tries = [name.clone(), format!("{name}.HC"), name.trim_end_matches(".Z").to_string()];
        let path = tries.iter().map(|n| base.join(n)).find(|p| p.is_file()).unwrap_or_else(|| base.join(&name));
        let bytes = std::fs::read(&path).map_err(|e| Error::new(l, c, format!("#include {name}: {e}")))?;
        let mut inner = lex_file(&path.display().to_string(), &bytes, map)?;
        inner.pop(); // Eof
        let dir = path.parent().map(|p| p.to_path_buf());
        out.extend(include(inner, dir.as_deref(), depth + 1, map)?);
        i += 3;
    }
    Ok(out)
}

/// The binary section after a DolDoc file's NUL: records of `U32 num,flags,size,use_cnt`
/// followed by `size` data bytes (CDocBin.start..end, see DocLoad), keyed by `num`.
fn doc_bins(mut b: &[u8]) -> std::collections::HashMap<u32, Vec<u8>> {
    let mut bins = std::collections::HashMap::new();
    let u32_at = |b: &[u8], o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    while b.len() >= 16 {
        let (num, size) = (u32_at(b, 0), u32_at(b, 8) as usize);
        let data = &b[16..(16 + size).min(b.len())];
        bins.insert(num, data.to_vec());
        b = &b[16 + data.len()..];
    }
    bins
}

/// The token for a `$IB,...,BI=n$` / `$IS,...,BI=n$` command (text between the `$`s),
/// or None for any other DolDoc command.
fn ins_bin(cmd: &[u8], bins: &std::collections::HashMap<u32, Vec<u8>>) -> Option<Result<Tok, String>> {
    let size = if cmd.starts_with(b"IB,") {
        false
    } else if cmd.starts_with(b"IS,") {
        true
    } else {
        return None;
    };
    let cmd = String::from_utf8_lossy(cmd);
    let num = cmd.split(',').find_map(|f| f.trim().strip_prefix("BI=")?.parse::<u32>().ok());
    let Some(data) = num.and_then(|n| bins.get(&n)) else {
        return Some(Err(format!("'${cmd}$' names no binary data of this file")));
    };
    Some(Ok(if size { Tok::Int(data.len() as i64) } else { Tok::Str(data.clone()) }))
}

fn lex_raw<S: AsRef<[u8]> + ?Sized>(src: &S) -> Result<Vec<Token>, Error> {
    let b = src.as_ref();
    // A NUL ends the text; DolDoc files keep their binary sprite data after it.
    let nul = b.iter().position(|&c| c == 0);
    let bins = nul.map(|p| doc_bins(&b[p + 1..])).unwrap_or_default();
    // As TempleOS's LexGetChar(): drop the cursor mark (0x05), read shift-space (0x1F) as a
    // space, in string literals too.
    let text: Vec<u8> = b[..nul.unwrap_or(b.len())]
        .iter()
        .filter(|&&c| c != 0x05)
        .map(|&c| if c == 0x1F { b' ' } else { c })
        .collect();
    let b = &text[..];
    let (mut i, mut line, mut col) = (0usize, 1usize, 1usize);
    let mut out = Vec::new();

    // Advance one byte, tracking position.
    macro_rules! bump {
        () => {{
            if b[i] == b'\n' {
                line += 1;
                col = 1;
            } else {
                col += 1;
            }
            i += 1;
        }};
    }

    while i < b.len() {
        let c = b[i];
        match c {
            b' ' | b'\t' | b'\r' | b'\n' => bump!(),
            b'\\' if b.get(i + 1) == Some(&b'\n') || (b.get(i + 1) == Some(&b'\r') && b.get(i + 2) == Some(&b'\n')) => {
                out.push(Token { tok: Tok::Cont, line, col });
                bump!();
            }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    bump!();
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let (sl, sc) = (line, col);
                bump!();
                bump!();
                loop {
                    if i >= b.len() {
                        return Err(Error::new(sl, sc, "unterminated block comment"));
                    }
                    if b[i] == b'*' && b.get(i + 1) == Some(&b'/') {
                        bump!();
                        bump!();
                        break;
                    }
                    bump!();
                }
            }
            b';' | b',' | b'=' | b'+' | b'-' | b'*' | b'/' | b'%' | b'(' | b')' | b'{' | b'}'
            | b'<' | b'>' | b'!' | b'&' | b'|' | b'[' | b']' | b'^' | b'`' | b'~' | b'#' => {
                let two = b.get(i + 1).copied();
                let (tok, len) = match (c, two) {
                    (b'=', Some(b'=')) => (Tok::EqEq, 2),
                    (b'!', Some(b'=')) => (Tok::Ne, 2),
                    (b'<', Some(b'=')) => (Tok::Le, 2),
                    (b'>', Some(b'=')) => (Tok::Ge, 2),
                    (b'<', Some(b'<')) if b.get(i + 2) == Some(&b'=') => (Tok::AssignOp(BinOp::Shl), 3),
                    (b'>', Some(b'>')) if b.get(i + 2) == Some(&b'=') => (Tok::AssignOp(BinOp::Shr), 3),
                    (b'+', Some(b'+')) => (Tok::PlusPlus, 2),
                    (b'-', Some(b'-')) => (Tok::MinusMinus, 2),
                    (b'-', Some(b'>')) => (Tok::Arrow, 2),
                    (b'+', Some(b'=')) => (Tok::AssignOp(BinOp::Add), 2),
                    (b'-', Some(b'=')) => (Tok::AssignOp(BinOp::Sub), 2),
                    (b'*', Some(b'=')) => (Tok::AssignOp(BinOp::Mul), 2),
                    (b'/', Some(b'=')) => (Tok::AssignOp(BinOp::Div), 2),
                    (b'%', Some(b'=')) => (Tok::AssignOp(BinOp::Rem), 2),
                    (b'&', Some(b'=')) => (Tok::AssignOp(BinOp::BitAnd), 2),
                    (b'|', Some(b'=')) => (Tok::AssignOp(BinOp::BitOr), 2),
                    (b'^', Some(b'=')) => (Tok::AssignOp(BinOp::BitXor), 2),
                    (b'<', Some(b'<')) => (Tok::Shl, 2),
                    (b'>', Some(b'>')) => (Tok::Shr, 2),
                    (b'^', Some(b'^')) => (Tok::CaretCaret, 2),
                    (b'&', Some(b'&')) => (Tok::AndAnd, 2),
                    (b'|', Some(b'|')) => (Tok::OrOr, 2),
                    (b'&', _) => (Tok::Amp, 1),
                    (b'[', _) => (Tok::LBracket, 1),
                    (b']', _) => (Tok::RBracket, 1),
                    (b'|', _) => (Tok::Pipe, 1),
                    (b'^', _) => (Tok::Caret, 1),
                    (b'`', _) => (Tok::Backtick, 1),
                    (b';', _) => (Tok::Semi, 1),
                    (b',', _) => (Tok::Comma, 1),
                    (b'=', _) => (Tok::Assign, 1),
                    (b'+', _) => (Tok::Plus, 1),
                    (b'-', _) => (Tok::Minus, 1),
                    (b'*', _) => (Tok::Star, 1),
                    (b'/', _) => (Tok::Slash, 1),
                    (b'%', _) => (Tok::Percent, 1),
                    (b'(', _) => (Tok::LParen, 1),
                    (b')', _) => (Tok::RParen, 1),
                    (b'{', _) => (Tok::LBrace, 1),
                    (b'}', _) => (Tok::RBrace, 1),
                    (b'<', _) => (Tok::Lt, 1),
                    (b'>', _) => (Tok::Gt, 1),
                    (b'#', _) => (Tok::Hash, 1),
                    (b'~', _) => (Tok::Tilde, 1),
                    _ => (Tok::Bang, 1),
                };
                out.push(Token { tok, line, col });
                for _ in 0..len {
                    bump!();
                }
            }
            // `.25` is a float literal too (WinMgr.HC `>.25`): the integer part is optional.
            b'0'..=b'9' | b'.' if b[i] != b'.' || b.get(i + 1).is_some_and(|c| c.is_ascii_digit()) => {
                let (sl, sc) = (line, col);
                let start = i;
                if b[i] == b'0' && matches!(b.get(i + 1), Some(b'x' | b'X')) {
                    bump!();
                    bump!();
                    let ds = i;
                    while i < b.len() && b[i].is_ascii_hexdigit() {
                        bump!();
                    }
                    if i == ds || (i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_')) {
                        return Err(Error::new(sl, sc, "invalid number literal"));
                    }
                    // Up to 64 bits; the top bit makes the value negative, as for an I64 bit pattern.
                    let n = u64::from_str_radix(txt(b, ds, i), 16)
                        .map_err(|_| Error::new(sl, sc, "hex literal too large for 64 bits"))?;
                    out.push(Token { tok: Tok::Int(n as i64), line: sl, col: sc });
                    continue;
                }
                if b[i] == b'0' && matches!(b.get(i + 1), Some(b'b' | b'B')) && matches!(b.get(i + 2), Some(b'0' | b'1')) {
                    bump!();
                    bump!();
                    let ds = i;
                    while i < b.len() && matches!(b[i], b'0' | b'1') {
                        bump!();
                    }
                    if i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                        return Err(Error::new(sl, sc, "invalid number literal"));
                    }
                    let n = u64::from_str_radix(txt(b, ds, i), 2)
                        .map_err(|_| Error::new(sl, sc, "binary literal too large for 64 bits"))?;
                    out.push(Token { tok: Tok::Int(n as i64), line: sl, col: sc });
                    continue;
                }
                while i < b.len() && b[i].is_ascii_digit() {
                    bump!();
                }
                let mut float = false;
                if b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(|c| c.is_ascii_digit()) {
                    float = true;
                    bump!();
                    while i < b.len() && b[i].is_ascii_digit() {
                        bump!();
                    }
                }
                if matches!(b.get(i), Some(b'e' | b'E')) {
                    let d = if matches!(b.get(i + 1), Some(b'+' | b'-')) { 2 } else { 1 };
                    if b.get(i + d).is_some_and(|c| c.is_ascii_digit()) {
                        float = true;
                        for _ in 0..d {
                            bump!();
                        }
                        while i < b.len() && b[i].is_ascii_digit() {
                            bump!();
                        }
                    }
                }
                if i < b.len() && (b[i].is_ascii_alphabetic() || b[i] == b'_') {
                    return Err(Error::new(sl, sc, "invalid number literal"));
                }
                if float {
                    let f: f64 = txt(b, start, i).parse().map_err(|_| Error::new(sl, sc, "invalid float literal"))?;
                    if !f.is_finite() {
                        return Err(Error::new(sl, sc, "float literal out of range"));
                    }
                    out.push(Token { tok: Tok::Float(f.to_bits()), line: sl, col: sc });
                    continue;
                }
                let n = txt(b, start, i)
                    .parse::<i64>()
                    .map_err(|_| Error::new(sl, sc, "integer literal too large for I64"))?;
                out.push(Token { tok: Tok::Int(n), line: sl, col: sc });
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' | 0x80..=0xFF => {
                let (sl, sc) = (line, col);
                let start = i;
                // CP437 letters (bytes >= 0x80) are identifier characters, kept distinct as U+0080..U+00FF.
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] >= 0x80) {
                    bump!();
                }
                if b[start..i] == [0xEC] && !matches!(out.last(), Some(Token { tok: Tok::Ident(d), .. }) if d == "define") {
                    // CP437 0xEC is the infinity sign.
                    out.push(Token { tok: Tok::Float(f64::INFINITY.to_bits()), line: sl, col: sc });
                    continue;
                }
                let latin1: String = b[start..i].iter().map(|&c| c as char).collect();
                let word = latin1.as_str();
                let mut j = i;
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                if word == "asm" && b.get(j) == Some(&b'{') {
                    while i <= j {
                        bump!();
                    }
                    let body = i;
                    let mut depth = 1;
                    while i < b.len() {
                        match b[i] {
                            b'{' => depth += 1,
                            b'}' => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            b'/' if b.get(i + 1) == Some(&b'/') => {
                                while i < b.len() && b[i] != b'\n' {
                                    bump!();
                                }
                                continue;
                            }
                            _ => {}
                        }
                        bump!();
                    }
                    if i >= b.len() {
                        return Err(Error::new(sl, sc, "unterminated 'asm' block"));
                    }
                    // CP437 comments may hold high bytes; keep them lossy.
                    let text = String::from_utf8_lossy(&b[body..i]).into_owned();
                    bump!();
                    out.push(Token { tok: Tok::Asm(text), line: sl, col: sc });
                } else {
                    out.push(Token { tok: Tok::Ident(word.to_string()), line: sl, col: sc });
                }
            }
            b':' => {
                out.push(Token { tok: Tok::Colon, line, col });
                bump!();
            }
            b'.' if b[i..].starts_with(b"...") => {
                out.push(Token { tok: Tok::Ellipsis, line, col });
                bump!();
                bump!();
                bump!();
            }
            b'.' => {
                out.push(Token { tok: Tok::Dot, line, col });
                bump!();
            }
            b'\'' => {
                // HolyC: up to 8 characters, packed little-endian into an I64 ('AB' == 0x4241).
                let (sl, sc) = (line, col);
                bump!();
                let mut val: u64 = 0;
                let mut n = 0;
                loop {
                    let ch = match b.get(i) {
                        None | Some(b'\n') => {
                            return Err(Error::new(sl, sc, "unterminated character literal"))
                        }
                        Some(b'\'') => break,
                        Some(b'\\') => {
                            bump!();
                            let Some((v, len)) = escape_at(b, i) else {
                                return Err(Error::new(sl, sc, "unknown escape in character literal"));
                            };
                            for _ in 1..len {
                                bump!();
                            }
                            v
                        }
                        Some(b'$') if b.get(i + 1) == Some(&b'$') => {
                            // `'$$'` is the single character `$`.
                            bump!();
                            b'$'
                        }
                        Some(&v) => v,
                    };
                    if n == 8 {
                        return Err(Error::new(sl, sc, "character constant longer than 8 characters"));
                    }
                    val |= (ch as u64) << (8 * n);
                    n += 1;
                    bump!();
                }
                bump!();
                if n == 0 {
                    // HolyC `'' expr;` prints expr as one character.
                    out.push(Token { tok: Tok::Ident("_putchar".into()), line: sl, col: sc });
                } else {
                    out.push(Token { tok: Tok::Int(val as i64), line: sl, col: sc });
                }
            }
            b'"' => {
                let (sl, sc) = (line, col);
                bump!();
                let mut s = Vec::new();
                loop {
                    // A raw newline is part of the string, as in TempleOS LexInStr (CtrlsSlider.HC).
                    if i >= b.len() {
                        return Err(Error::new(sl, sc, "unterminated string literal"));
                    }
                    match b[i] {
                        b'"' => {
                            bump!();
                            break;
                        }
                        b'\\' => {
                            let (el, ec) = (line, col);
                            bump!();
                            if i >= b.len() {
                                return Err(Error::new(el, ec, "unterminated escape"));
                            }
                            let Some((e, len)) = escape_at(b, i) else {
                                return Err(Error::new(el, ec, format!("unknown escape '\\{}'", b[i] as char)));
                            };
                            for _ in 1..len {
                                bump!();
                            }
                            s.push(e);
                            bump!();
                        }
                        // `$$` is a single `$`, as in TempleOS LexInStr; a single `$` opens a DolDoc command that runs to
                        // the next `$` and may contain quote characters.
                        b'$' if b.get(i + 1) != Some(&b'$') => {
                            let mut j = i + 1;
                            while j < b.len() && b[j] != b'$' && b[j] != b'\n' {
                                j += 1;
                            }
                            if j < b.len() && b[j] == b'$' {
                                while i <= j {
                                    s.push(b[i]);
                                    bump!();
                                }
                            } else {
                                s.push(b'$');
                                bump!();
                            }
                        }
                        b'$' => {
                            s.push(b'$');
                            bump!();
                            bump!();
                        }
                        other => {
                            s.push(other);
                            bump!();
                        }
                    }
                }
                out.push(Token { tok: Tok::Str(s), line: sl, col: sc });
            }
            b'$' if b.get(i + 1) == Some(&b'$') => {
                out.push(Token { tok: Tok::Ident("$$".into()), line, col });
                bump!();
                bump!();
            }
            // A single `$` opens a DolDoc command (`$WW,0$`) that the compiler ignores, except
            // `$IB,"<1>",BI=1$` (bin 1's bytes, like a string constant) and `$IS,...,BI=1$` (its size).
            b'$' => {
                let (l0, c0) = (line, col);
                bump!();
                let start = i;
                while i < b.len() && b[i] != b'$' && b[i] != b'\n' {
                    bump!();
                }
                let cmd = &b[start..i];
                if i < b.len() && b[i] == b'$' {
                    bump!();
                }
                if let Some(tok) = ins_bin(cmd, &bins) {
                    match tok {
                        Ok(tok) => out.push(Token { tok, line: l0, col: c0 }),
                        Err(msg) => return Err(Error::new(l0, c0, msg)),
                    }
                }
            }
            other => {
                return Err(Error::new(
                    line,
                    col,
                    format!("unexpected character '{}'", other as char),
                ))
            }
        }
    }
    out.push(Token { tok: Tok::Eof, line, col });
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn templeos_cursor_and_shift_space() {
        let toks = |s: &str| super::lex_raw(s).unwrap().into_iter().map(|t| t.tok).collect::<Vec<_>>();
        assert_eq!(toks("I64\x1fa\x05b=\"x\x1f\x05y\";"), toks("I64 ab=\"x y\";"));
    }

    #[test]
    fn push_macros_expand_in_asm() {
        let toks = super::lex("#define SAVE PUSH RAX PUSH RCX\nasm {\n\tSAVE\n}\n").unwrap();
        let text = toks.iter().find_map(|t| if let super::Tok::Asm(a) = &t.tok { Some(a.clone()) } else { None }).unwrap();
        assert!(text.contains("PUSH RAX\n\tPUSH RCX"), "{text}");
    }

    use super::*;

    #[test]
    fn if_follows_define_chains() {
        let toks = lex(b"#define A FALSE\n#define B A\n#if B\nyes\n#else\nno\n#endif\n").unwrap();
        assert!(toks.iter().any(|t| t.tok == Tok::Ident("no".into())));
        assert!(!toks.iter().any(|t| t.tok == Tok::Ident("yes".into())));
    }

    fn toks(s: &str) -> Vec<Tok> {
        lex(s).unwrap().into_iter().map(|t| t.tok).collect()
    }

    #[test]
    fn intern_name_is_not_expanded() {
        // CompilerA.HH defines IC_FS as a number; `_intern IC_FS` still names the intrinsic.
        let t = toks("#define IC_FS 0x15\n_intern IC_FS I64 Fs(); I64 x=IC_FS;");
        assert_eq!(&t[..2], &[Tok::Ident("_extern".into()), Tok::Ident("IC_FS".into())]);
        assert!(t.contains(&Tok::Int(0x15)));
    }

    #[test]
    fn string_and_semi() {
        assert_eq!(toks("\"hi\\n\";"), vec![Tok::Str(b"hi\n".to_vec()), Tok::Semi, Tok::Eof]);
    }

    #[test]
    fn idents_numbers_ops() {
        assert_eq!(
            toks("I64 x = 12 / (y);"),
            vec![
                Tok::Ident("I64".into()),
                Tok::Ident("x".into()),
                Tok::Assign,
                Tok::Int(12),
                Tok::Slash,
                Tok::LParen,
                Tok::Ident("y".into()),
                Tok::RParen,
                Tok::Semi,
                Tok::Eof
            ]
        );
    }

    #[test]
    fn two_char_operators() {
        assert_eq!(
            toks("== != <= >= && || < > ! = { }"),
            vec![
                Tok::EqEq, Tok::Ne, Tok::Le, Tok::Ge, Tok::AndAnd, Tok::OrOr, Tok::Lt, Tok::Gt,
                Tok::Bang, Tok::Assign, Tok::LBrace, Tok::RBrace, Tok::Eof
            ]
        );
        
    }

    #[test]
    fn bitwise_tokens() {
        assert_eq!(
            toks("| ^ ^^ << >> & &&"),
            vec![Tok::Pipe, Tok::Caret, Tok::CaretCaret, Tok::Shl, Tok::Shr, Tok::Amp, Tok::AndAnd, Tok::Eof]
        );
    }

    #[test]
    fn compound_tokens() {
        assert_eq!(
            toks("+= -= <<= >>= ++ -- + -"),
            vec![
                Tok::AssignOp(BinOp::Add), Tok::AssignOp(BinOp::Sub), Tok::AssignOp(BinOp::Shl),
                Tok::AssignOp(BinOp::Shr), Tok::PlusPlus, Tok::MinusMinus, Tok::Plus, Tok::Minus,
                Tok::Eof
            ]
        );
    }

    #[test]
    fn colon_and_ellipsis() {
        assert_eq!(toks("case 1...5:"), vec![
            Tok::Ident("case".into()), Tok::Int(1), Tok::Ellipsis, Tok::Int(5), Tok::Colon, Tok::Eof
        ]);
        assert_eq!(toks("a . b"), vec![Tok::Ident("a".into()), Tok::Dot, Tok::Ident("b".into()), Tok::Eof]);
    }

    #[test]
    fn chars_and_brackets() {
        assert_eq!(
            toks("'a' '\\n' & [ ]"),
            vec![Tok::Int(97), Tok::Int(10), Tok::Amp, Tok::LBracket, Tok::RBracket, Tok::Eof]
        );
        assert_eq!(toks("''"), vec![Tok::Ident("_putchar".into()), Tok::Eof]);
        assert_eq!(toks("'AB'"), vec![Tok::Int(0x4241), Tok::Eof]);
        assert_eq!(toks("1.5 2e3 7"), vec![Tok::Float(1.5f64.to_bits()), Tok::Float(2000f64.to_bits()), Tok::Int(7), Tok::Eof]);
        assert!(lex("'123456789'").is_err());
        assert!(lex("'a").is_err());
    }

    #[test]
    fn comments_skipped() {
        assert_eq!(toks("// x\n/* y */ ;"), vec![Tok::Semi, Tok::Eof]);
    }

    #[test]
    fn nul_ends_the_text() {
        assert_eq!(toks("; \0\x01@ binary"), vec![Tok::Semi, Tok::Eof]);
    }

    #[test]
    fn errors_have_positions() {
        let e = lex("\n  \"abc").unwrap_err();
        assert_eq!((e.line, e.col), (2, 3));
        assert!(lex("\"\\q\"").is_err());
        assert!(lex("/* open").is_err());
        assert!(lex("@").is_err());
        assert!(lex("99999999999999999999").is_err());
        assert!(lex("12ab").is_err());
    }
}
