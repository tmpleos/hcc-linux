// Calls through pointers to `...` functions push the argument count like direct calls;
// pointer calls to fixed-argument functions leave the stack balanced too.
I64 Sum(I64 base,...)
{
  I64 i,s=base;
  for (i=0;i<argc;i++) s+=argv[i];
  return s;
}
I64 Two(I64 a,I64 b) { return a-b; }
U0 Each(I64 (*f)(I64 base,...),I64 n)
{
  I64 i;
  for (i=0;i<n;i++)
    "%d ",f(i*100,i,i,i);
  "\n";
}
I64 (*vp)(I64 base,...)=&Sum;
I64 (*tp)(I64 a,I64 b)=&Two;
"%d %d %d\n",(*vp)(1),(*vp)(1,2,3),(*tp)(10,3);
Each(&Sum,3);
I64 k;
for (k=0;k<100000;k++) (*vp)(k,k);
"balanced: %d\n",(*tp)(Sum(5,5,5),(*vp)(1,1));
