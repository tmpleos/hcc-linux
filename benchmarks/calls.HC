I64 Add(I64 a,I64 b) { return a+b; }
I64 Step(I64 x) { return x*5+1; }

I64 Run(I64 n)
{
  I64 j,s=0;
  for (j=0;j<n;j++) s=Add(Step(s),j);
  return s;
}
"%d\n",Run(80000000);
