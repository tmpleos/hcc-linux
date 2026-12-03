I64 Sum(I64 first, ...)
{
  I64 i, s = first;
  for (i = 0; i < argc; i++) s += argv[i];
  return s;
}
U0 Count(...) { "%d args\n", argc; }
"%d\n", Sum(1);
"%d\n", Sum(1, 2, 3, 4);
"%d\n", Sum(10, Sum(1, 2), 100) + 1;
Count;
Count(7, 8);
