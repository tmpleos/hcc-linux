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
U8 *_Fmt(U8 *dst, U8 *fmt, I64 argc, I64 *argv)
{
  U8 tmp[80], tmp2[100];
  U8 *s;
  I64 k = 0, left, zero, width, c, n, pad, idx, comma, i, j, neg;
  while (*fmt) {
    if (*fmt != '%') { *dst = *fmt; dst++; fmt++; }
    else if (fmt[1] == '%') { *dst = '%'; dst++; fmt += 2; }
    else {
      fmt++;
      left = 0; zero = 0; width = 0; comma = 0;
      while (*fmt == '-' || *fmt == '0' || *fmt == ',') {
        if (*fmt == '-') left = 1; else if (*fmt == ',') comma = 1; else zero = 1;
        fmt++;
      }
      while (*fmt >= '0' && *fmt <= '9') { width = width * 10 + *fmt - '0'; fmt++; }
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
