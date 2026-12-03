_extern SYM_XS U8 xs[(2+2)];
I64 class CD2
{
  I64 v;
};
I64 F(I64 a, CD2 d=7, I64 b=1)
{
  return a * 100 + d * 10 + b;
}
I64 i, j, s = 0;
for (i = 0, j = 10; i < 3; i++, j--)
  s += i * j;
"%d %d %d\n", F(1), F(1, 2), s;
xs[1] = 5;
"%d\n", xs[1];
