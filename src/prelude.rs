//! Library functions written in HolyC, linked in only when a program mentions them.
//!
//! Each entry is `(name, source)`. A chunk is included when its name appears as an identifier in
//! the program or in another included chunk, and chunks are emitted in table order, so a chunk
//! must come after the ones it calls.

use crate::lexer::{Tok, Token};

const CHUNKS: &[(&str, &str)] = &[
    ("StrLen", "I64 StrLen(U8 *s) { I64 n = 0; if (s) while (s[n]) n++; return n; }"),
    (
        "StrCpy",
        "U8 *StrCpy(U8 *dst, U8 *src) { I64 i = 0; while (src[i]) { dst[i] = src[i]; i++; } dst[i] = 0; return dst; }",
    ),
    (
        "StrCmp",
        "I64 StrCmp(U8 *a, U8 *b) { while (*a && *a == *b) { a++; b++; } return *a - *b; }",
    ),
    (
        "MemCpy",
        "U8 *MemCpy(U8 *dst, U8 *src, I64 n) { I64 i; for (i = 0; i < n; i++) dst[i] = src[i]; return dst; }",
    ),
    (
        "MemSet",
        "U8 *MemSet(U8 *dst, I64 val, I64 n) { I64 i; for (i = 0; i < n; i++) dst[i] = val; return dst; }",
    ),
    // A bump allocator over a fixed arena; `Free` releases nothing.
    (
        "MAlloc",
        "U8 hc_heap[4194304]; I64 hc_heap_top = 0;\n\
         U8 *MAlloc(I64 size, U8 *mem_task = 0) {\n\
           I64 at = (hc_heap_top + 15) & ~15;\n\
           if (size < 0 || at + size + 16 > 4194304) return 0;\n\
           hc_heap_top = at + size + 16;\n\
           *((hc_heap + at + 8)(I64 *)) = size;\n\
           return hc_heap + at + 16;\n\
         }",
    ),
    ("MSize", "I64 MSize(U8 *p) { return *((p - 8)(I64 *)); }"),
    ("CAlloc", "U8 *CAlloc(I64 size, U8 *mem_task = 0) { return MAlloc(size); }"),
    ("Free", "U0 Free(U8 *p) { }"),
    ("Bt", "I64 Bt(U8 *bf, I64 bit) { return (bf[bit >> 3] >> (bit & 7)) & 1; }"),
    ("Bts", "I64 Bts(U8 *bf, I64 bit) { I64 r = (bf[bit >> 3] >> (bit & 7)) & 1; bf[bit >> 3] = bf[bit >> 3] | (1 << (bit & 7)); return r; }"),
    ("Btr", "I64 Btr(U8 *bf, I64 bit) { I64 r = (bf[bit >> 3] >> (bit & 7)) & 1; bf[bit >> 3] = bf[bit >> 3] & ~(1 << (bit & 7)); return r; }"),
    ("Btc", "I64 Btc(U8 *bf, I64 bit) { I64 r = (bf[bit >> 3] >> (bit & 7)) & 1; bf[bit >> 3] = bf[bit >> 3] ^ (1 << (bit & 7)); return r; }"),
    ("LBts", "I64 LBts(U8 *bf, I64 bit) { return Bts(bf, bit); }"),
    ("LBtr", "I64 LBtr(U8 *bf, I64 bit) { return Btr(bf, bit); }"),
    ("LBtc", "I64 LBtc(U8 *bf, I64 bit) { return Btc(bf, bit); }"),
    ("Bsf", "I64 Bsf(I64 v) { I64 i; if (!v) return -1; for (i = 0; i < 64; i++) if ((v >> i) & 1) return i; return -1; }"),
    ("Bsr", "I64 Bsr(I64 v) { I64 i; if (!v) return -1; for (i = 63; i >= 0; i--) if ((v >> i) & 1) return i; return -1; }"),
    ("_Fmt", include_str!("prelude/fmt.HC")),
    ("StrPrint", "U8 *StrPrint(U8 *dst, U8 *fmt, ...) { _Fmt(dst, fmt, argc, argv); return dst; }"),
    ("CatPrint", "U8 *CatPrint(U8 *dst, U8 *fmt, ...) { _Fmt(dst + StrLen(dst), fmt, argc, argv); return dst; }"),
    ("Print", "U0 Print(U8 *fmt, ...) { U8 buf[1024]; _Fmt(buf, fmt, argc, argv); \"%s\", buf; }"),
    ("ToF64", "F64 ToF64(I64 i) { return i; }"),
    ("ToI64", "I64 ToI64(F64 f) { return f; }"),
    ("ToBool", "I64 ToBool(I64 i) { return i != 0; }"),
    ("ModU64", "U64 ModU64(U64 *q, U64 d) { U64 n = *q; *q = n / d; return n % d; }"),
    ("ToUpper", "I64 ToUpper(I64 ch) { if (ch >= 'a' && ch <= 'z') return ch - 32; return ch; }"),
    (
        "StrICmp",
        "I64 StrICmp(U8 *a, U8 *b) { while (*a && ToUpper(*a) == ToUpper(*b)) { a++; b++; } return ToUpper(*a) - ToUpper(*b); }",
    ),
    (
        "StrNCmp",
        "I64 StrNCmp(U8 *a, U8 *b, I64 n) { while (n > 0 && *a && *a == *b) { a++; b++; n--; } if (n <= 0) return 0; return *a - *b; }",
    ),
    (
        "StrNICmp",
        "I64 StrNICmp(U8 *a, U8 *b, I64 n) { while (n > 0 && *a && ToUpper(*a) == ToUpper(*b)) { a++; b++; n--; } if (n <= 0) return 0; return ToUpper(*a) - ToUpper(*b); }",
    ),
    (
        "StrMatch",
        "U8 *StrMatch(U8 *needle, U8 *hay) { I64 n = StrLen(needle); if (!n) return hay; while (*hay) { if (!StrNCmp(hay, needle, n)) return hay; hay++; } return 0; }",
    ),
    (
        "StrIMatch",
        "U8 *StrIMatch(U8 *needle, U8 *hay) { I64 n = StrLen(needle); if (!n) return hay; while (*hay) { if (!StrNICmp(hay, needle, n)) return hay; hay++; } return 0; }",
    ),
    ("StrNew", "U8 *StrNew(U8 *s, U8 *mem_task = 0) { return StrCpy(MAlloc(StrLen(s) + 1), s); }"),
    ("MemCmp", "I64 MemCmp(U8 *a, U8 *b, I64 n) { while (n > 0) { if (*a != *b) { if (*a > *b) return 1; return -1; } a++; b++; n--; } return 0; }"),
    ("MemSetU16", "U16 *MemSetU16(U16 *dst, I64 v, I64 n) { I64 i; for (i = 0; i < n; i++) dst[i] = v; return dst; }"),
    ("MemSetU32", "U32 *MemSetU32(U32 *dst, I64 v, I64 n) { I64 i; for (i = 0; i < n; i++) dst[i] = v; return dst; }"),
    ("MemSetI64", "I64 *MemSetI64(I64 *dst, I64 v, I64 n) { I64 i; for (i = 0; i < n; i++) dst[i] = v; return dst; }"),
    ("MinI64", "I64 MinI64(I64 a, I64 b) { if (a < b) return a; return b; }"),
    ("MinU64", "U64 MinU64(U64 a, U64 b) { if (a < b) return a; return b; }"),
    ("MaxI64", "I64 MaxI64(I64 a, I64 b) { if (a > b) return a; return b; }"),
    ("MaxU64", "U64 MaxU64(U64 a, U64 b) { if (a > b) return a; return b; }"),
    ("ClampI64", "I64 ClampI64(I64 n, I64 lo, I64 hi) { if (n < lo) return lo; if (n > hi) return hi; return n; }"),
    ("ClampU64", "U64 ClampU64(U64 n, U64 lo, U64 hi) { if (n < lo) return lo; if (n > hi) return hi; return n; }"),
    ("XchgI64", "I64 XchgI64(I64 *dst, I64 d) { I64 r = *dst; *dst = d; return r; }"),
    ("XchgU32", "U32 XchgU32(U32 *dst, U32 d) { U32 r = *dst; *dst = d; return r; }"),
    ("XchgU16", "U16 XchgU16(U16 *dst, U16 d) { U16 r = *dst; *dst = d; return r; }"),
    ("XchgU8", "U8 XchgU8(U8 *dst, U8 d) { U8 r = *dst; *dst = d; return r; }"),
    ("LXchgI64", "I64 LXchgI64(I64 *dst, I64 d) { return XchgI64(dst, d); }"),
    ("Sign", "F64 Sign(F64 d) { if (d > 0.0) return 1.0; if (d < 0.0) return -1.0; return 0.0; }"),
    ("Trunc", "F64 Trunc(F64 x) { I64 i = x; return i; }"),
    ("Ln", "F64 Ln(F64 x) { I64 e = 0, k; F64 s, s2, t, r; if (x <= 0.0) return 0.0; while (x >= 1.4142135623730951) { x = x / 2.0; e++; } while (x < 0.7071067811865476) { x = x * 2.0; e--; } s = (x - 1.0) / (x + 1.0); s2 = s * s; t = s; r = 0.0; for (k = 1; k < 60; k += 2) { r += t / k; t = t * s2; } return 2.0 * r + e * 0.6931471805599453; }"),
    ("Exp", "F64 Exp(F64 x) { I64 n, k; F64 r, t, sum; if (x > 700.0) x = 700.0; if (x < -700.0) return 0.0; n = x / 0.6931471805599453; if (x < 0.0) n--; r = x - n * 0.6931471805599453; t = 1.0; sum = 1.0; for (k = 1; k < 30; k++) { t = t * r / k; sum += t; } while (n > 0) { sum = sum * 2.0; n--; } while (n < 0) { sum = sum / 2.0; n++; } return sum; }"),
    ("Pow", "F64 Pow(F64 b, F64 p) { I64 n, neg = 0; F64 r = 1.0; if (p == 0.0) return 1.0; if (b == 0.0) return 0.0; n = p; if (n == p && n > -1024 && n < 1024) { if (n < 0) { neg = 1; n = -n; } while (n > 0) { if (n & 1) r = r * b; b = b * b; n = n >> 1; } if (neg) return 1.0 / r; return r; } if (b < 0.0) return 0.0; return Exp(p * Ln(b)); }"),
    ("Log2", "F64 Log2(F64 x) { return Ln(x) / 0.6931471805599453; }"),
    ("Log10", "F64 Log10(F64 x) { return Ln(x) / 2.302585092994046; }"),
    ("Pow10", "F64 Pow10(F64 d) { return Pow(10.0, d); }"),
    ("Round", "F64 Round(F64 x) { I64 i; if (x < 0.0) { i = 0.5 - x; return -i; } i = x + 0.5; return i; }"),
    ("Floor", "F64 Floor(F64 x) { I64 i = x; if (i > x) i--; return i; }"),
    ("Ceil", "F64 Ceil(F64 x) { I64 i = x; if (i < x) i++; return i; }"),
];

/// Does `user` define a function called `name` (`<type> name(...) {`)?
fn defines(user: &[Token], name: &str) -> bool {
    user.iter().enumerate().any(|(i, t)| {
        if !matches!(&t.tok, Tok::Ident(s) if s == name) || i == 0 || user.get(i + 1).map(|n| &n.tok) != Some(&Tok::LParen) {
            return false;
        }
        if !matches!(user[i - 1].tok, Tok::Ident(_) | Tok::Star) {
            return false;
        }
        let mut depth = 0;
        for (j, t) in user.iter().enumerate().skip(i + 1) {
            match t.tok {
                Tok::LParen => depth += 1,
                Tok::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        return user.get(j + 1).map(|n| &n.tok) == Some(&Tok::LBrace);
                    }
                }
                _ => {}
            }
        }
        false
    })
}

/// Tokens of the prelude chunks `user` needs (without the trailing `Eof`), in dependency order.
/// Does a print-statement format use something only the runtime formatter handles?
pub fn needs_runtime_fmt(fmt: &[u8]) -> bool {
    let mut i = 0;
    while i < fmt.len() {
        if fmt[i] != b'%' {
            i += 1;
            continue;
        }
        i += 1;
        if fmt.get(i) == Some(&b'%') {
            i += 1;
            continue;
        }
        let mut comma = false;
        while let Some(c) = fmt.get(i).filter(|c| matches!(c, b'-' | b'0'..=b'9' | b'.' | b',' | b'*')) {
            comma |= *c == b',';
            i += 1;
        }
        if comma || !matches!(fmt.get(i), Some(b'd' | b'u' | b'x' | b'X' | b'o' | b'b' | b's' | b'c' | b'f')) {
            return true;
        }
        i += 1;
    }
    false
}

pub fn needed(user: &[Token]) -> Result<Vec<Token>, crate::error::Error> {
    let mut used: Vec<String> = user.iter().filter_map(|t| if let Tok::Ident(s) = &t.tok { Some(s.clone()) } else { None }).collect();
    if user.iter().any(|t| matches!(&t.tok, Tok::Str(s) if needs_runtime_fmt(s))) {
        used.push("Print".to_string());
    }
    if user.iter().any(|t| t.tok == Tok::Backtick) {
        used.push("Pow".to_string());
    }
    let mut lexed: Vec<Option<Vec<Token>>> = vec![None; CHUNKS.len()];
    loop {
        let mut grew = false;
        for (i, (name, src)) in CHUNKS.iter().enumerate() {
            if lexed[i].is_none() && !defines(user, name) && used.iter().any(|u| u == name) {
                let mut toks = crate::lexer::lex(src)?;
                toks.pop(); // Eof
                for t in &mut toks {
                    t.line += crate::error::PRELUDE_LINE;
                }
                for t in &toks {
                    if let Tok::Ident(s) = &t.tok {
                        used.push(s.clone());
                    }
                }
                lexed[i] = Some(toks);
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    Ok(lexed.into_iter().flatten().flatten().collect())
}
