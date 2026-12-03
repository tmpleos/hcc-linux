I64 reg i=3;
U8 reg *p="ab";
I64 noreg R12 k=4;
U0 F(I64 reg a)
{
  I64 reg R13 j=a+1;
  "%d\n",j;
}
F(i);
"%d %c %d\n",i,*p,k;
class CR { I8 reg,pad; };
CR cr;
cr.reg=5;cr.pad=6;
"%d %d\n",cr.reg,cr.pad;
