U8 a[8193],b[8193];
I64 Run(I64 n)
{
  I64 j,s=0;
  for (j=0;j<n;j++) s+=StrCmp(a+(j&15),b)+StrNCmp(a,b+(j&7),8192);
  return s;
}
MemSet(a,65,8192); MemSet(b,65,8192);
"%d\n",Run(50000);
