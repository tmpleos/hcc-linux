// RPN calculator core, shared by the program and the library.
// Eval throws on bad input.
F64 Eval(U8 *s)
{
  F64 st[64], v, scale;
  I64 n = 0, c, neg;
  while (*s) {
    c = *s;
    if (c == ' ' || c == '\t' || c == '\r' || c == '\n') {
      s++;
    } else if ((c >= '0' && c <= '9') || (c == '-' && s[1] >= '0' && s[1] <= '9')) {
      neg = c == '-';
      if (neg) s++;
      v = 0;
      while (*s >= '0' && *s <= '9')
        v = v * 10 + (*s++ - '0');
      if (*s == '.') {
        s++;
        scale = 0.1;
        while (*s >= '0' && *s <= '9') {
          v += (*s++ - '0') * scale;
          scale /= 10;
        }
      }
      if (n == 64) throw('Full');
      if (neg) v = -v;
      st[n++] = v;
    } else {
      if (c != '+' && c != '-' && c != '*' && c != '/') throw('BadChar');
      if (n < 2) throw('Few');
      v = st[--n];
      if (c == '+') st[n-1] += v;
      else if (c == '-') st[n-1] -= v;
      else if (c == '*') st[n-1] *= v;
      else {
        if (v == 0) throw('DivZero');
        st[n-1] /= v;
      }
      s++;
    }
  }
  if (n != 1) throw('Stack');
  return st[0];
}
