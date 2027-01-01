I64 Bits(I64 x,I64 mask)
{
  I64 n=0;
  if (x&255) n++;
  if (!(x&256)) n+=2;
  if ((x&-256)!=0) n+=4;
  if ((x&mask)==0) n+=8;
  if (x&0x7FFFFFFF) n+=16;
  if (x&0x100000000) n+=32;
  if ((x&=15)) n+=x*64;
  return n+x;
}
I64 k;
for (k=0;k<64;k++) " %d",Bits(1<<k,0xF00000000);
"\n%d %d\n",Bits(0,0),Bits(-1,-1);
