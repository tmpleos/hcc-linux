/* `reg` hints on parameters: asm naming the register works on the parameter */
I64 Twice(I64 reg R13 n)
{
  ADD R13,R13
  return n;
}

I64 Sum(I64 reg RSI *p, I64 cnt, I64 reg R12 acc)
{
  I64 i;
  for (i=0; i<cnt; i++) {
    ADD R12,U64 [RSI]
    ADD RSI,8
  }
  return acc;
}

I64 a[4] = {1, 2, 3, 4};
"%d\n", Twice(21);
"%d\n", Sum(a, 4, 100);
