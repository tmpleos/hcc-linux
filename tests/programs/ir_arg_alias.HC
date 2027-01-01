// Arguments are pushed last first. An earlier value must survive a later
// argument that writes through a pointer to the same local or parameter.
I64 Pair(I64 a, I64 b) { return a * 100 + b; }
I64 Write(I64 *p, I64 value) { *p = value; return 3; }

I64 LocalAliasArg()
{
  I64 x = 7;
  I64 result = Pair(Write(&x, 9), x);
  return result * 10 + x;
}
"%d\n", LocalAliasArg();

I64 ParamAliasArg(I64 x)
{
  I64 result = Pair(Write(&x, 8), x);
  return result * 10 + x;
}
"%d\n", ParamAliasArg(4);

I64 IndirectAliasArg()
{
  I64 x = 6;
  I64 (*pair)(I64, I64) = &Pair;
  I64 result = pair(Write(&x, 5), x);
  return result * 10 + x;
}
"%d\n", IndirectAliasArg();

I64 DirectWrites(I64 x)
{
  I64 y=4,(*p)(I64,I64)=&Pair;
  I64 a=Pair(x++,x);
  I64 b=p(y++,y);
  return a*10000+b*10+x+y;
}
"%d\n",DirectWrites(7);
