// Branches and comparisons can reuse ZF, but not after IMUL, LEA or a
// variable shift (whose count can be zero). Signed ordering also needs OF.
I64 Test(I64 x,I64 y,I64 k)
{
  I64 n=0;
  if (x+y) n+=1;
  if (x-y) n+=2;
  if ((x*y)==0) n+=4;
  if ((x<<k)!=0) n+=8;
  if ((x>>64)==0) n+=16;
  if ((x+1)<0) n+=32;
  if ((x-1)>0) n+=64;
  if ((x^y)==0) n+=128;
  if (x|y) n+=256;
  if ((-x)==0) n+=512;
  n+=((x-y)==0)*1024;
  return n;
}
I64 Count(I64 n)
{
  I64 k=0;
  do k+=n; while (--n);
  return k;
}
"%d %d %d %d %d %d\n",Test(0,0,0),Test(-1,1,64),Test(1,1,0),
  Test(0x7FFFFFFFFFFFFFFF,1,1),Test(0x8000000000000000,-1,1),Count(100);

I64 hits=0;
I64 Touch(I64 n) { hits++; return n; }
I64 Identities(I64 n)
{
  I64 a=(Touch(n)*0)+(Touch(n)&0)+(Touch(n)%1)+(Touch(n)|-1);
  I64 b=(n+0)+(n-0)+(n*1)+(n/1)+(n<<64)+(n>>128)+(n&-1);
  return a+b+(0x100000000/8)+(0x100000000%7);
}
"%d\n",Identities(19);
"%d\n",hits;
