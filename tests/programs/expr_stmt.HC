// Any expression is a statement, also one that starts with a call.
class C { I64 a; U8 *s; };
C g;
C *Get() { "get "; return &g; }
I64 One() { "one "; return 1; }
I64 *Cell() { static I64 v; return &v; }
Get()->a = 5;
Get()->a++;
Get()->a += One;
"%d\n", g.a;
Cell()[0] = 4;
*Cell() *= 3;
"%d\n", *Cell();
-One();
One() + One();
!One() && One();
One() && One(), One();
(One());
"\n";
I64 i, n = 0;
for (i = 0; i < 3; Get()->a--, i++) n += i;
"%d %d\n", n, g.a;
