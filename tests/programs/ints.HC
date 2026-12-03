/* I64 variables, expressions, %d */
I64 x = 2 + 3;
"x = %d\n", x;
I64 y;
"y = %d\n", y;
y = x * 4 - 6 / 2;
"y = %d\n", y;
"prec: %d %d %d\n", 1 + 2 * 3, (1 + 2) * 3, 8 - 3 - 2;
"div: %d %d %d %d\n", 7 / 2, -7 / 2, 7 % 3, -7 % 3;
"neg: %d %d\n", -x, - -x;
"big: %d %d\n", 9223372036854775807, -9223372036854775807 - 1;
I64 z = x + y;
z = z * z;
"z = %d, 100%% sure\n", z;
"%d%d%d\n", 1, 2, 3;
