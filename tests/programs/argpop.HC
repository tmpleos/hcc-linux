// argpop / noargpop decide who pops a call's arguments (TempleOS Ff_ARGPOP, Ff_NOARGPOP).
noargpop I64 Sum3(I64 a,I64 b,I64 c) { return a+b+c; }
argpop I64 SumAll(I64 k,...)
{
  I64 i,res=k;
  for (i=0;i<argc;i++)
    res+=argv[i];
  return res;
}
I64 Plain(I64 k,...) { return k+argc; }
I64 (*fp)(I64 k,...)=&SumAll;
I64 a=5,i;
for (i=0;i<1000;i++)
  a+=Sum3(i,1,-1)-SumAll(i,1,2,-3)+Plain(1,2)-2+fp(1,2)-3;
"%d %d %d\n",a,SumAll(1)+Sum3(1,2,3)*SumAll(1,2,3,4,5,6,7,8),Plain(0,1,2,3);
