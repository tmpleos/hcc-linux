/* array initializers */
I64 g[3];
U0 Main()
{
  I64 a[3] = {1, 2, 3};
  I64 b[5] = {10, 20};
  U8 c[] = {65, 66, 67, 0};
  I32 d[2] = {-1, 300,};
  I64 i;
  I64 sum = 0;
  for (i = 0; i < 3; i++) sum += a[i];
  "sum=%d\n", sum;
  "b=%d %d %d %d %d\n", b[0], b[1], b[2], b[3], b[4];
  "c=%s %d\n", c, c[2];
  "d=%d %d\n", d[0], d[1];
  g[1] = a[2] + 4;
  "g=%d\n", g[1];
}
Main;
