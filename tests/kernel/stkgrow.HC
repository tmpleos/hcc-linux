// CallStkGrow (argpop, ...): the callee pops all its arguments, the caller pops none.
// After ::/Demo/StkGrow.HC.
I64 Recurse(I64 n)
{
  if (n)
    return 1+CallStkGrow(0x800,0x4000,&Recurse,n-1);
  else
    return 0;
}

I64 Recurse2(I64 n)
{
  if (n)
    return 1+Recurse2(n-1);
  else
    return 0;
}

I64 Recurse3(I64 n,I64 lo,I64 hi)
{
  if (lo<=n<hi)
    return 1+Recurse3(n-1,lo,hi);
  else if (n)
    return Recurse3(n-1,lo,hi);
  else
    return 0;
}

#define DEPTH	(64*1024)

noargpop I64 Sum3(I64 a,I64 b,I64 c)
{//The caller pops.
  return a+b+c;
}

argpop I64 SumAll(I64 k,...)
{//The callee pops, extra arguments too.
  I64 i,res=k;
  for (i=0;i<argc;i++)
    res+=argv[i];
  return res;
}

I64 a=5,b=7,i,rsp=GetRSP;
"%X:%X\n",DEPTH,Recurse(500);
"%X:%X\n",DEPTH,CallStkGrow(DEPTH*64+0x800,DEPTH*64+0x800,&Recurse2,DEPTH);
"%X:%X\n",DEPTH,CallStkGrow(DEPTH*64+0x800,DEPTH*64+0x800,
	&Recurse3,DEPTH,1000,2000);
"%d\n",a+CallStkGrow(0x800,0x1000,&Recurse3,10,3,6)*b;
for (i=0;i<1000;i++)
  a+=Sum3(i,1,-1)-SumAll(i,1,2,-3);
"%d %d %d\n",a,b,SumAll(1)+Sum3(1,2,3)*SumAll(1,2,3,4,5,6,7,8);
"rsp kept:%d\n",GetRSP==rsp;
// KDbg.HC's UnusedStk, on Adam's stack (the process's).
"unused:%d\n",0x100000<UnusedStk<0x800000;
