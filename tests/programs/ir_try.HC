I64 LocalThrow(I64 x)
{
  try {
    if (x) throw(42);
    return 1;
  } catch {
    return 7;
  }
}
I64 CalledThrow(I64 x) { throw(x); return 0; }
I64 CatchCall(I64 x)
{
  I64 n = 1;
  try { n = 3; CalledThrow(x); n = 99; }
  catch { n += except_ch; }
  return n;
}
I64 Rethrow(I64 x)
{
  I64 n = 0;
  try {
    try { CalledThrow(x); }
    catch { n = except_ch; throw; }
  } catch { n += except_ch; }
  return n;
}
I64 ReturnTry(I64 x)
{
  try { if (x) return 7; }
  catch { return 9; }
  return 3;
}
I64 BreakTry(I64 stop)
{
  I64 i = 0;
  while (i < 4) {
    try { i++; if (i == stop) break; }
    catch { i += 100; }
  }
  return i;
}
I64 ContinueTry()
{
  I64 i = 0;
  for (; i < 3; i++) {
    try { if (i < 2) continue; }
    catch { i += 100; }
  }
  return i;
}
"%d %d\n", LocalThrow(0), LocalThrow(1);
"%d %d\n", CatchCall(0), CatchCall(42);
"%d\n", Rethrow(6);
"%d %d %d\n", ReturnTry(1), ReturnTry(0), BreakTry(2);
"%d\n", ContinueTry();
