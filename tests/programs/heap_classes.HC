// Exercise both sides of each allocation size class including the mmap cutoff.
I64 HeapClasses()
{
  I64 n,k,i,size,bad=0;
  U8 *p,*q;
  bad+=MAlloc(-1)!=NULL;
  p=MAlloc(0);
  bad+=!p;
  bad+=MSize(p)!=0;
  Free(p);
  for (n=32;n<=65536;n<<=1) {
    for (k=-1;k<=1;k++) {
      size=n-16+k;
      p=MAlloc(size);
      bad+=MSize(p)!=size;
      MemSet(p,77,size);
      Free(p);
      q=MAlloc(size);
      bad+=MSize(q)!=size;
      if (size<=65520) bad+=p!=q;
      for (i=0;i<size;i++) bad+=q[i]!=0;
      Free(q);
    }
  }
  return bad;
}
"heap errors %d\n",HeapClasses();
