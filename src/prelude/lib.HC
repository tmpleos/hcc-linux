//@StrPrintJoin
U8 *StrPrintJoin(U8 *dst, U8 *fmt, I64 argc, I64 *argv)
{
  if (!dst) dst = MAlloc(_Fmt(0, fmt, argc, argv, 0)(I64) + 1);
  _Fmt(dst, fmt, argc, argv);
  return dst;
}
//@MStrPrint
U8 *MStrPrint(U8 *fmt, ...)
{
  U8 *dst = MAlloc(_Fmt(0, fmt, argc, argv, 0)(I64) + 1);
  _Fmt(dst, fmt, argc, argv);
  return dst;
}
//@DefinePrint
U0 DefinePrint(U8 *name, U8 *fmt, ...)
{
  U8 *s = MAlloc(_Fmt(0, fmt, argc, argv, 0)(I64) + 1);
  _Fmt(s, fmt, argc, argv);
  DefineLoad(name, s);
  Free(s);
}
//@StreamPrint
// In an #exe block: hcc compiles what comes out of fd 2.
U0 StreamPrint(U8 *fmt, ...)
{
  I64 n = _Fmt(0, fmt, argc, argv, 0), at = 0, put;
  U8 *s = MAlloc(n + 1);
  _Fmt(s, fmt, argc, argv);
  while (at < n) { put = SysWrite(2, s + at, n - at); if (put <= 0) break; at += put; }
  Free(s);
}
//@PutS
U0 PutS(U8 *st) { "%s", st; }
//@PutChars
U0 PutChars(U64 ch) { "%c", ch; }
//@hc_catch_except
// Fs->catch_except: hcc's `catch` always ends the exception.
Bool hc_catch_except;
//@PutExcept
U0 PutExcept(Bool catch_it = TRUE) { hc_catch_except = catch_it; "Except:%c\n", except_ch; }
//@Exit
U0 Exit() { SysExit(0); }
//@ToLower
I64 ToLower(I64 ch) { if (ch >= 'A' && ch <= 'Z') return ch + 32; return ch; }
//@char_bmp_alpha
U32 char_bmp_alpha[16] = {0, 0, 0x87FFFFFF, 0x07FFFFFE, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF};
//@char_bmp_alpha_numeric
U32 char_bmp_alpha_numeric[16] = {0, 0x03FF0000, 0x87FFFFFF, 0x07FFFFFE, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF};
//@char_bmp_dec_numeric
U32 char_bmp_dec_numeric[16] = {0, 0x03FF0000};
//@char_bmp_hex_numeric
U32 char_bmp_hex_numeric[16] = {0, 0x03FF0000, 0x0000007E, 0x0000007E};
//@char_bmp_white_space
U32 char_bmp_white_space[16] = {0x80002600, 1};
//@StrFind
U8 *StrFind(U8 *needle, U8 *haystack, I64 flags = 0)
{
  U8 *start = haystack;
  I64 n = StrLen(needle);
  while (TRUE) {
    if (flags & SFF_IGNORE_CASE) haystack = StrIMatch(needle, haystack);
    else haystack = StrMatch(needle, haystack);
    if (!haystack) return NULL;
    if (!(flags & SFF_WHOLE_LABELS_BEFORE && haystack != start && Bt(char_bmp_alpha_numeric, haystack[-1])
          || flags & SFF_WHOLE_LABELS_AFTER && Bt(char_bmp_alpha_numeric, haystack[n]))) return haystack;
    haystack++;
    if (!*haystack) return NULL;
  }
}
//@StrOcc
I64 StrOcc(U8 *src, I64 ch) { I64 n = 0; if (src) while (*src) { if (*src == ch) n++; src++; } return n; }
//@_InSet
Bool _InSet(I64 ch, U8 *set) { while (*set) { if (*set == ch) return TRUE; set++; } return FALSE; }
//@StrFirstOcc
U8 *StrFirstOcc(U8 *src, U8 *marker) { for (; *src; src++) if (_InSet(*src, marker)) return src; return NULL; }
//@StrLastOcc
U8 *StrLastOcc(U8 *src, U8 *marker) { U8 *res = NULL; for (; *src; src++) if (_InSet(*src, marker)) res = src; return res; }
//@StrFirstRem
U8 *StrFirstRem(U8 *src, U8 *marker, U8 *dst = NULL)
{// Moves what comes before the first marker to dst, and removes it and the marker from src.
  U8 *end = StrFirstOcc(src, marker);
  I64 n;
  if (end) {
    n = end - src;
    if (dst) { MemCpy(dst, src, n); dst[n] = 0; }
    StrCpy(src, end + 1);
  } else {
    if (dst) StrCpy(dst, src);
    *src = 0;
  }
  return dst;
}
//@StrLastRem
U8 *StrLastRem(U8 *src, U8 *marker, U8 *dst = NULL)
{// Moves what comes after the last marker to dst, and removes it and the marker from src.
  U8 *at = StrLastOcc(src, marker);
  if (at) { if (dst) StrCpy(dst, at + 1); *at = 0; }
  else { if (dst) StrCpy(dst, src); *src = 0; }
  return dst;
}
//@StrUtil
U8 *StrUtil(U8 *src, I64 flags)
{// Changes the string in place.
  U8 *in = src, *out = src;
  I64 ch;
  if (flags & SUF_REM_LEADING) while (Bt(char_bmp_white_space, *in)) in++;
  while (ch = *in) {
    in++;
    if (Bt(char_bmp_white_space, ch)) {
      if (flags & SUF_REM_SPACES) goto next;
      if (flags & SUF_SINGLE_SPACE) { ch = ' '; while (Bt(char_bmp_white_space, *in)) in++; }
    } else if (ch < CH_SHIFT_SPACE && flags & SUF_REM_CTRL_CHARS) goto next;
    if (flags & SUF_TO_UPPER) ch = ToUpper(ch);
    if (flags & SUF_TO_LOWER) ch = ToLower(ch);
    *out = ch; out++;
  next:
  }
  if (flags & SUF_REM_TRAILING) while (out != src && Bt(char_bmp_white_space, out[-1])) out--;
  *out = 0;
  return src;
}
//@Str2I64
I64 Str2I64(U8 *st, I64 radix = 10, U8 **_end = NULL)
{// Also "0x20", "0b1010" and "0d123". *_end is where the number stops.
  I64 neg = 0, r = 0, d;
  if (!st || radix < 2 || radix > 36) { if (_end) *_end = st; return 0; }
  while (Bt(char_bmp_white_space, *st)) st++;
  while (*st == '-' || *st == '+') { if (*st == '-') neg = !neg; st++; }
  if (*st == '0') {
    st++;
    d = ToUpper(*st);
    // In radix 16 "0B1" is the number 0xB1.
    if (radix <= 10 || d > 'A' + radix - 11) {
      if (d == 'B') { radix = 2; st++; }
      else if (d == 'D') { radix = 10; st++; }
      else if (d == 'X') { radix = 16; st++; }
    }
  }
  while (TRUE) {
    d = ToUpper(*st);
    if (d >= '0' && d <= '9') d -= '0';
    else if (d >= 'A' && d <= 'Z') d -= 'A' - 10;
    else break;
    if (d >= radix) break;
    r = r * radix + d;
    st++;
  }
  if (_end) *_end = st;
  if (neg) return -r;
  return r;
}
//@Str2F64
F64 Str2F64(U8 *src, U8 **_end = NULL)
{
  F64 p = 1.0, r;
  I64 neg = 0, xneg = 0, m = 0, digits = 0, x = 0, e = 0;
  U8 *s;
  while (*src == ' ' || *src == '\t' || *src == '\n' || *src == '\r') src++;
  if (*src == '-') { neg = 1; src++; } else if (*src == '+') src++;
  if (!StrNCmp(src, "inf", 3)) { if (_end) *_end = src + 3; if (neg) return -inf; return inf; }
  while (*src >= '0' && *src <= '9' || *src == '.' && !xneg) {
    if (*src == '.') xneg = 1;
    else {
      if (digits < 18) { m = m * 10 + *src - '0'; if (m) digits++; if (xneg) x--; }
      else if (!xneg) x++;
    }
    src++;
  }
  if (*src == 'e' || *src == 'E') {
    s = src + 1; xneg = 0;
    if (*s == '-') { xneg = 1; s++; } else if (*s == '+') s++;
    if (*s >= '0' && *s <= '9') {
      while (*s >= '0' && *s <= '9') { if (e < 10000) e = e * 10 + *s - '0'; s++; }
      if (xneg) x -= e; else x += e;
      src = s;
    }
  }
  if (_end) *_end = src;
  r = m;
  // Powers of ten up to 10^22 are exact: one rounding for the usual numbers.
  if (x < 0) e = -x; else e = x;
  while (e > 22 && r != 0.0 && r < inf) { if (x < 0) r = r / 1.0e22; else r = r * 1.0e22; e -= 22; }
  if (e <= 22) { while (e > 0) { p = p * 10.0; e--; } if (x < 0) r = r / p; else r = r * p; }
  if (neg) return -r;
  return r;
}
//@LstMatch
I64 LstMatch(U8 *needle, U8 *lst, I64 flags = 0)
{// The entry's number, or -1; -2 when an abbreviation fits several. An entry that starts with '@'
// is another name of the one before it.
  I64 sub = 0, res = -1;
  U8 *p;
  if (!lst) return -1;
  while (*lst) {
    if (*lst == '@') { sub--; lst++; }
    p = needle;
    while (*p && (*p == *lst || flags & LMF_IGNORE_CASE && ToUpper(*p) == ToUpper(*lst))) { p++; lst++; }
    if (!*p) {
      if (!*lst) return sub;
      if (res != -1) res = -2;
      else if (!(flags & LMF_EXACT)) res = sub;
    }
    while (*lst) lst++;
    lst++;
    sub++;
  }
  return res;
}
//@DefineMatch
I64 DefineMatch(U8 *needle, U8 *name, I64 flags = 0) { return LstMatch(needle, Define(name), flags); }
//@CQue
class CQue { CQue *next, *last; };
//@QueInit
U0 QueInit(CQue *head) { head->next = head; head->last = head; }
//@QueIns
U0 QueIns(CQue *entry, CQue *pred) { CQue *succ = pred->next; pred->next = entry; entry->last = pred; entry->next = succ; succ->last = entry; }
//@QueInsRev
U0 QueInsRev(CQue *entry, CQue *succ) { CQue *pred = succ->last; pred->next = entry; entry->last = pred; entry->next = succ; succ->last = entry; }
//@QueRem
U0 QueRem(CQue *entry) { CQue *next = entry->next, *last = entry->last; last->next = next; next->last = last; }
//@QueCnt
I64 QueCnt(CQue *head) { I64 n = 0; CQue *q; if (head) for (q = head->next; q != head; q = q->next) n++; return n; }
//@QueDel
U0 QueDel(CQue *head, Bool querem = FALSE) { CQue *q = head->next, *next; while (q != head) { next = q->next; if (querem) QueRem(q); Free(q); q = next; } }
//@CFifoU8
class CFifoU8 { U8 *buf; I64 mask, in_ptr, out_ptr; };
//@FifoU8New
CFifoU8 *FifoU8New(I64 size, U8 *mem_task = NULL) { CFifoU8 *f = CAlloc(sizeof(CFifoU8)); I64 n = 1; while (n < size) n <<= 1; f->buf = MAlloc(n); f->mask = n - 1; return f; }
//@FifoU8Del
U0 FifoU8Del(CFifoU8 *f) { Free(f->buf); Free(f); }
//@FifoU8Ins
Bool FifoU8Ins(CFifoU8 *f, U8 b) { I64 n = (f->in_ptr + 1) & f->mask; if (n == f->out_ptr) return FALSE; f->buf[f->in_ptr] = b; f->in_ptr = n; return TRUE; }
//@FifoU8Rem
Bool FifoU8Rem(CFifoU8 *f, U8 *_b) { if (f->in_ptr == f->out_ptr) return FALSE; *_b = f->buf[f->out_ptr]; f->out_ptr = (f->out_ptr + 1) & f->mask; return TRUE; }
//@FifoU8Peek
Bool FifoU8Peek(CFifoU8 *f, U8 *_v) { if (f->in_ptr == f->out_ptr) return FALSE; *_v = f->buf[f->out_ptr]; return TRUE; }
//@FifoU8Flush
U0 FifoU8Flush(CFifoU8 *f) { f->out_ptr = f->in_ptr; }
//@FifoU8Cnt
I64 FifoU8Cnt(CFifoU8 *f) { return (f->in_ptr - f->out_ptr) & f->mask; }
//@CFifoI64
class CFifoI64 { I64 *buf; I64 mask, in_ptr, out_ptr; };
//@FifoI64New
CFifoI64 *FifoI64New(I64 size, U8 *mem_task = NULL) { CFifoI64 *f = CAlloc(sizeof(CFifoI64)); I64 n = 1; while (n < size) n <<= 1; f->buf = MAlloc(8 * n); f->mask = n - 1; return f; }
//@FifoI64Del
U0 FifoI64Del(CFifoI64 *f) { Free(f->buf); Free(f); }
//@FifoI64Ins
Bool FifoI64Ins(CFifoI64 *f, I64 q) { I64 n = (f->in_ptr + 1) & f->mask; if (n == f->out_ptr) return FALSE; f->buf[f->in_ptr] = q; f->in_ptr = n; return TRUE; }
//@FifoI64Rem
Bool FifoI64Rem(CFifoI64 *f, I64 *_q) { if (f->in_ptr == f->out_ptr) return FALSE; *_q = f->buf[f->out_ptr]; f->out_ptr = (f->out_ptr + 1) & f->mask; return TRUE; }
//@FifoI64Peek
Bool FifoI64Peek(CFifoI64 *f, I64 *_v) { if (f->in_ptr == f->out_ptr) return FALSE; *_v = f->buf[f->out_ptr]; return TRUE; }
//@FifoI64Flush
U0 FifoI64Flush(CFifoI64 *f) { f->out_ptr = f->in_ptr; }
//@FifoI64Cnt
I64 FifoI64Cnt(CFifoI64 *f) { return (f->in_ptr - f->out_ptr) & f->mask; }
//@HashStr
I64 HashStr(U8 *st)
{// TempleOS's: shift left and add with the carry.
  U64 h = 0, c;
  if (!st) return 0;
  while (*st) { c = h >> 63; h = (h << 1) + *st + c; st++; }
  return h + (h >> 16) + (h >> 15 & 1);
}
//@CHash
class CHash { CHash *next; U8 *str; U32 type, use_cnt; };
//@CHashGeneric
class CHashGeneric:CHash { I64 user_data0, user_data1, user_data2; };
//@CHashTable
class CHashTable { CHashTable *next; I64 mask, locked_flags; CHash **body; };
//@HashTableNew
CHashTable *HashTableNew(I64 size, U8 *mem_task = NULL)
{// size: a power of two
  CHashTable *t = CAlloc(sizeof(CHashTable));
  t->body = CAlloc(size * 8);
  t->mask = size - 1;
  return t;
}
//@HashAdd
U0 HashAdd(CHash *h, CHashTable *t) { I64 i = HashStr(h->str) & t->mask; h->next = t->body[i]; t->body[i] = h; }
//@HashFind
CHash *HashFind(U8 *st, CHashTable *t, I64 mask, I64 instance = 1)
{// The newest entry of a type in mask; instance 2 is the one before it. Goes on in t->next.
  CHash *h;
  for (; t; t = t->next)
    for (h = t->body[HashStr(st) & t->mask]; h; h = h->next)
      if (h->type & mask && !StrCmp(h->str, st)) { h->use_cnt++; instance--; if (!instance) return h; }
  return NULL;
}
//@HashRemDel
Bool HashRemDel(CHash *h, CHashTable *t, I64 instance = 1)
{
  I64 i = HashStr(h->str) & t->mask;
  CHash *p = t->body[i];
  no_warn instance;
  if (p == h) t->body[i] = h->next;
  else { while (p && p->next != h) p = p->next; if (!p) return FALSE; p->next = h->next; }
  Free(h->str); Free(h);
  return TRUE;
}
//@HashTableDel
U0 HashTableDel(CHashTable *t)
{
  I64 i;
  CHash *h, *next;
  if (!t) return;
  for (i = 0; i <= t->mask; i++) for (h = t->body[i]; h; h = next) { next = h->next; Free(h->str); Free(h); }
  Free(t->body); Free(t);
}
//@QSortI64
U0 QSortI64(I64 *base, I64 num, I64 (*fp_compare)(I64 e1, I64 e2))
{// The compare function gets the values, not their addresses.
  I64 i, *left = base, *right = base + num - 1, pivot, t;
  if (num < 2) return;
  pivot = base[num / 2];
  do {
    while ((*fp_compare)(*left, pivot) < 0) left++;
    while ((*fp_compare)(*right, pivot) > 0) right--;
    if (left <= right) { t = *left; *left = *right; *right = t; left++; right--; }
  } while (left <= right);
  i = right + 1 - base;
  if (1 < i && i < num) QSortI64(base, i, fp_compare);
  i = base + num - left;
  if (1 < i && i < num) QSortI64(left, i, fp_compare);
}
//@_QSort
U0 _QSort(U8 *base, I64 num, I64 width, I64 (*fp_compare)(U8 *e1, U8 *e2), U8 *tmp)
{
  I64 i;
  U8 *left = base, *right = base + (num - 1) * width, *pivot = tmp + width;
  MemCpy(pivot, base + num / 2 * width, width);
  do {
    while ((*fp_compare)(left, pivot) < 0) left += width;
    while ((*fp_compare)(right, pivot) > 0) right -= width;
    if (left <= right) {
      if (left != right) { MemCpy(tmp, right, width); MemCpy(right, left, width); MemCpy(left, tmp, width); }
      left += width; right -= width;
    }
  } while (left <= right);
  i = 1 + (right - base) / width;
  if (1 < i && i < num) _QSort(base, i, width, fp_compare, tmp);
  i = num + (base - left) / width;
  if (1 < i && i < num) _QSort(left, i, width, fp_compare, tmp);
}
//@QSort
U0 QSort(U8 *base, I64 num, I64 width, I64 (*fp_compare)(U8 *e1, U8 *e2))
{// The compare function gets the addresses of two elements.
  U8 *tmp;
  if (width && num > 1) {
    tmp = MAlloc(width * 2);
    _QSort(base, num, width, fp_compare, tmp);
    Free(tmp);
  }
}
//@_rand_seed
// After Seed(n) the numbers are those of TempleOS. TempleOS mixes in the clock otherwise; here the
// kernel gives a start value for another generator (SplitMix64).
I64 _rand_seed;
I64 _rand_mode;
//@Seed
I64 Seed(I64 seed = 0, U8 *task = NULL)
{
  no_warn task;
  if (seed) { _rand_seed = seed; _rand_mode = 2; }
  else { Syscall(318, &_rand_seed, 8, 0); _rand_mode = 1; }
  return _rand_seed;
}
//@RandI64
I64 RandI64()
{
  U64 z = _rand_seed;
  if (_rand_mode == 2) {
    z = 6364136223846793005 * z ^ ((z & 0xFFFFFFFF0000) >> 16) + 1442695040888963407;
    _rand_seed = z;
    return z;
  }
  if (!_rand_mode) Seed;
  _rand_seed += 0x9E3779B97F4A7C15;
  z = _rand_seed;
  z = (z ^ z >> 30) * 0xBF58476D1CE4E5B9;
  z = (z ^ z >> 27) * 0x94D049BB133111EB;
  return z ^ z >> 31;
}
//@RandU64
U64 RandU64() { return RandI64; }
//@RandI32
I32 RandI32() { return RandI64; }
//@RandU32
U32 RandU32() { return RandI64; }
//@RandI16
I16 RandI16() { return RandI64; }
//@RandU16
U16 RandU16() { return RandI64; }
//@Rand
F64 Rand() { return (RandI64 & 0x3FFFFFFFFFFFFFFF) / 4611686018427387904.0; }
//@Arg
F64 Arg(F64 x, F64 y)
{// The angle of the point (x,y).
  if (x > 0.0) return ATan(y / x);
  if (x < 0.0) { if (y < 0.0) return ATan(y / x) - pi; return ATan(y / x) + pi; }
  if (y > 0.0) return pi / 2.0;
  if (y < 0.0) return -pi / 2.0;
  return 0.0;
}
//@Min
F64 Min(F64 a, F64 b) { if (a <= b) return a; return b; }
//@Max
F64 Max(F64 a, F64 b) { if (a >= b) return a; return b; }
//@Clamp
F64 Clamp(F64 d, F64 lo, F64 hi) { if (d < lo) return lo; if (d > hi) return hi; return d; }
//@Saw
F64 Saw(F64 t, F64 period) { F64 q = t / period; return q - Floor(q); }
//@Tri
F64 Tri(F64 t, F64 period) { F64 q = 2.0 * Saw(t, period); if (q <= 1.0) return q; return 2.0 - q; }
//@FloorI64
I64 FloorI64(I64 num, I64 to) { I64 r = num % to; if (r < 0) r += to; return num - r; }
//@CeilI64
I64 CeilI64(I64 num, I64 to) { I64 r = num % to; if (r > 0) r -= to; return num - r; }
//@RoundI64
I64 RoundI64(I64 num, I64 to) { return num - num % to; }
//@EndianU16
U16 EndianU16(U16 d) { return d << 8 | d >> 8; }
//@EndianU32
U32 EndianU32(U32 d) { return d << 24 | (d & 0xFF00) << 8 | d >> 8 & 0xFF00 | d >> 24; }
//@EndianI64
I64 EndianI64(I64 d) { I64 r = 0, i; for (i = 0; i < 8; i++) { r = r << 8 | d & 0xFF; d >>= 8; } return r; }
//@BCnt
I64 BCnt(I64 d) { I64 n = 0; while (d) { d &= d - 1; n++; } return n; }
//@BEqu
Bool BEqu(U8 *bf, I64 bit, Bool val) { if (val) return Bts(bf, bit); return Btr(bf, bit); }
//@LBEqu
Bool LBEqu(U8 *bf, I64 bit, Bool val) { if (val) return LBts(bf, bit); return LBtr(bf, bit); }
//@DayOfWeek
I64 DayOfWeek(I64 i) { if (i >= 0) return i % 7; return 6 - (6 - i) % 7; }
//@FirstDayOfMon
I64 FirstDayOfMon(I64 i) { CDateStruct ds; CDate cdt = 0; cdt.date = i; Date2Struct(&ds, cdt); ds.day_of_mon = 1; cdt = Struct2Date(&ds); return cdt.date; }
//@LastDayOfMon
I64 LastDayOfMon(I64 i) { CDateStruct ds; CDate cdt = 0; cdt.date = i; Date2Struct(&ds, cdt); ds.mon++; if (ds.mon == 13) { ds.mon = 1; ds.year++; } ds.day_of_mon = 1; cdt = Struct2Date(&ds); return cdt.date - 1; }
//@FirstDayOfYear
I64 FirstDayOfYear(I64 i) { CDateStruct ds; CDate cdt = 0; cdt.date = i; Date2Struct(&ds, cdt); return YearStartDate(ds.year); }
//@LastDayOfYear
I64 LastDayOfYear(I64 i) { CDateStruct ds; CDate cdt = 0; cdt.date = i; Date2Struct(&ds, cdt); return YearStartDate(ds.year + 1) - 1; }
//@Now
CDate Now()
{// UTC. %D, %T and Date2Struct(&ds, Now + local_time_offset) show local time.
  I64 ts[2], t;
  CDate cdt;
  Syscall(228, 0, ts);
  t = ts[0] * CDATE_FREQ + ts[1] * CDATE_FREQ / 1000000000;
  cdt.date = YearStartDate(1970) + t / (86400 * CDATE_FREQ);
  cdt.time = t % (86400 * CDATE_FREQ);
  return cdt;
}
//@tS
F64 tS() { I64 ts[2]; Syscall(228, 1, ts); return ts[0] + ts[1] / 1000000000.0; }
//@GetStr
U8 *GetStr(U8 *msg = NULL, U8 *dft = NULL, I64 flags = 0)
{// A line from standard input, in MAlloc()ed memory; dft when it is empty.
  I64 n = 0, max = 256;
  U8 *s = MAlloc(max), *t, ch;
  if (msg) Print(msg, dft);
  while (SysRead(0, &ch, 1) == 1 && ch != '\n') {
    if (n + 1 >= max) { t = MAlloc(2 * max); MemCpy(t, s, n); Free(s); s = t; max *= 2; }
    s[n] = ch; n++;
  }
  no_warn flags;
  s[n] = 0;
  if (!n && dft) { Free(s); return StrNew(dft); }
  return s;
}
//@GetI64
I64 GetI64(U8 *msg = NULL, I64 dft = 0, I64 lo = I64_MIN, I64 hi = I64_MAX)
{
  U8 *s;
  I64 n;
  while (TRUE) {
    if (msg) Print(msg, dft);
    s = GetStr;
    if (!*s) { Free(s); return dft; }
    n = Str2I64(s);
    Free(s);
    if (lo <= n <= hi) return n;
  }
}
//@GetF64
F64 GetF64(U8 *msg = NULL, F64 dft = 0.0, F64 lo = F64_MIN, F64 hi = F64_MAX)
{
  U8 *s;
  F64 d;
  while (TRUE) {
    if (msg) Print(msg, dft);
    s = GetStr;
    if (!*s) { Free(s); return dft; }
    d = Str2F64(s);
    Free(s);
    if (lo <= d && d <= hi) return d;
  }
}
//@YorN
Bool YorN()
{
  U8 *s;
  I64 c;
  while (TRUE) {
    "(y or n)? ";
    s = GetStr; c = ToUpper(*s); Free(s);
    if (c == 'Y') return TRUE;
    if (c == 'N' || !c) return FALSE;
  }
}
//@Str2Date
CDate Str2Date(U8 *src)
{// "mm/dd", "mm/dd/yy", "mm/dd/yyyy", or "*", "*+n", "*-n" for days from now. SM(), EM(), SY() and
// EY() around it give the start or end of that month or year, and "+n" or "-n" may follow.
  CDate res = 0;
  CDateStruct ds, now;
  U8 *st = StrNew(src), *p = st;
  I64 round = 0;
  StrUtil(st, SUF_REM_SPACES | SUF_TO_UPPER);
  if ((*p == 'S' || *p == 'E') && (p[1] == 'M' || p[1] == 'Y') && p[2] == '(') { round = p[0] << 8 | p[1]; p += 3; }
  if (*p == '*') {
    p++;
    if (*p == '+' || *p == '-') res.date = Str2I64(p, 10, &p);
    res += Now + local_time_offset;
  } else {
    MemSet(&ds, 0, sizeof(CDateStruct));
    ds.mon = Str2I64(p, 10, &p);
    if (*p == '/') p++;
    ds.day_of_mon = Str2I64(p, 10, &p);
    if (*p == '/') {
      p++;
      ds.year = Str2I64(p, 10, &p);
      if (ds.year < 100) ds.year += 2000;
    } else {
      Date2Struct(&now, Now + local_time_offset);
      ds.year = now.year;
    }
    // Only a month of the year has a first day to count from.
    if (ds.mon < 1 || ds.mon > 12) { Free(st); return 0; }
    res = Struct2Date(&ds);
  }
  if (*p == ')') p++;
  if (round == 'S' << 8 + 'M') res.date = FirstDayOfMon(res.date);
  else if (round == 'E' << 8 + 'M') res.date = LastDayOfMon(res.date);
  else if (round == 'S' << 8 + 'Y') res.date = FirstDayOfYear(res.date);
  else if (round == 'E' << 8 + 'Y') res.date = LastDayOfYear(res.date);
  if (*p == '+' || *p == '-') res.date += Str2I64(p);
  Free(st);
  return res - local_time_offset;
}
//@StrScan
U8 *StrScan(U8 *src, U8 *fmt, ...)
{// The opposite of StrPrint(): the arguments point to where the values go, for "%s" to a U8 *. A
// field ends at the character after it in fmt, or has the width given. Returns where it stopped.
  I64 k = 0, c, len, i, *dst;
  U8 *buf, *p, **st;
  if (!fmt) throw('Scan');
  while (c = *fmt++) {
    if (c != '%' || *fmt == '%') {
      if (c == '%') fmt++;
      if (*src) src++;
      goto next;
    }
    if (*fmt == '-') fmt++;
    len = 0;
    while (*fmt >= '0' && *fmt <= '9') { len = len * 10 + *fmt - '0'; fmt++; }
    if (*fmt == '*') { fmt++; if (k >= argc) throw('Scan'); len = argv[k++]; }
    c = *fmt++;
    if (c && !len) {
      for (p = src; *p && *p != *fmt; p++);
      len = p - src;
    } else if (c == '.') {
      while (*fmt >= '0' && *fmt <= '9') fmt++;
      if (*fmt == '*') { fmt++; if (k >= argc) throw('Scan'); k++; }
      c = *fmt++;
    }
    if (!c) return src;
    buf = MAlloc(len + 1);
    for (i = 0; i < len && *src; i++) buf[i] = *src++;
    buf[i] = 0;
    if (k >= argc || (c == 'z' || c == 'Z') && k + 1 >= argc) { Free(buf); throw('Scan'); }
    dst = argv[k++];
    if (c == 's') { st = dst; StrCpy(*st, buf); }
    else if (c == 'c') *(dst(U8 *)) = *buf;
    else if (c == 'C') *(dst(U8 *)) = ToUpper(*buf);
    else if (c == 'z') *dst = LstMatch(buf, argv[k++]);
    else if (c == 'Z') *dst = DefineMatch(buf, argv[k++]);
    else if (c == 'd') *dst = Str2I64(buf);
    else if (c == 'X' || c == 'x') *dst = Str2I64(buf, 16);
    else if (c == 'b') *dst = Str2I64(buf, 2);
    else if (c == 'e' || c == 'f' || c == 'g' || c == 'n') *(dst(F64 *)) = Str2F64(buf);
    else if (c == 'D') *dst = Str2Date(buf);
    Free(buf);
next:
  }
  return src;
}
//@_FmtFile
_fmt_file = &FileRead;
//@_FmtFun
// Pairs of a function's address and name; the last has no name and is the end of the code. The
// compiler fills it in (`fun_table` in lib.rs).
I64 hc_fun_tab[2];
// `%p`: "&Name+0x0012", or "&Name" with a comma. Returns the length, 0 if `addr` is not code.
I64 _FmtFun(U8 *dst, I64 addr, I64 comma, I64 max)
{
  I64 *t, *best = NULL, n = 0, off, i;
  U8 *s;
  for (t = hc_fun_tab; t[1]; t += 2)
    if (t[0] <= addr && (!best || t[0] > best[0])) best = t;
  if (!best || addr >= t[0]) return 0;
  dst[n++] = '&';
  if (max > 400) max = 400;
  for (s = best[1]; *s && n < max; s++) dst[n++] = *s;
  if (!comma) {
    off = addr - best[0];
    if (off > 0xFFFF) off = 0xFFFF;
    dst[n++] = '+'; dst[n++] = '0'; dst[n++] = 'x';
    for (i = 12; i >= 0; i -= 4) dst[n++] = "0123456789ABCDEF"[off >> i & 15];
  }
  return n;
}
_fmt_fun = &_FmtFun;
