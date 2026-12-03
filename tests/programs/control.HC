/* comparisons, logic, if/else, while, for, blocks */
"cmp: %d%d%d%d%d%d\n", 1 == 1, 1 != 1, 1 < 2, 2 <= 1, 3 > 2, -1 >= 0;
"logic: %d %d %d %d\n", !0, !5, 2 && 3, 0 || 0;
"signed: %d\n", -5 < 3;

I64 n = 7;
if (n % 2 == 0)
  "even\n";
else if (n > 5)
  "odd and big\n";
else
  "odd and small\n";

I64 i = 1;
I64 sum = 0;
while (i <= 10) {
  sum = sum + i;
  i = i + 1;
}
"sum 1..10 = %d\n", sum;

for (I64 j = 0; j < 3; j = j + 1)
  "j=%d ", j;
"\n";

/* short-circuit: the division by zero must not run */
I64 zero = 0;
if (zero != 0 && 10 / zero > 1) "bad\n"; else "and ok\n";
if (1 || 10 / zero > 1) "or ok\n";

/* fizzbuzz-ish nested loops with a declaration inside a loop */
for (I64 a = 1; a <= 15; a = a + 1) {
  I64 printed;
  if (a % 3 == 0) { "Fizz"; printed = 1; }
  if (a % 5 == 0) { "Buzz"; printed = 1; }
  if (!printed) "%d", a;
  "\n";
}

/* factorial and a loop-free-condition for */
I64 f = 1;
for (I64 k = 2; k <= 20; k = k + 1) f = f * k;
"20! = %d\n", f;
