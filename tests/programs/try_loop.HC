// What a handler reads, and what a loop around it needs again, stays live throughout the `try`.
I64 Direct(I64 a, I8 b)
{
  I64 i = 3, n = 0;
  while (i--) {
    try { if (a) throw(1); }
    catch { "%d ", b; n += b; }
  }
  return n;
}
U0 Thrower(I64 i) { if (i & 1) throw(i); }
I64 Called(I64 a, I64 b)
{
  I64 i, n = 0, last = 100;
  for (i = 0; i < 6; i++) {
    try {
      last = a + i;
      Thrower(i);
      last = b;
      n += 1000;
    } catch { n += last + Fs->except_ch; }
  }
  return n;
}
I64 Nested(I64 a)
{
  I64 i, n = 0;
  for (i = 0; i < 4; i++) {
    try {
      try { Thrower(i); n++; }
      catch { n += a; if (i == 3) throw(50); }
    } catch { n += a * Fs->except_ch; }
  }
  return n;
}
"%d\n", Direct(1, 70000);
"%d\n", Called(7, 9);
"%d\n", Nested(10);
