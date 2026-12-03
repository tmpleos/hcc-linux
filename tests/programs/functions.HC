/* functions, recursion, locals, scoping, break/continue */
I64 Add(I64 a, I64 b) { return a + b; }

I64 Fib(I64 n) {
  if (n < 2) return n;
  return Fib(n - 1) + Fib(n - 2);
}

I64 Fact(I64 n) {
  I64 r = 1;
  while (n > 1) { r = r * n; n = n - 1; }   /* parameters are assignable locals */
  return r;
}

I64 Gcd(I64 a, I64 b) {
  while (b != 0) { I64 t = a % b; a = b; b = t; }
  return a;
}

I64 Sum6(I64 a, I64 b, I64 c, I64 d, I64 e, I64 f) {
  return a + 10 * b + 100 * c + 1000 * d + 10000 * e + 100000 * f;
}

I64 counter;
U0 Bump(I64 by) {
  counter = counter + by;
  if (by == 0) return;
  "bumped by %d\n", by;
}

I64 Sub(I64 a, I64 b) { return a - b; }

I64 NoReturn() { }

I64 Shadow(I64 x) {
  { I64 x = 99; x = x + 1; }
  return x;
}

"add: %d\n", Add(2, 3);
"nested: %d\n", Add(Add(1, 2), Add(3, Add(4, 5)));
"arg order: %d\n", Sub(10, 3);
"fib:";
for (I64 i = 0; i < 10; i = i + 1) " %d", Fib(i);
"\n";
"fact: %d %d\n", Fact(5), Fact(20);
"gcd: %d\n", Gcd(1071, 462);
"sum6: %d\n", Sum6(1, 2, 3, 4, 5, 6);
Bump(3); Bump(0); Bump(4);
"counter: %d\n", counter;
"noreturn: %d\n", NoReturn();
"shadow: %d\n", Shadow(7);
"in expr: %d\n", 2 * Fib(10) - Add(1, 1) * 3;

/* sibling scopes may reuse a name; an inner scope may shadow an outer one */
I64 v = 1;
{ I64 v = 2; "inner v = %d\n", v; }
"outer v = %d\n", v;

/* break / continue, including continue in a for loop (the step must still run) */
for (I64 i = 0; i < 10; i = i + 1) {
  if (i % 2 == 0) continue;
  if (i > 7) break;
  "%d ", i;
}
"\n";
I64 n = 0;
while (1) { n = n + 1; if (n == 5) break; }
"n = %d\n", n;
for (I64 i = 0; i < 3; i = i + 1)
  for (I64 j = 0; j < 3; j = j + 1) {
    if (j == 2) break;
    "(%d,%d)", i, j;
  }
"\n";
