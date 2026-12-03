/* F64: literals, arithmetic, comparisons, conversions, %f */
F64 Half(F64 x) { return x / 2; }
F64 Avg(F64 a, F64 b = 10) { return (a + b) / 2; }
I64 Sign(F64 x) { if (x < 0.0) return -1; if (x) return 1; return 0; }

U0 Main()
{
  F64 a = 1.5, b = 2, c;
  I64 i = 7;
  F64 arr[3] = {1, 2.25, -0.5};
  F64 *p = &arr[1];
  c = a * b + i;
  "%f %f %f\n", a, b, c;
  "%.2f %.0f %8.3f|%-8.1f|%08.2f\n", 3.14159, 2.5, -1.0 / 3, 9.96, -3.14159;
  "%d %d\n", c, -2.9;
  "%f %f\n", Half(5), Avg(3);
  i = 2.99;
  i += 1.5;
  "%d\n", i;
  a += 1;
  a *= 3;
  a -= 0.25;
  a /= 2;
  "%f\n", a;
  "%f %f %f\n", arr[0], *p, arr[2] * 4;
  "%d %d %d %d %d %d\n", 1.0 < 2, 2.0 <= 1, 1 == 1.0, 0.5 != 0.5, 3 > 2.5, 1.0 >= 1;
  "%d %d %d\n", Sign(-3), Sign(0.0), Sign(8.5);
  "%d %d\n", !0.0, !0.1;
  "%d %d\n", 0.0 && 1, 2.0 || 0;
  "%f %f\n", 1e3, 2.5e-3;
  "%f\n", 0.9999996;
  "%f %f\n", 123456789.125, 4294967296.5;
  I64 n = 0;
  for (F64 x = 0; x < 1; x += 0.25) n++;
  "%d\n", n;
  F64 zero = 0, inf = 1 / zero, nan = zero / zero;
  "%f %f %f %f\n", inf, -inf, nan, 1e30;
  "%d\n", nan == nan;
}
Main;
