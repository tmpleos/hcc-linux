F64 Calc(I64 i)
{
  F64 a = i + 0.5;
  F64 b = a * 2.0;
  "%.2f\n", b;
  return b - 1.0;
}
I64 RoundTrip(I64 n) { F64 x = n + 0.75; return x * 2.0; }
"%.2f %d\n", Calc(3), RoundTrip(4);
