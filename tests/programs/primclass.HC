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
// As a whole value in bit operations, unary operators and conditions.
a = 6;
"%d %d %d %d\n", a & 3, a | 1, a ^ 2, a << 1;
"%d %d %d\n", -a, ~a, !a;
a = 0;
if (a) "set\n"; else "clear\n";
// String literals are writable.
U8 *w = "red";
*w = 'b';
"%s\n", w;
