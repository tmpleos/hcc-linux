I64 a[8]={7,11,13,17,19,23,29,31};
I64 b[8]={1,2,3,4,5,6,7,8};
I64 Dot(I64 *p,I64 *q)
{
  I64 i,s=0;
  for (i=0;i<8;i++) s+=p[i]*q[i];
  return s;
}
I64 Alias(I64 *p,I64 *q) { I64 n=*p; *q=9; return n-*p; }
I64 Last(I64 *p,I64 i,I64 x) { return x-p[i]; }
I64 Narrow(U8 *p,I8 *q,U16 *r,I16 *s)
{
  I64 n=0;
  if (*p) n++;
  if (*p==255) n+=2;
  if (*p==-1) n+=4;
  if (*q==-1) n+=8;
  if (*q==255) n+=16;
  if (*r==65535) n+=32;
  if (*r!=-1) n+=64;
  if (*s==-1) n+=128;
  if (*s==65535) n+=256;
  return n;
}
I64 Spill(I64 *p,I64 i,I64 x,I64 y,I64 z,I64 k,I64 m,I64 n,I64 o,I64 w)
{
  I64 v=x+p[i];
  return v+(y-p[i+1])+(z*p[i+2])+(k&p[i+3])+(m^p[i+4])+(n|p[i+5])+o+w;
}
I64 v=-1;
"%d %d %d\n",Dot(a,b),Last(a,3,50),Narrow(&v,&v,&v,&v);
"%d %d\n",Spill(a,1,1,2,3,4,5,6,7,8),Spill(b,0,9,10,11,12,13,14,15,16);
"%d\n",Alias(a,a);
