U0 Hndlr(I64 *) { "h\n"; }
I64 Add(I64 a, I64) { return a + 1; }
I64 x;
Hndlr(&x);
"%d\n", Add(4, 9);
