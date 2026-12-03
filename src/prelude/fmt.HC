I64 _FmtNum(U8 *d, I64 v, I64 base, I64 sgn, I64 up)
{
  U8 t[72];
  I64 n = 0, len = 0, r;
  if (sgn && v < 0) { d[len] = '-'; len++; v = -v; }
  if (!v) { t[n] = '0'; n++; }
  while (v) {
    r = v % base;
    if (r < 10) t[n] = '0' + r;
    else if (up) t[n] = 'A' + r - 10;
    else t[n] = 'a' + r - 10;
    n++;
    v = v / base;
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
U8 *_Fmt(U8 *dst, U8 *fmt, I64 argc, I64 *argv)
{
  U8 tmp[480], tmp2[100];
  U8 *s;
  I64 k = 0, left, zero, width, c, n, pad, idx, comma, i, j, neg, dec;
  while (*fmt) {
    if (*fmt != '%') { *dst = *fmt; dst++; fmt++; }
    else if (fmt[1] == '%') { *dst = '%'; dst++; fmt += 2; }
    else {
      fmt++;
      left = 0; zero = 0; width = 0; comma = 0; dec = -1;
      while (*fmt == '-' || *fmt == '0' || *fmt == ',') {
        if (*fmt == '-') left = 1; else if (*fmt == ',') comma = 1; else zero = 1;
        fmt++;
      }
      while (*fmt >= '0' && *fmt <= '9') { width = width * 10 + *fmt - '0'; fmt++; }
      if (*fmt == '.') {
        fmt++; dec = 0;
        while (*fmt >= '0' && *fmt <= '9') { dec = dec * 10 + *fmt - '0'; fmt++; }
      }
      while (*fmt == ',') { comma = 1; fmt++; }
      c = *fmt;
      if (c) fmt++;
      s = tmp; n = 0;
      if (c == 'd') n = _FmtNum(tmp, argv[k], 10, 1, 0);
      else if (c == 'u') n = _FmtNum(tmp, argv[k], 10, 0, 0);
      else if (c == 'x') n = _FmtNum(tmp, argv[k], 16, 0, 0);
      else if (c == 'X') n = _FmtNum(tmp, argv[k], 16, 0, 1);
      else if (c == 'o') n = _FmtNum(tmp, argv[k], 8, 0, 0);
      else if (c == 'b') n = _FmtNum(tmp, argv[k], 2, 0, 0);
      else if (c == 'p') n = _FmtNum(tmp, argv[k], 16, 0, 0);
      else if (c == 'c') { tmp[0] = argv[k]; tmp[1] = 0; n = 1; }
      else if (c == 'f' || c == 'e' || c == 'g') n = _FmtFlt(tmp, argv[k](F64), c, width, dec, zero && !left);
      else if (c == 's') { s = argv[k]; n = StrLen(s); }
      else if (c == 'z') {
        s = argv[k + 1]; idx = argv[k]; k++;
        while (idx > 0 && *s) { while (*s) s++; s++; idx--; }
        n = StrLen(s);
      }
      if (comma && (c == 'd' || c == 'u')) {
        neg = 0; if (tmp[0] == '-') neg = 1;
        j = 0; if (neg) { tmp2[j] = '-'; j++; }
        for (i = neg; i < n; i++) {
          if (i > neg && (n - i) % 3 == 0) { tmp2[j] = ','; j++; }
          tmp2[j] = tmp[i]; j++;
        }
        tmp2[j] = 0; s = tmp2; n = j;
      }
      if ((c == 'e' || c == 'g') && !width) width = 12;
      k++;
      pad = width - n;
      if (!left) while (pad > 0) { if (zero) *dst = '0'; else *dst = ' '; dst++; pad--; }
      while (n > 0) { *dst = *s; dst++; s++; n--; }
      if (left) while (pad > 0) { *dst = ' '; dst++; pad--; }
    }
  }
  *dst = 0;
  return dst;
}
