I64 Next()
{
  static I64 n = 10, m;
  n++; m += 2;
  return n * 100 + m;
}
"%d %d %d\n", Next(), Next(), Next();
