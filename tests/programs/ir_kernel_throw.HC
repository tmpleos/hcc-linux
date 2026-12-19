U0 SysTry(U8 *catch_start, U8 *untry_start) {}
U0 SysUntry() {}
U0 throw(I64 ch = 0, Bool no_log = FALSE)
{
  "%d %d\n", ch, no_log;
}

U0 Raise(I64 ch) { throw(ch); }
U0 RaiseBare() { throw; }
Raise(7);
RaiseBare;
