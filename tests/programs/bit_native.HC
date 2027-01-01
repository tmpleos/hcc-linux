I64 BitChecks()
{
  I64 i,j,bad=0;
  U8 a[40],*p;
  MemSet(a,0,40);
  bad+=Bsf(0)!=-1;
  bad+=Bsr(0)!=-1;
  for (i=0;i<64;i++) {
    bad+=Bsf(1<<i)!=i;
    bad+=Bsr(1<<i)!=i;
    bad+=Bsf((1<<i)|1)!=0;
    bad+=Bsr((1<<i)|1)!=i;
  }
  for (j=0;j<8;j++) {
    p=a+8+j;
    for (i=-64;i<128;i++) {
      bad+=LBts(p,i)!=0;
      bad+=Bt(p,i)!=1;
      bad+=LBtr(p,i)!=1;
      bad+=LBtc(p,i)!=0;
      bad+=LBEqu(p,i,FALSE)!=1;
      bad+=Bt(p,i)!=0;
    }
  }
  for (i=0;i<40;i++) bad+=a[i]!=0;
  return bad;
}
"bit errors %d\n",BitChecks();
"%X %X %X\n",EndianU16(0xEEDDABCD),EndianU32(0xFEDCBA98),EndianI64(0x80000000000000FF);
U64 quotient=0xFFFFFFFFFFFFFFFF,remainder;
remainder=ModU64(&quotient,10);
"%u %u\n",quotient,remainder;
