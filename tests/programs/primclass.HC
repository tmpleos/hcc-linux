I64 class Pt { I32 lo; I32 hi; };
Pt Make(I64 v) { return v; }
I64 Get(Pt p) { return p.hi * 1000 + p.lo; }
Pt a = 0;
a.lo = 7; a.hi = 3;
Pt b = Make(0x200000005);
"%d %d\n", b.lo, b.hi;
"%d\n", Get(a);
"%d\n", Get(0x100000002);
"%d\n", a - b > 0;
a += 1;
"%d\n", a.lo;
a = 0x600000001;
"%d %d\n", a.lo, a.hi;
