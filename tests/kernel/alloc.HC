// Kernel/Mem/MAllocFree.HC: Adam heap, identical copies and aligned allocation.
U8 *a=AMAlloc(40),*z=ACAlloc(40),*s=AStrNew("adam"),*c;
"Adam heap: %d %d %d\n",a(CMemUsed *)!=NULL,MSize(a)>=40,MSize(z)>=40;
I64 i,sum=0;
for (i=0;i<40;i++) sum+=z[i];
"Zeroed: %d\nAStrNew: %s\n",sum,s;
c=MAllocIdent(s);
"Ident: %s %d %d\n",c,c!=s,MSize(c)==MSize(s);
Free(c);
c=AMAllocIdent(s);
"Adam ident: %s %d\n",c,c!=s;
"NULL ident: %d\n",MAllocIdent(NULL)==NULL;
Free(c);Free(a);Free(z);Free(s);

c=CAllocAligned(100,64);
"Aligned: %d %d\n",c&63,c[0]+c[99];
Free(c);
c=CAllocAligned(16,256,,8);
"Misaligned: %d\n",c&255;
Free(c);
