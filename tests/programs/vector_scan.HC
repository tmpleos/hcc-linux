// The second page is inaccessible. Even the last vector must stay in the first.
I64 Scan()
{
  U8 *p=Syscall(9,0,8192,3,34,-1,0),b[96];
  I64 i,j,k,bad=0;
  if (p(I64)<0) return -1;
  if (Syscall(10,p+4096,4096,0)) return -2;
  bad+=StrLen(NULL)!=0;
  bad+=MemCmp(NULL,NULL,-1)!=0;
  bad+=StrNCmp(NULL,NULL,-1)!=0;
  bad+=StrNCmp(NULL,NULL,0)!=0;
  bad+=LBts(p+4095,7)!=0;
  bad+=LBtr(p+4095,7)!=1;
  for (i=0;i<16;i++) {
    for (j=0;j<=64;j++) {
      MemSet(b,0,96);
      MemSet(b+i,255,j);
      bad+=StrLen(b+i)!=j;
      MemSet(p+4096-j,255,j);
      bad+=MemCmp(p+4096-j,b+i,j)!=0;
      bad+=StrNCmp(p+4096-j,b+i,j)!=0;
      bad+=StrNCmp(b+i,p+4096-j,j)!=0;
      for (k=0;k<j;k++) {
        b[i+k]=1;
        bad+=MemCmp(p+4096-j,b+i,j)!=1;
        bad+=MemCmp(b+i,p+4096-j,j)!=-1;
        bad+=StrNCmp(p+4096-j,b+i,j)!=254;
        bad+=StrNCmp(b+i,p+4096-j,j)!=-254;
        bad+=StrNCmp(b+i,p+4096-j,k)!=0;
        b[i+k]=255;
      }
    }
  }
  p[4095]=0;
  for (i=0;i<64;i++) {
    bad+=StrLen(p+4095-i)!=i;
    for (j=0;j<16;j++) {
      MemSet(b,255,96);
      b[j+i]=0;
      bad+=StrCmp(b+j,p+4095-i)!=0;
      bad+=StrCmp(p+4095-i,b+j)!=0;
      b[j+i]=128;
      bad+=StrCmp(b+j,p+4095-i)!=128;
      bad+=StrCmp(p+4095-i,b+j)!=-128;
    }
  }
  // Copy both to and from a string ending at the page boundary.
  for (i=0;i<64;i++) {
    for (j=0;j<16;j++) {
      MemSet(b,77,96);
      MemSet(p+4095-i,66,i);
      p[4095]=0;
      bad+=StrCpy(b+j,p+4095-i)!=b+j;
      bad+=b[j+i]!=0 || b[j+i+1]!=77;
      bad+=MemCmp(b+j,p+4095-i,i+1)!=0;
      MemSet(p+4095-i,1,i+1);
      bad+=StrCpy(p+4095-i,b+j)!=p+4095-i;
      bad+=MemCmp(b+j,p+4095-i,i+1)!=0;
    }
  }
  MemSet(b,88,96);
  b[64]=0;
  StrCpy(b,b+1);
  bad+=StrLen(b)!=63;
  StrCpy(b,b);
  bad+=StrLen(b)!=63;
  Syscall(11,p,8192);
  return bad;
}
"scan errors %d\n",Scan();
