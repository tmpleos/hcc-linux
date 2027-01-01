I64 Fill()
{
  U16 a[19];
  U32 b[19];
  I64 c[19],v=0xFEDCBA9876543210,i,bad=0;
  MemSetU16(a,0,19);
  MemSetU32(b,0,19);
  MemSetI64(c,0,19);
  bad+=MemSetU16(a+1,v,17)!=a+1;
  bad+=MemSetU32(b+1,v,17)!=b+1;
  bad+=MemSetI64(c+1,v,17)!=c+1;
  bad+=MemSetU16(a,9,-1)!=a;
  bad+=MemSetU32(b,9,0)!=b;
  bad+=MemSetI64(c,9,-8)!=c;
  bad+=a[0]|b[0]|c[0]|a[18]|b[18]|c[18];
  for (i=1;i<=17;i++) {
    bad+=a[i]!=0x3210;
    bad+=b[i]!=0x76543210;
    bad+=c[i]!=v;
  }
  return bad;
}
"fill errors %d\n",Fill();
