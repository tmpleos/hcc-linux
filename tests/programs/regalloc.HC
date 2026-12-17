// Functions the register-allocating IR compiles: spills, values kept across calls, fixed-register
// operations (division, shifts), narrow types, and operands that share a register with the result.
I64 g = 5;
U8 bytes[8];
I64 Id(I64 x) { return x; }
I64 Twelve(I64 a, I64 b, I64 c, I64 d, I64 e, I64 f, I64 h, I64 i, I64 j, I64 k, I64 l, I64 m)
{
  // More live values than registers, and calls in between: some must live on the stack.
  I64 s = a + b * 2 + c * 3;
  I64 t = Id(d) + e;
  I64 u = f * h - i;
  I64 v = Id(j + k) * l;
  return s + t + u + v + m + a + b + c + d + e + f + h + i + j + k + l;
}
I64 Aliases(I64 x, I64 y)
{
  x = y - x;
  y = x - y;
  x = x * 3 - (x = 2);
  return x * 1000 + y;
}
I64 Divs(I64 a, I64 b)
{
  U64 ua = a;
  return a / b * 100000 + a % b * 1000 + (ua >> 1) % 7 + (a << 3) / (b + 1) + (a >> 2);
}
I64 Shifts(I64 n, I64 c)
{
  I64 r = n << c;
  r += n >> c;
  c = c << c;
  return r + c;
}
I64 Narrow(I64 v)
{
  I8 a = v;
  U8 b = v;
  I16 c = v * 300;
  U16 d = v * 300;
  I32 e = v * 70000000;
  U32 f = v * 70000000;
  return a * 1 + b * 2 + c * 3 + d * 4 + e * 5 + f * 6;
}
I64 Mem(U8 *p, I64 n)
{
  I64 i, s = 0;
  for (i = 0; i < n; i++) {
    p[i] = i * 37;
    s += p[i];
    if (i == 5) continue;
    if (s > 1000) break;
  }
  p[7] += 3;
  p(I32 *)[0] = -2;
  p(I16 *)[2] = 40000;
  return s * 1000 + p[7] + p(I32 *)[0] + p(U16 *)[2];
}
I64 LocalArray(I64 n)
{
  I64 values[4];
  values[0] = n;
  values[1] = values[0] + 2;
  values[2] = values[1] * 3;
  values[3] = values[2] - values[0];
  return values[0] + values[1] + values[2] + values[3];
}
I64 Logic(I64 a, I64 b, I64 c)
{
  I64 r = (a && b) + (a || c) * 2 + (!a) * 4 + (a ^^ b) * 8 + (a < b) * 16 + (b >= c) * 32;
  if (a && (b || c) && !(a == b)) r += 100;
  while (a-- > 0 && r < 1000) r += b;
  do { r++; } while (r % 5);
  return r;
}
I64 Glob(I64 n)
{
  I64 i;
  for (i = 0; i < n; i++) g += i;
  g = g * 2;
  return g++ + ++g + (g += 10);
}
I64 Fact(I64 n) { if (n <= 1) return 1; return n * Fact(n - 1); }
I64 Collatz(I64 n)
{
  I64 steps = 0;
  while (n != 1) {
    if (n & 1) n = 3 * n + 1; else n = n / 2;
    steps++;
  }
  return steps;
}
I64 Big(I64 x) { return x * 0x123456789AB + 0x7FFFFFFFFFFF - (x ^ -3); }
"%d\n", Twelve(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12);
"%d %d\n", Aliases(7, 3), Aliases(-4, 9);
"%d %d\n", Divs(1000, 7), Divs(-1000, 7);
"%d %d %d\n", Shifts(5, 3), Shifts(-64, 2), Shifts(1, 62);
"%d %d\n", Narrow(3), Narrow(-1000);
"%d\n", Mem(bytes, 8);
"%d\n", LocalArray(5);
"%d %d %d\n", Logic(1, 2, 0), Logic(0, 0, 3), Logic(4, 4, 4);
"%d %d\n", Glob(10), g;
"%d %d\n", Fact(15), Collatz(97);
"%d\n", Big(12345);
// Printing from a function the IR compiles: live values must survive the runtime.
I64 Printing(I64 n)
{
  I64 i, a = n * 3, b = n + 7, c = n - 2;
  U8 *s = "str";
  for (i = 0; i < 3; i++) {
    "i=%d a=%d b=%x c=%d %s %c|%5d|%-5d|%05d\n", i, a, b, c, s, 'A' + i, a, b, c;
    a += i;
    "%d%d", Id(a), a++;
  }
  "\n";
  return a + b + c;
}
"%d\n", Printing(4);
