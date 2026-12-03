class P { I64 a; I32 b; };
P p = 0;
"%d %d\n", p.a, p.b;
p.a = 5;
P q = p;
"%d\n", q.a;
