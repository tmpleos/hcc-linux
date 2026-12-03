// An operator with a U64 operand is unsigned: / % >> and the ordered comparisons.
U64 big=0x9000000000000000;
I64 sbig=0x9000000000000000;
U0 F(U64 b)
{
  "shr %X %X\n",b>>60,(b<<4)>>60;
  "div %X mod %X\n",b/16,b%7;
  "cmp %d %d %d %d\n",b>1,b>=1,b<1,b<=1;
}
F(big);
"signed shr %d div %d cmp %d\n",sbig>>60,sbig/0x1000000000000000,sbig>1;
"mixed %X %d\n",(sbig+big*0)>>60,1<big;
U64 u=big;
u>>=60;
"compound %X",u;
u=big; u/=2; " %X",u;
u=big; u%=10; " %d\n",u;
U64 a[1]={0x8000000000000000},*p=a;
"array %X ptr %X\n",a[0]>>63,*p>>63;
U64 Top() { return 0x8000000000000000; }
"return %X neg %X not %X\n",Top>>63,(-Top)>>63,(~a[0])>>60;
"chain %d\n",1<big<0xA000000000000000;
"narrow %d\n",big.i8[7]>>4;
