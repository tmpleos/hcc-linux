I64 tries = 0, untries = 0;
U0 SysTry(U8 *catch_start, U8 *untry_start) { tries++; }
U0 SysUntry() { untries++; }
U0 throw(I64 ch = 0, Bool no_log = FALSE)
{
  "%d %d\n", ch, no_log;
}

U0 Raise(I64 ch) { throw(ch); }
U0 RaiseBare() { throw; }
I64 NormalTry()
{
  I64 n = 1;
  try { n += 2; } catch { n = 99; }
  return n;
}
I64 ReturnTry()
{
  try { return 7; } catch { return 9; }
  return 0;
}
I64 BreakTry()
{
  I64 n = 0;
  while (n < 3) {
    try { n++; if (n == 2) break; }
    catch { n = 99; }
  }
  return n;
}
I64 GotoTry()
{
  try { goto done; } catch { return 9; }
done:
  return 6;
}
Raise(7);
RaiseBare;
I64 a = NormalTry(), b = ReturnTry(), c = BreakTry(), d = GotoTry();
"%d %d %d %d %d\n", a, b, c, d, tries == untries;
