/* A U0 call as a whole comma operand: its value is discarded (DocNew.HC DocInsDoc) */
I64 g;
U0 Bump(I64 n) { g+=n; }
I64 Lock() { return 7; }

U0 Main()
{
  I64 x;
  x=Lock(),
	Bump(5);
  "%d %d\n", x, g;
  x++, Bump(Lock()), Bump(1);
  "%d %d\n", x, g;
}
Main;
