// Kernel/KMathB.HC: clamping, rounding to multiples, powers of ten and the seeded generator.
"clamp %.1f %.1f %.1f\n", Clamp(-5, 0, 10), Clamp(5, 0, 10), Clamp(15, 0, 10);
"min/max %.1f %.1f\n", Min(2.5, -3), Max(2.5, -3);
"pow10 %.4f %.1f %.1f\n", Pow10I64(-3), Pow10I64(6), Pow10I64(-400);
"u64 %d %d %d %d\n", FloorU64(17, 5), CeilU64(17, 5), CeilU64(15, 5), RoundI64(-17, 5);
I64 i;
for (i = -11; i <= 11; i += 11 / 2)
  "%d:%d,%d ", i, FloorI64(i, 5), CeilI64(i, 5);
"\n";
Seed(12345);
for (i = 0; i < 3; i++) "%X ", RandU64;
"\n";
Seed(12345);
"%d %d %d %d\n", RandI16, RandU16, RandI32, RandU32;
Seed(12345);
F64 d = Rand;
"rand %.9f in range %d\n", d, 0 <= d < 1;
