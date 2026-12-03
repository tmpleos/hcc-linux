/* several declarators in one declaration */
I64 ga = 1, gb;
U0 Main()
{
  I64 i, sum = 5, k = sum + 1;
  I64 a[2] = {7, 8}, n = 3;
  U8 c = 200, d;
  for (i = 0; i < 3; i++) sum += i;
  "%d %d %d\n", sum, k, n;
  "%d %d\n", a[0], a[1];
  "%d %d %d %d\n", c, d, ga, gb;
}
Main;
