/* hex literals and statements starting with '(' */
"%d %d %d\n", 0xFF, 0x10 + 1, 0xFFFFFFFFFFFFFFFF;
I64 v = 5;
I64 *p = &v;
(*p)++;
(*p) += 10;
"%d\n", v;
class P { I64 x; };
P a;
P *q = &a;
(*q).x = 0x2A;
"%d\n", a.x;
