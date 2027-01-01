//! Library functions written in HolyC, linked in only when a program mentions them.
//!
//! Each entry is `(name, source)`. A chunk is included when its name appears as an identifier in
//! the program or in another included chunk, and chunks are emitted in table order, so a chunk
//! must come after the ones it calls.

use crate::lexer::{Tok, Token};
use std::collections::HashSet;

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
    // The heap of the VM and of `#exe` blocks; native programs get `heap.s`.
    (
        "hc_heap",
        "U8 hc_heap[4194304]; I64 hc_heap_top = 0; U8 *hc_heap_free[13];",
    ),
    // A block is its length, the size asked for (-1 once freed) and the data. Up to 64 KB the length
    // is a power of two from 32 on, with a list of free blocks for each; the larger ones share the last.
    (
        "MAlloc",
        "U8 *MAlloc(I64 size, U8 *mem_task = 0) {\n\
           I64 len = 32, k = 0, *w;\n\
           U8 **at, *p;\n\
           if (size < 0 || size > 4194288) return 0;\n\
           while (k < 12 && len < size + 16) { len <<= 1; k++; }\n\
           if (k == 12) len = (size + 31) & ~15;\n\
           at = &hc_heap_free[k];\n\
           while ((p = *at) && *((p - 16)(I64 *)) < len) at = p;\n\
           if (p) {\n\
             *at = *(p(U8 **));\n\
             for (w = p; w < p + size; w++) *w = 0;\n\
           } else {\n\
             if (hc_heap_top + len > 4194304) return 0;\n\
             p = hc_heap + hc_heap_top + 16;\n\
             hc_heap_top += len;\n\
             *((p - 16)(I64 *)) = len;\n\
           }\n\
           *((p - 8)(I64 *)) = size;\n\
           return p;\n\
         }",
    ),
    ("MSize", "I64 MSize(U8 *p) { return *((p - 8)(I64 *)); }"),
    // Ignores what did not come from this heap, such as a block of the program's own `MAlloc`.
    (
        "Free",
        "U0 Free(U8 *p) {\n\
           I64 *h = p, k = 0;\n\
           if (p < hc_heap + 16 || p >= hc_heap + hc_heap_top || h[-1] < 0) return;\n\
           while (k < 12 && 32 << k != h[-2]) k++;\n\
           h[-1] = -1;\n\
           h[0] = hc_heap_free[k];\n\
           hc_heap_free[k] = p;\n\
         }",
    ),
    ("CAlloc", "U8 *CAlloc(I64 size, U8 *mem_task = 0) { return MAlloc(size); }"),
    ("Bt", "I64 Bt(U8 *bf, I64 bit) { return (bf[bit >> 3] >> (bit & 7)) & 1; }"),
    ("Bts", "I64 Bts(U8 *bf, I64 bit) { I64 r = (bf[bit >> 3] >> (bit & 7)) & 1; bf[bit >> 3] = bf[bit >> 3] | (1 << (bit & 7)); return r; }"),
    ("Btr", "I64 Btr(U8 *bf, I64 bit) { I64 r = (bf[bit >> 3] >> (bit & 7)) & 1; bf[bit >> 3] = bf[bit >> 3] & ~(1 << (bit & 7)); return r; }"),
    ("Btc", "I64 Btc(U8 *bf, I64 bit) { I64 r = (bf[bit >> 3] >> (bit & 7)) & 1; bf[bit >> 3] = bf[bit >> 3] ^ (1 << (bit & 7)); return r; }"),
    ("LBts", "I64 LBts(U8 *bf, I64 bit) { return Bts(bf, bit); }"),
    ("LBtr", "I64 LBtr(U8 *bf, I64 bit) { return Btr(bf, bit); }"),
    ("LBtc", "I64 LBtc(U8 *bf, I64 bit) { return Btc(bf, bit); }"),
    ("Bsf", "I64 Bsf(I64 v) { I64 i; if (!v) return -1; for (i = 0; i < 64; i++) if ((v >> i) & 1) return i; return -1; }"),
    ("Bsr", "I64 Bsr(I64 v) { I64 i; if (!v) return -1; for (i = 63; i >= 0; i--) if ((v >> i) & 1) return i; return -1; }"),
    ("ToF64", "F64 ToF64(I64 i) { return i; }"),
    // Expanded by `chunks`.
    ("@", include_str!("prelude/define.HC")),
    ("_Fmt", include_str!("prelude/fmt.HC")),
    ("StrPrint", "U8 *StrPrint(U8 *dst, U8 *fmt, ...) { _Fmt(dst, fmt, argc, argv); return dst; }"),
    ("CatPrint", "U8 *CatPrint(U8 *dst, U8 *fmt, ...) { _Fmt(dst + StrLen(dst), fmt, argc, argv); return dst; }"),
    ("Print", "U0 Print(U8 *fmt, ...) { U8 buf[1024], *s = buf; I64 n = _Fmt(0, fmt, argc, argv, 0);\n\
         if (n > 1023) s = MAlloc(n + 1); _Fmt(s, fmt, argc, argv); \"%s\", s; if (s != buf) Free(s); }"),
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
    ("StrNew", "U8 *StrNew(U8 *s, U8 *mem_task = 0) { U8 *r = MAlloc(StrLen(s) + 1); StrCpy(r, s); return r; }"),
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
    // Halves go to the even neighbour, like TempleOS's `_ROUND` (x87 FRNDINT, default rounding).
    (
        "Round",
        "F64 Round(F64 x) { I64 i; F64 r; if (x >= 4503599627370496.0 || x <= -4503599627370496.0) return x;\n\
         i = x; if (i > x) i--; r = x - i; if (r > 0.5 || (r == 0.5 && i & 1)) i++; return i; }",
    ),
    ("Floor", "F64 Floor(F64 x) { I64 i = x; if (i > x) i--; return i; }"),
    ("Ceil", "F64 Ceil(F64 x) { I64 i = x; if (i < x) i++; return i; }"),
    // TempleOS compiler intrinsics (`_intern`), written out in HolyC.
    ("Abs", "F64 Abs(F64 d) { if (d < 0.0) return -d; return d; }"),
    ("AbsI64", "I64 AbsI64(I64 i) { if (i < 0) return -i; return i; }"),
    ("SignI64", "I64 SignI64(I64 i) { if (i > 0) return 1; if (i < 0) return -1; return 0; }"),
    ("Sqr", "F64 Sqr(F64 d) { return d * d; }"),
    ("SqrI64", "I64 SqrI64(I64 i) { return i * i; }"),
    ("SqrU64", "U64 SqrU64(U64 i) { return i * i; }"),
    (
        "Sqrt",
        "F64 Sqrt(F64 d) { F64 x = 1.0, s = 1.0, y; I64 i; if (d <= 0.0) return 0.0;\n\
         while (d > 4.0) { d = d / 4.0; s = s * 2.0; } while (d < 0.25) { d = d * 4.0; s = s / 2.0; }\n\
         for (i = 0; i < 8; i++) { y = (x + d / x) / 2.0; x = y; } return x * s; }",
    ),
    (
        "Sin",
        "F64 Sin(F64 x) { F64 t, r; I64 k, n = Round(x / 6.283185307179586);\n\
         x = x - n * 6.283185307179586; t = x; r = x;\n\
         for (k = 1; k < 14; k++) { t = -t * x * x / ((2 * k) * (2 * k + 1)); r += t; } return r; }",
    ),
    ("Cos", "F64 Cos(F64 x) { return Sin(x + 1.5707963267948966); }"),
    ("Tan", "F64 Tan(F64 x) { return Sin(x) / Cos(x); }"),
    (
        "ATan",
        "F64 ATan(F64 x) { F64 t, r, x2, m = 1.0, off = 0.0; I64 k;\n\
         if (x < 0.0) return -ATan(-x);\n\
         if (x > 1.0) { x = 1.0 / x; m = -1.0; off = 1.5707963267948966; }\n\
         x = x / (1.0 + Sqrt(1.0 + x * x)); x = x / (1.0 + Sqrt(1.0 + x * x));\n\
         t = x; r = x; x2 = x * x;\n\
         for (k = 1; k < 20; k++) { t = -t * x2; r += t / (2 * k + 1); } return off + m * 4.0 * r; }",
    ),
    // Linux system calls (`mode` is octal 644, written in hex because HolyC has no octal). The wrappers return what the kernel returns: a negative errno on failure.
    // Only found in programs: `Syscall` is a plain `SYSCALL`, which TempleOS itself does not have.
    (
        "Syscall",
        "I64 Syscall(I64 n, I64 a = 0, I64 b = 0, I64 c = 0, I64 d = 0, I64 e = 0, I64 f = 0) {\n\
           I64 r = 0;\n\
           asm {\n\
             PUSH RSI\n\
             PUSH RDI\n\
             PUSH R10\n\
             MOV RAX,&n[RBP]\n\
             MOV RDI,&a[RBP]\n\
             MOV RSI,&b[RBP]\n\
             MOV RDX,&c[RBP]\n\
             MOV R10,&d[RBP]\n\
             MOV R8,&e[RBP]\n\
             MOV R9,&f[RBP]\n\
             SYSCALL\n\
             POP R10\n\
             POP RDI\n\
             POP RSI\n\
             MOV &r[RBP],RAX\n\
           }\n\
           return r; }",
    ),
    ("SysRead", "I64 SysRead(I64 fd, U8 *buf, I64 n) { return Syscall(0, fd, buf, n); }"),
    ("SysWrite", "I64 SysWrite(I64 fd, U8 *buf, I64 n) { return Syscall(1, fd, buf, n); }"),
    ("SysOpen", "I64 SysOpen(U8 *path, I64 flags = 0, I64 mode = 0x1A4) { return Syscall(2, path, flags, mode); }"),
    ("SysClose", "I64 SysClose(I64 fd) { return Syscall(3, fd); }"),
    ("SysLSeek", "I64 SysLSeek(I64 fd, I64 off, I64 whence = 0) { return Syscall(8, fd, off, whence); }"),
    ("SysUnlink", "I64 SysUnlink(U8 *path) { return Syscall(87, path); }"),
    ("SysGetPid", "I64 SysGetPid() { return Syscall(39); }"),
    ("SysExit", "U0 SysExit(I64 code = 0) { Syscall(231, code); }"),
    // Whole-file helpers with TempleOS's names and shapes. `FileRead` returns a `MAlloc`ed copy with
    // a NUL after the last byte, or NULL.
    (
        "FileRead",
        "U8 *FileRead(U8 *name, I64 *_size = NULL, I64 *_attr = NULL) {\n\
           I64 fd = SysOpen(name, 0), size, got, at = 0;\n\
           U8 *buf;\n\
           if (fd < 0) return NULL;\n\
           size = SysLSeek(fd, 0, 2);\n\
           if (size < 0 || SysLSeek(fd, 0, 0) < 0) { SysClose(fd); return NULL; }\n\
           buf = MAlloc(size + 1);\n\
           if (!buf) { SysClose(fd); return NULL; }\n\
           while (at < size) {\n\
             got = SysRead(fd, buf + at, size - at);\n\
             if (got <= 0) break;\n\
             at += got;\n\
           }\n\
           SysClose(fd);\n\
           buf[at] = 0;\n\
           if (_size) *_size = at;\n\
           if (_attr) *_attr = 0;\n\
           return buf; }",
    ),
    (
        "FileWrite",
        "Bool FileWrite(U8 *name, U8 *buf, I64 size) {\n\
           I64 fd = SysOpen(name, 0x241), put, at = 0;\n\
           if (fd < 0) return FALSE;\n\
           while (at < size) {\n\
             put = SysWrite(fd, buf + at, size - at);\n\
             if (put <= 0) break;\n\
             at += put;\n\
           }\n\
           SysClose(fd);\n\
           return at == size; }",
    ),
    ("FileFind", "Bool FileFind(U8 *name) { I64 fd = SysOpen(name, 0); if (fd < 0) return FALSE; SysClose(fd); return TRUE; }"),
    // Reads one line from standard input into `buf` (room for `max`, NUL included), without the
    // newline. Returns its length, or -1 at end of input. A longer line is cut; the rest is skipped.
    (
        "ReadLine",
        "I64 ReadLine(U8 *buf, I64 max) {\n\
           I64 n = 0;\n\
           U8 ch;\n\
           while (SysRead(0, &ch, 1) == 1) {\n\
             if (ch == '\\n') { buf[n] = 0; return n; }\n\
             if (n < max - 1) buf[n++] = ch;\n\
           }\n\
           buf[n] = 0;\n\
           if (n) return n;\n\
           return -1; }",
    ),
    // Directories and file information. A path that is not there gives a negative result.
    ("SysMkdir", "I64 SysMkdir(U8 *path, I64 mode = 0x1ED) { return Syscall(83, path, mode); }"),
    ("SysRmdir", "I64 SysRmdir(U8 *path) { return Syscall(84, path); }"),
    ("SysRename", "I64 SysRename(U8 *from, U8 *to) { return Syscall(82, from, to); }"),
    ("SysChdir", "I64 SysChdir(U8 *path) { return Syscall(80, path); }"),
    ("SysGetCwd", "I64 SysGetCwd(U8 *buf, I64 size) { return Syscall(79, buf, size); }"),
    // Fills the 144-byte `struct stat` at `st`; `st_mode` is at 24 and `st_size` at 48.
    ("SysStat", "I64 SysStat(U8 *path, U8 *st) { return Syscall(4, path, st); }"),
    (
        "FileSize",
        "I64 FileSize(U8 *name) { U8 st[144]; if (SysStat(name, st) < 0) return -1; return *((st + 48)(I64 *)); }",
    ),
    (
        "IsDir",
        "Bool IsDir(U8 *name) { U8 st[144]; if (SysStat(name, st) < 0) return FALSE; return (*((st + 24)(U32 *)) & 0xF000) == 0x4000; }",
    ),
    // Names in `path`, without `.` and `..`, each ending in a NUL, packed into `buf`. Returns how
    // many there are (names that do not fit are left out), or a negative errno.
    (
        "DirRead",
        "I64 DirRead(U8 *path, U8 *buf, I64 size) {\n\
           U8 ent[4096];\n\
           I64 fd = SysOpen(path, 0x10000), got, at, len, count = 0, used = 0;\n\
           U8 *name;\n\
           if (fd < 0) return fd;\n\
           while ((got = Syscall(217, fd, ent, 4096)) > 0) {\n\
             for (at = 0; at < got; at += *((ent + at + 16)(U16 *))) {\n\
               name = ent + at + 19;\n\
               if (!StrCmp(name, \".\") || !StrCmp(name, \"..\")) continue;\n\
               len = StrLen(name) + 1;\n\
               if (used + len > size) continue;\n\
               MemCpy(buf + used, name, len);\n\
               used += len;\n\
               count++;\n\
             }\n\
           }\n\
           SysClose(fd);\n\
           if (got < 0) return got;\n\
           return count; }",
    ),
    // Processes. `SysFork` returns 0 in the child, like C's `fork`.
    ("SysFork", "I64 SysFork() { return Syscall(57); }"),
    ("SysExecve", "I64 SysExecve(U8 *path, U8 **argv, U8 **envp = NULL) { return Syscall(59, path, argv, envp); }"),
    ("SysWait", "I64 SysWait(I64 pid, I64 *status = NULL) { return Syscall(61, pid, status, 0, 0); }"),
    ("SysPipe", "I64 SysPipe(I32 *fds) { return Syscall(22, fds); }"),
    ("SysDup2", "I64 SysDup2(I64 from, I64 to) { return Syscall(33, from, to); }"),
    ("SysKill", "I64 SysKill(I64 pid, I64 sig) { return Syscall(62, pid, sig); }"),
    // Runs `cmd` with `/bin/sh -c`, sharing this program's stdin and stdout. Returns its exit
    // status, 128 + the signal if it was killed, or -1 if it could not be started.
    (
        "Shell",
        "I64 Shell(U8 *cmd) {\n\
           U8 *argv[4];\n\
           I64 pid, status = 0;\n\
           argv[0] = \"sh\"; argv[1] = \"-c\"; argv[2] = cmd; argv[3] = NULL;\n\
           pid = SysFork();\n\
           if (pid < 0) return -1;\n\
           if (!pid) { SysExecve(\"/bin/sh\", argv); SysExit(127); }\n\
           if (SysWait(pid, &status) < 0) return -1;\n\
           if (status & 0x7F) return 128 + (status & 0x7F);\n\
           return (status >> 8) & 0xFF; }",
    ),
    // TCP over IPv4. Addresses are dotted quads in a string. Each returns a file descriptor (use
    // `SysRead` / `SysWrite` / `SysClose` on it) or a negative errno.
    (
        "_SockAddr",
        "U0 _SockAddr(U8 *sa, U8 *ip, I64 port) {\n\
           I64 i, part = 0, at = 4;\n\
           MemSet(sa, 0, 16);\n\
           sa[0] = 2;\n\
           sa[2] = port >> 8; sa[3] = port;\n\
           for (i = 0; ; i++) {\n\
             if (ip[i] >= '0' && ip[i] <= '9') part = part * 10 + ip[i] - '0';\n\
             else { if (at < 8) sa[at++] = part; part = 0; if (!ip[i]) break; }\n\
           } }",
    ),
    (
        "TcpConnect",
        "I64 TcpConnect(U8 *ip, I64 port) {\n\
           U8 sa[16];\n\
           I64 fd = Syscall(41, 2, 1, 0), r;\n\
           if (fd < 0) return fd;\n\
           _SockAddr(sa, ip, port);\n\
           r = Syscall(42, fd, sa, 16);\n\
           if (r < 0) { SysClose(fd); return r; }\n\
           return fd; }",
    ),
    // Listens on `ip:port` (port 0 picks a free one; ask `TcpPort`).
    (
        "TcpListen",
        "I64 TcpListen(U8 *ip, I64 port) {\n\
           U8 sa[16];\n\
           I64 fd = Syscall(41, 2, 1, 0), r, on = 1;\n\
           if (fd < 0) return fd;\n\
           Syscall(54, fd, 1, 2, &on, 8);\n\
           _SockAddr(sa, ip, port);\n\
           r = Syscall(49, fd, sa, 16);\n\
           if (r >= 0) r = Syscall(50, fd, 16);\n\
           if (r < 0) { SysClose(fd); return r; }\n\
           return fd; }",
    ),
    ("TcpAccept", "I64 TcpAccept(I64 listener) { return Syscall(43, listener, 0, 0); }"),
    (
        "TcpPort",
        "I64 TcpPort(I64 fd) { U8 sa[16]; I64 len = 16, r = Syscall(51, fd, sa, &len); if (r < 0) return r; return sa[2] << 8 | sa[3]; }",
    ),
    // Milliseconds. `nanosleep` takes seconds and nanoseconds.
    (
        "Sleep",
        "U0 Sleep(I64 ms) { I64 ts[2]; if (ms <= 0) return; ts[0] = ms / 1000; ts[1] = ms % 1000 * 1000000; Syscall(35, &ts[0], 0); }",
    ),
    // Milliseconds since the epoch.
    (
        "UnixMS",
        "I64 UnixMS() { I64 ts[2]; Syscall(228, 0, &ts[0]); return ts[0] * 1000 + ts[1] / 1000000; }",
    ),
    // The command line and environment, read from the stack the kernel built. Needs the
    // `hc_argsp` global, which `_start` fills in (and which a shared library never does).
    (
        "ArgC",
        "I64 hc_argsp;\n\
         I64 ArgC() { if (!hc_argsp) return 0; return *(hc_argsp(I64 *)); }",
    ),
    (
        "ArgV",
        "U8 *ArgV(I64 i) { if (i < 0 || i >= ArgC()) return NULL; return *((hc_argsp + 8 + 8 * i)(U8 **)); }",
    ),
    (
        "GetEnv",
        "U8 *GetEnv(U8 *name) {\n\
           U8 **env;\n\
           I64 n = StrLen(name);\n\
           if (!hc_argsp) return NULL;\n\
           env = (hc_argsp + 8 * (ArgC() + 2))(U8 ***);\n\
           for (; *env; env++)\n\
             if (!StrNCmp(*env, name, n) && (*env)[n] == '=') return *env + n + 1;\n\
           return NULL; }",
    ),
    ("SwapU8", "U0 SwapU8(U8 *a, U8 *b) { U8 t = *a; *a = *b; *b = t; }"),
    ("SwapU16", "U0 SwapU16(U16 *a, U16 *b) { U16 t = *a; *a = *b; *b = t; }"),
    ("SwapU32", "U0 SwapU32(U32 *a, U32 *b) { U32 t = *a; *a = *b; *b = t; }"),
    ("SwapI64", "U0 SwapI64(I64 *a, I64 *b) { I64 t = *a; *a = *b; *b = t; }"),
    ("@", include_str!("prelude/lib.HC")),
];

/// `CHUNKS`, with the files of several chunks, each after a `//@Name` line, taken apart.
fn chunks() -> &'static [(&'static str, &'static str)] {
    static ALL: std::sync::OnceLock<Vec<(&str, &str)>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = Vec::new();
        for &(name, src) in CHUNKS {
            if name == "@" {
                all.extend(src.split("//@").skip(1).map(|c| c.split_once('\n').unwrap_or((c, ""))));
            } else {
                all.push((name, src));
            }
        }
        all
    })
}

/// A standalone program has no `CTask`, but the two members `catch` blocks use mean something in
/// it: `Fs->except_ch` is hcc's `except_ch`, and `Fs->catch_except` can be set.
pub fn task_fields(toks: &mut Vec<Token>) {
    let own = toks.iter().enumerate().any(|(i, t)| {
        matches!(&t.tok, Tok::Ident(n) if n == "Fs")
            && i > 0
            // `a * Fs->except_ch` uses it.
            && toks.get(i + 1).is_some_and(|t| t.tok != Tok::Arrow)
            && (toks[i - 1].tok == Tok::Star && i > 1 && matches!(toks[i - 2].tok, Tok::Ident(_)) || matches!(&toks[i - 1].tok, Tok::Ident(n) if n != "return"))
    });
    if own {
        return;
    }
    let mut i = 0;
    while i + 2 < toks.len() {
        if let (Tok::Ident(fs), Tok::Arrow, Tok::Ident(m)) = (&toks[i].tok, &toks[i + 1].tok, &toks[i + 2].tok)
            && fs == "Fs"
        {
            let new = match m.as_str() {
                "except_ch" => "except_ch",
                "catch_except" => "hc_catch_except",
                _ => {
                    i += 1;
                    continue;
                }
            };
            toks[i].tok = Tok::Ident(new.into());
            toks.drain(i + 1..i + 3);
        }
        i += 1;
    }
}

/// Index function bodies once, including signatures with nested default arguments.
pub(crate) fn functions(user: &[Token]) -> HashSet<&str> {
    let mut names = HashSet::new();
    let mut opens = Vec::new();
    for (i, t) in user.iter().enumerate() {
        match t.tok {
            Tok::LParen => opens.push(i),
            Tok::RParen => {
                if let Some(start) = opens.pop()
                    && start >= 2
                    && matches!(user.get(i + 1).map(|t| &t.tok), Some(Tok::LBrace))
                    && matches!(user[start - 2].tok, Tok::Ident(_) | Tok::Star)
                    && let Tok::Ident(name) = &user[start - 1].tok
                {
                    names.insert(name.as_str());
                }
            }
            _ => {}
        }
    }
    names
}

/// Class, global variable and imported C names also take priority over the prelude.
fn declarations(user: &[Token]) -> HashSet<&str> {
    let mut names = HashSet::new();
    let mut import = false;
    let mut depth = 0;
    // Where the statement and, in a declaration, the current declarator start.
    let (mut stmt, mut part) = (0, 0);
    for (i, t) in user.iter().enumerate() {
        match &t.tok {
            Tok::CImport(_) => import = true,
            Tok::LParen if import => {
                if let Tok::Ident(name) = &user[i - 1].tok {
                    names.insert(name.as_str());
                }
                import = false;
                depth += 1;
            }
            Tok::LBrace | Tok::LParen | Tok::LBracket => depth += 1,
            Tok::RBrace | Tok::RParen | Tok::RBracket => depth -= 1,
            Tok::Comma if depth == 0 => part = i + 1,
            Tok::Ident(s) if i > 0 => {
                let next = user.get(i + 1).map(|t| &t.tok);
                if matches!(&user[i - 1].tok, Tok::Ident(k) if k == "class" || k == "union") {
                    if matches!(next, Some(Tok::LBrace | Tok::Colon)) {
                        names.insert(s.as_str());
                    }
                } else if depth == 0
                    && i > stmt
                    && matches!(next, Some(Tok::Semi | Tok::Assign | Tok::LBracket | Tok::Comma))
                    && matches!(&user[stmt].tok, Tok::Ident(k) if !matches!(k.as_str(), "return" | "goto" | "else" | "do"))
                    && matches!(user[stmt + 1].tok, Tok::Ident(_) | Tok::Star)
                    && user[part..i].iter().all(|t| matches!(t.tok, Tok::Ident(_) | Tok::Star))
                {
                    names.insert(s.as_str());
                }
            }
            _ => {}
        }
        if matches!(t.tok, Tok::Semi) || t.tok == Tok::RBrace && depth == 0 {
            (stmt, part) = (i + 1, i + 1);
        }
    }
    names
}

/// `SysExit` of a program that uses C libraries: libc's `exit` writes out its buffers first.
const C_EXIT: &str = "extern \"C\" \"exit\" U0 _hc_exit(I32 code); U0 SysExit(I64 code = 0) { _hc_exit(code); }";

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
        let from = i;
        while fmt.get(i).is_some_and(|c| matches!(c, b'-' | b'0'..=b'9' | b'.' | b',' | b'*')) {
            i += 1;
        }
        let spec = std::str::from_utf8(&fmt[from..i]).unwrap_or("*");
        let (width, dec) = spec.split_once('.').map_or((spec, None), |(w, d)| (w, Some(d)));
        let big = |n: &str, max: u32| !n.is_empty() && n.parse::<u32>().map_or(true, |n| n > max);
        let odd = spec.contains([',', '*'])
            || big(width.trim_start_matches('-'), 200)
            || dec.is_some_and(|d| big(d, 15) || fmt.get(i) != Some(&b'f'));
        if odd || !matches!(fmt.get(i), Some(b'd' | b'u' | b'x' | b'X' | b'o' | b'b' | b's' | b'c' | b'f')) {
            return true;
        }
        i += 1;
    }
    false
}

/// Does the string have one of these conversions?
fn converts(fmt: &[u8], which: &str) -> bool {
    fmt.split(|&c| c == b'%').skip(1).any(|s| s.iter().find(|c| !b"-0123456789.*,t$/lh?".contains(c)).is_some_and(|&c| which.contains(c as char)))
}

/// The first conversion in a format string that `_Fmt` does not have.
pub fn unknown_conversion(fmt: &[u8]) -> Option<char> {
    let mut i = 0;
    while i < fmt.len() {
        i += 1;
        if fmt[i - 1] != b'%' {
            continue;
        }
        while fmt.get(i).is_some_and(|c| b"-0123456789.*,t$/lh?".contains(c)) {
            i += 1;
        }
        match fmt.get(i) {
            Some(c) if b"%duxXobBpPcCfegnsSzZDTQqF".contains(c) => i += 1,
            Some(c) => return Some(*c as char),
            None => return Some('%'),
        }
    }
    None
}

/// Tokens of the prelude chunks `user` needs (without the trailing `Eof`), in dependency order.
pub fn needed(user: &[Token]) -> Result<Vec<Token>, crate::error::Error> {
    select(user, false)
}

pub(crate) fn native(user: &[Token]) -> Result<Vec<Token>, crate::error::Error> {
    select(user, true)
}

fn select(user: &[Token], native: bool) -> Result<Vec<Token>, crate::error::Error> {
    let mut used: HashSet<&str> = user.iter().filter_map(|t| if let Tok::Ident(s) = &t.tok { Some(s.as_str()) } else { None }).collect();
    if user.iter().any(|t| matches!(&t.tok, Tok::Str(s) if needs_runtime_fmt(s))) {
        used.insert("Print");
    }
    // They set a hook of the library's formatter, which a program may replace.
    let mut hooks = vec![("F", "_FmtFile"), ("pP", "_FmtFun")];
    hooks.retain(|(conversions, _)| user.iter().any(|t| matches!(&t.tok, Tok::Str(s) if converts(s, conversions))));
    if user.iter().any(|t| t.tok == Tok::Backtick) {
        used.insert("Pow");
    }
    // TempleOS asm the program carries (`_extern _POW F64 Pow(...)` + `_POW::`) beats the prelude.
    let asm = crate::parser::asm_backed(user);
    let uses_c = user.iter().any(|t| matches!(t.tok, Tok::CImport(_)));
    let mut names = functions(user);
    names.extend(declarations(user));
    let own: Vec<bool> = chunks().iter().map(|(n, _)| names.contains(*n) || asm.contains(*n)).collect();
    let mut lexed: Vec<Option<Vec<Token>>> = vec![None; chunks().len()];
    // What library code itself uses. It never calls the program's functions, which come after it
    // and may do something else: when the program has its own, the library's gets a private name.
    let mut inner = HashSet::new();
    loop {
        let mut grew = false;
        for (i, (name, src)) in chunks().iter().enumerate() {
            if lexed[i].is_none() && (!own[i] && used.contains(*name) || inner.contains(*name)) {
                let src = match *name {
                    "SysExit" if uses_c => C_EXIT,
                    // Native code supplies this body. Only the VM and #exe need
                    // the heap in HolyC, with its fixed 4 MiB arena.
                    "MAlloc" if native && !own[i] => "U8 *MAlloc(I64 size, U8 *mem_task = 0) { return 0; }",
                    "Free" if native => "U0 Free(U8 *p) { }",
                    _ => *src,
                };
                let mut toks = crate::lexer::lex(src)?;
                toks.pop(); // Eof
                for t in &mut toks {
                    t.line += crate::error::PRELUDE_LINE;
                }
                for t in &toks {
                    if let Tok::Ident(s) = &t.tok {
                        inner.insert(s.clone());
                    }
                }
                lexed[i] = Some(toks);
                grew = true;
            }
        }
        if !grew {
            let formats = chunks().iter().zip(&lexed).any(|((n, _), l)| *n == "_Fmt" && l.is_some());
            if !formats || hooks.is_empty() {
                break;
            }
            inner.extend(hooks.drain(..).map(|(_, runtime)| runtime.to_string()));
        }
    }
    let private: std::collections::HashSet<&str> =
        chunks().iter().enumerate().filter(|(i, _)| own[*i] && lexed[*i].is_some()).map(|(_, (n, _))| *n).collect();
    for t in lexed.iter_mut().flatten().flatten() {
        if let Tok::Ident(s) = &mut t.tok
            && private.contains(s.as_str())
        {
            *s = format!("hcp_{s}");
        }
    }
    Ok(lexed.into_iter().flatten().flatten().collect())
}
