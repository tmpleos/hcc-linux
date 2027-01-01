I64 _FmtNum(U8 *d, I64 v, I64 base, I64 sgn, I64 up)
{
  U8 t[72];
  I64 n = 0, len = 0, r;
  U64 m = v;
  if (sgn && v < 0) { d[len] = '-'; len++; m = -v; }
  if (!m) { t[n] = '0'; n++; }
  while (m) {
    r = m % base;
    if (r < 10) t[n] = '0' + r;
    else if (up) t[n] = 'A' + r - 10;
    else t[n] = 'a' + r - 10;
    n++;
    m = m / base;
  }
  while (n > 0) { n--; d[len] = t[n]; len++; }
  d[len] = 0;
  return len;
}
F64 _FmtP10(I64 n)
{
  F64 p = 1.0;
  while (n > 0) { p = p * 10.0; n--; }
  return p;
}
F64 _FmtScale(F64 d, I64 n)
{
  if (n < 0) return d * _FmtP10(-n);
  return d / _FmtP10(n);
}
// Digits of d >= 0 with `dec` decimals, as TempleOS rounds them: at most 17 significant, then zeros.
I64 _FmtFix(U8 *out, F64 d, I64 dec)
{
  U8 t[400];
  I64 n = 0, len = 0, zeros = 0, m, i = 0;
  F64 s = d * _FmtP10(dec);
  while (s >= 1.0e17) { s = s / 10.0; zeros++; }
  m = Round(s);
  while (i <= dec || m || zeros) {
    if (dec && i == dec) { t[n] = '.'; n++; }
    if (zeros) { t[n] = '0'; zeros--; }
    else { t[n] = '0' + m % 10; m = m / 10; }
    n++;
    i++;
  }
  while (n > 0) { n--; out[len] = t[n]; len++; }
  out[len] = 0;
  return len;
}
// %f %e %g into `out`. For %e and %g `width` is the whole field (default 12), as in TempleOS.
I64 _FmtFlt(U8 *out, F64 d, I64 c, I64 width, I64 dec, I64 zero)
{
  U8 t[420], ex[8];
  I64 neg = 0, n = 0, len = 0, xl = 0, xn, pass, i, k, sci = 0;
  F64 m, r;
  if (d != d) { StrCpy(out, "nan"); return 3; }
  if (d < 0.0) { neg = 1; d = -d; }
  if (d != 0.0 && d == d * 2.0) {
    if (neg) { StrCpy(out, "-inf"); return 4; }
    StrCpy(out, "inf"); return 3;
  }
  if (c != 'f') {
    if (!width) width = 12;
    if (dec < 0) dec = 0;
    if (d != 0.0) {
      m = d;
      while (m >= 10.0) { m = m / 10.0; n++; }
      while (m < 1.0) { m = m * 10.0; n--; }
    }
    sci = c == 'e' || n >= width - 1 - dec || n < 1 - dec;
  }
  if (sci) {
    // The mantissa gets the room the exponent leaves; rounding it can move the exponent.
    for (pass = 0; pass < 2; pass++) {
      xn = n; if (xn < 0) xn = -xn;
      k = 1; i = xn; while (i >= 10) { i = i / 10; k++; }
      xl = k + 1; if (n < 0) xl++;
      ex[0] = 'e'; i = 1; if (n < 0) { ex[1] = '-'; i = 2; }
      _FmtNum(ex + i, xn, 10, 1, 0);
      dec = width - xl - 2 - neg;
      if (dec < 0) dec = 0;
      m = _FmtScale(d, n);
      if (d == 0.0) break;
      r = m + 0.5 / _FmtP10(dec);
      if (r < 1.0) n--;
      else if (r >= 10.0) n++;
      else break;
    }
    d = _FmtScale(d, n);
  }
  if (dec < 0) dec = 6;
  if (dec > 40) dec = 40;
  len = _FmtFix(t, d, dec);
  if (sci) { StrCpy(t + len, ex); len += xl; }
  k = 0;
  if (neg) { out[0] = '-'; k = 1; }
  // %e and %g keep the rightmost characters of a field that is too narrow, as TempleOS does.
  i = 0;
  if (c != 'f' && len + neg > width) { i = len + neg - width; if (i > len) i = len; }
  if (zero) while (len - i + k < width) { out[k] = '0'; k++; }
  while (i < len) { out[k] = t[i]; k++; i++; }
  out[k] = 0;
  return k;
}
// %n: engineering notation, an exponent that is a multiple of 3. With `unit` a letter stands for
// the exponent: that of 10^aux, or with `pick` the one that fits.
I64 _FmtEng(U8 *out, F64 d, I64 width, I64 dec, I64 unit, I64 pick, I64 aux, I64 zero)
{
  U8 t[420], ex[8];
  I64 neg = 0, n = 0, k = 0, len, xl, i, more = 0;
  F64 m;
  if (!width) width = 12;
  if (d != d || d != 0.0 && d == d * 2.0) return _FmtFlt(out, d, 'f', 0, 0, 0);
  if (d < 0.0) { neg = 1; d = -d; }
  if (d != 0.0) {
    m = d;
    while (m >= 1000.0) { m = m / 1000.0; n += 3; }
    while (m < 1.0) { m = m * 1000.0; n -= 3; }
  }
  if (unit && !pick) { more = n - aux; n = aux / 3 * 3; }
  if (unit && n >= -24 && n <= 24) {
    if (n < 0) ex[0] = "munpfazy"[-n / 3 - 1];
    else if (n > 0) ex[0] = "KMGTPEZY"[n / 3 - 1];
    else ex[0] = ' ';
    ex[1] = 0; xl = 1;
  } else {
    ex[0] = 'e'; xl = 1 + _FmtNum(ex + 1, n, 10, 1, 0);
  }
  d = _FmtScale(d, n);
  if (dec < 0) {
    m = d; i = 1;
    while (m >= 10.0) { m = m / 10.0; i++; }
    // As TempleOS counts when the unit is given.
    if (more > 0) { if (i > 3) i = 3; i += more; }
    dec = width - xl - 1 - i - neg;
    if (dec < 0) dec = 0;
  }
  if (neg) { out[0] = '-'; k = 1; }
  if (dec > 17) dec = 17;
  len = _FmtFix(t, d, dec);
  if (zero) for (i = len + xl + neg; i < width; i++) { out[k] = '0'; k++; }
  StrCpy(out + k, t);
  StrCpy(out + k + len, ex);
  return k + len + xl;
}
I64 _FmtDate(U8 *d, I64 cdt, I64 time)
{
  CDateStruct ds;
  I64 a, b, c, sep = '/';
  Date2Struct(&ds, cdt + local_time_offset);
  a = ds.mon; b = ds.day_of_mon; c = ds.year % 100;
  if (time) { a = ds.hour; b = ds.min; c = ds.sec; sep = ':'; }
  if (c < 0) c = -c;
  d[0] = '0' + a / 10; d[1] = '0' + a % 10; d[2] = sep;
  d[3] = '0' + b / 10; d[4] = '0' + b % 10; d[5] = sep;
  d[6] = '0' + c / 10; d[7] = '0' + c % 10; d[8] = 0;
  return 8;
}
// %Q writes a string as HolyC source text, %q reads such text. `dollar`: a dollar sign is \d, else two
// of them; `slash`: percent signs are doubled. Returns the length; no `dst`: only that.
I64 _FmtQuote(U8 *dst, U8 *s, I64 undo, I64 dollar, I64 slash)
{
  U8 t[8];
  I64 n = 0, c, e, i, v, len;
  if (s) while (c = *s) {
    s++;
    len = 1;
    if (!undo) {
      e = 0;
      if (c == '\n') e = 'n'; else if (c == '\r') e = 'r'; else if (c == '\t') e = 't';
      else if (c == '"' || c == '\\') e = c;
      else if (c == '$$' && dollar) e = 'd';
      t[0] = c;
      if (e) { t[0] = '\\'; t[1] = e; len = 2; }
      else if (c == '$$' || c == '%' && slash) { t[1] = c; len = 2; }
      else if (c < 0x1F || c == 0x7F) {
        t[0] = '\\'; t[1] = 'x'; t[2] = "0123456789ABCDEF"[c >> 4]; t[3] = "0123456789ABCDEF"[c & 15]; len = 4;
      }
    } else {
      e = *s;
      if (c == '$$' && e == '$$' || c == '%' && slash && e == '%') s++;
      else if (c == '\\') {
        if (e == '0') { c = 0; s++; }
        else if (e == '\'' || e == '`' || e == '"' || e == '\\') { c = e; s++; }
        else if (e == 'd') { c = '$$'; s++; }
        else if (e == 'n') { c = '\n'; s++; }
        else if (e == 'r') { c = '\r'; s++; }
        else if (e == 't') { c = '\t'; s++; }
        else if (e == 'x' || e == 'X') {
          s++; c = 0;
          for (i = 0; i < 2; i++) {
            v = *s;
            if (v >= '0' && v <= '9') v -= '0';
            else if (v >= 'a' && v <= 'f') v -= 'a' - 10;
            else if (v >= 'A' && v <= 'F') v -= 'A' - 10;
            else break;
            c = c * 16 + v; s++;
          }
        }
      }
      t[0] = c;
    }
    if (dst) for (i = 0; i < len; i++) dst[n + i] = t[i];
    n += len;
  }
  if (dst) dst[n] = 0;
  return n;
}
// Reads a file for `%F`; only set in a program that uses it (see `_FmtFile`).
U8 *(*_fmt_file)(U8 *name, I64 *_size, I64 *_attr) = NULL;
// The name of a function for `%p`; only set in a program that uses it (see `_FmtFun`).
I64 (*_fmt_fun)(U8 *dst, I64 addr, I64 comma, I64 max) = NULL;
// Formats to `dst` and returns the end. Without `w` nothing is written: from NULL, the result is
// the length.
U8 *_Fmt(U8 *dst, U8 *fmt, I64 argc, I64 *argv, I64 w = 1)
{
  U8 tmp[480], tmp2[640];
  U8 *s, *own;
  I64 k = 0, left, zero, width, c, n, pad, comma, trunc, unit, pick, aux, i, j, neg, dec, rep, max, dollar, slash;
  while (*fmt) {
    if (*fmt != '%') { if (w) *dst = *fmt; dst++; fmt++; }
    else if (fmt[1] == '%') { if (w) *dst = '%'; dst++; fmt += 2; }
    else {
      fmt++;
      left = 0; zero = 0; width = 0; comma = 0; dec = -1; trunc = 0; unit = 0; pick = 0; aux = 0; own = 0; rep = 1; dollar = 0; slash = 0;
      while (*fmt == '-' || *fmt == '0' || *fmt == ',') {
        if (*fmt == '-') left = 1; else if (*fmt == ',') comma = 1; else zero = 1;
        fmt++;
      }
      while (*fmt >= '0' && *fmt <= '9') { width = width * 10 + *fmt - '0'; fmt++; }
      if (*fmt == '*') { fmt++; if (k >= argc) throw('StrPrint'); width = argv[k]; k++; }
      if (*fmt == '.') {
        fmt++; dec = 0;
        while (*fmt >= '0' && *fmt <= '9') { dec = dec * 10 + *fmt - '0'; fmt++; }
        if (*fmt == '*') { fmt++; if (k >= argc) throw('StrPrint'); dec = argv[k]; k++; }
      }
      while (*fmt == ',' || *fmt == 't' || *fmt == '$$' || *fmt == '/' || *fmt == 'l' || *fmt == 'h') {
        if (*fmt == ',') comma = 1;
        else if (*fmt == 't') trunc = 1;
        else if (*fmt == '$$') dollar = 1;
        else if (*fmt == '/') slash = 1;
        else if (*fmt == 'h') {
          unit = 1; aux = 0; neg = 0;
          if (fmt[1] == '?') { pick = 1; fmt++; }
          else if (fmt[1] == '*') { fmt++; if (k >= argc) throw('StrPrint'); aux = argv[k]; k++; }
          else {
            if (fmt[1] == '-') { neg = 1; fmt++; }
            while (fmt[1] >= '0' && fmt[1] <= '9') { aux = aux * 10 + fmt[1] - '0'; fmt++; }
            if (neg) aux = -aux;
          }
        }
        fmt++;
      }
      c = *fmt;
      if (c) fmt++;
      if (k >= argc || (c == 'z' || c == 'Z') && k + 1 >= argc) throw('StrPrint');
      s = tmp; n = 0;
      if (unit && (c == 'd' || c == 'u')) n = _FmtEng(tmp, ToF64(argv[k]), width, dec, 1, pick, aux, zero && !left);
      else if (c == 'n') n = _FmtEng(tmp, argv[k](F64), width, dec, unit, pick, aux, zero && !left);
      else if (c == 'd') n = _FmtNum(tmp, argv[k], 10, 1, 0);
      else if (c == 'u') n = _FmtNum(tmp, argv[k], 10, 0, 0);
      else if (c == 'x') n = _FmtNum(tmp, argv[k], 16, 0, 0);
      else if (c == 'p' || c == 'P') {
        // As in TempleOS, a width with `t` shortens the name and keeps the offset.
        max = 400;
        if (trunc && width) { max = width; if (!comma && width > 7) max -= 7; }
        if (_fmt_fun) n = (*_fmt_fun)(tmp, argv[k], comma, max);
        if (!n && comma) { tmp[0] = '.'; n = 1; }
        else if (!n) n = _FmtNum(tmp, argv[k], 16, 0, 1);
      }
      else if (c == 'X') n = _FmtNum(tmp, argv[k], 16, 0, 1);
      else if (c == 'o') n = _FmtNum(tmp, argv[k], 8, 0, 0);
      else if (c == 'b' || c == 'B') n = _FmtNum(tmp, argv[k], 2, 0, 0);
      else if (c == 'c' || c == 'C') {
        j = argv[k];
        while (n < 8 && j & 0xFF) {
          i = j & 0xFF; j >>= 8;
          if (c == 'C' && i >= 'a' && i <= 'z') i -= 32;
          tmp[n] = i; n++;
        }
        if (unit) rep = aux;
      }
      else if (c == 'f' || c == 'e' || c == 'g') n = _FmtFlt(tmp, argv[k](F64), c, width, dec, zero && !left);
      else if (c == 'D' || c == 'T') n = _FmtDate(tmp, argv[k], c == 'T');
      else if (c == 'Q' || c == 'q') {
        n = _FmtQuote(0, argv[k], c == 'q', dollar, slash);
        own = MAlloc(n + 1); s = own;
        _FmtQuote(s, argv[k], c == 'q', dollar, slash);
      }
      else if (c == 's') { s = argv[k]; n = StrLen(s); }
      else if (c == 'F') {
        if (!_fmt_file) throw('StrPrint');
        own = (*_fmt_file)(argv[k], NULL, NULL); s = own; n = StrLen(s);
      }
      else if (c == 'S') { s = Define(argv[k]); n = StrLen(s); }
      else if (c == 'z' || c == 'Z') {
        if (c == 'z') s = LstSub(argv[k], argv[k + 1]); else s = DefineSub(argv[k], argv[k + 1]);
        k++;
        n = StrLen(s);
      }
      if (comma && n && !unit && (c == 'd' || c == 'u' || c == 'f' || c == 'x' || c == 'X' || c == 'b' || c == 'B')) {
        neg = 0; if (tmp[0] == '-') neg = 1;
        j = 0; if (neg) { tmp2[j] = '-'; j++; }
        if (c == 'd' || c == 'u' || c == 'f') max = 3; else max = 4;
        pad = 0; while (pad < n && tmp[pad] != '.') pad++;
        for (i = neg; i < n; i++) {
          if (i > neg && i < pad && (pad - i) % max == 0) { tmp2[j] = ','; j++; }
          tmp2[j] = tmp[i]; j++;
        }
        tmp2[j] = 0; s = tmp2; n = j;
      }
      if ((c == 'e' || c == 'g' || c == 'n' || unit && c == 'd') && !width) width = 12;
      if (trunc && width && n > width) {
        // Numbers keep their last characters, text its first.
        if (c != 's' && c != 'S' && c != 'F' && c != 'z' && c != 'Z' && c != 'Q' && c != 'q' && c != 'c' && c != 'C' && c != 'D' && c != 'T') {
          neg = *s == '-';
          s += n - width;
          if (neg) *s = '-';
        }
        n = width;
      }
      k++;
      for (; rep > 0; rep--) {
        pad = width - n;
        if (!left) while (pad > 0) { if (w) { if (zero) *dst = '0'; else *dst = ' '; } dst++; pad--; }
        if (w) MemCpy(dst, s, n);
        dst += n;
        if (left) while (pad > 0) { if (w) *dst = ' '; dst++; pad--; }
      }
      if (own) Free(own);
    }
  }
  if (w) *dst = 0;
  return dst;
}
