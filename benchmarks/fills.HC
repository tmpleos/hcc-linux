U16 a[4096];
U32 b[4096];
I64 c[4096];

I64 Fill(I64 n)
{
  I64 j,s=0;
  for (j=0;j<n;j++) {
    MemSetU16(a,j,4096);
    MemSetU32(b,j,4096);
    MemSetI64(c,j,4096);
    s+=a[123]+b[345]+c[999];
  }
  return s;
}
"%d\n",Fill(50000);
