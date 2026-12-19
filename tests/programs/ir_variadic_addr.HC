I64 SumAddr(I64 n, ...)
{
  I64 **p = &argv;
  I64 i, total = 0;
  for (i = 0; i < n; i++)
    total += (*p)[i];
  return total;
}
I64 SumAsm(I64 n, ...)
{
  I64 i, total = 0;
  I64 spot = 1;
  I64 reg RSI where = &spot;
  asm { MOV U64 [RSI], 0 }
  for (i = 0; i < n; i++)
    total += argv[i];
  return total + spot;
}
"%d %d\n", SumAddr(3, 10, 20, 30), SumAsm(2, 5, 6);
