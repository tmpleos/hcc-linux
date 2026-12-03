I64 Twice(I64 (*f)(I64 x), I64 v) { return f(f(v)); }
I64 Inc(I64 x) { return x + 1; }
"%d\n", Twice(&Inc, 5);
U0 Run(U0 (*h)(I64 a), I64 v) { h(v); }
U0 P(I64 a) { "p%d\n", a; }
Run(&P, 4);
