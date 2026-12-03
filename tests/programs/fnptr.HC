I64 Dbl(I64 x) { return x * 2; }
I64 Add(I64 a, I64 b) { return a + b; }
U0 Hi(I64 n) { "hi %d\n", n; }
I64 (*gf)(I64 x);
gf = &Dbl;
"%d\n", (*gf)(21);
"%d\n", gf(4);
I64 (*two)(I64 a, I64 b) = &Add;
"%d\n", two(3, 4) + Dbl(1);
U0 (*h)(I64 n) = &Hi;
h(5);
(*h)(6);
if (gf && !(two == 0)) "ok\n";
