/* A float literal may omit the integer part (WinMgr.HC `>.25`) */
class CP { F64 x; };
U0 Main()
{
  F64 t = .5, u;
  CP p;
  p.x = .75;
  u = t+.25;
  "%f %f %f %f\n", t, u, p.x, .5e2;
  if (u>.25) "gt\n";
  "%d\n", sizeof(CP);
}
Main;
