// Kernel/Mem: TempleOS's own MAlloc/Free (MAllocFree.HC asm), its page allocator (MemPag.HC) and
// BlkPool, over the heap include/LinuxBoot.HC maps.
U8 *a,*b,*c,*big,*big2,*al;
I64 i,ok;
CHeapCtrl *hc=Fs->data_heap;

a=MAlloc(10);
"size=%d heap=%d task=%d\n",MSize(a),MHeapCtrl(a)==hc,hc->mem_task==Fs;
//A freed small chunk goes in heap_hash by size; the next MAlloc of that size gets it back.
Free(a);
b=MAlloc(10);
"reused=%d\n",a==b;
c=MAlloc(16);
"distinct=%d\n",c!=b;

//CAlloc zeroes, even over a reused chunk.
MemSet(c,0xAA,16);
Free(c);
c=CAlloc(16);
ok=TRUE;
for (i=0;i<16;i++)
  if (c[i]) ok=FALSE;
"zeroed=%d\n",ok;

//Big allocs (>= MEM_HEAP_HASH_SIZE) get their own pages from MemPagTaskAlloc and go back to
//the BlkPool on Free, which hands the same pages out again.
big=MAlloc(100000);
MemSet(big,7,100000);
"big=%d last=%d\n",MSize(big)>=100000,big[99999];
Free(big);
big2=MAlloc(100000);
"big reused=%d\n",big==big2;
Free(big2);

//Aligned allocs keep a negative offset before the result; MSize and Free follow it.
al=MAllocAligned(100,256);
"aligned=%d size=%d\n",al(I64)&255,MSize(al);
Free(al);

//used_u8s goes back to where it was after an alloc and a free.
i=hc->used_u8s;
Free(MAlloc(3000));
"used same=%d\n",hc->used_u8s==i;

//Many allocs of different sizes, then free them all.
U8 *ptrs[500];
for (i=0;i<500;i++) {
  ptrs[i]=MAlloc(i*7+1);
  MemSet(ptrs[i],i&255,i*7+1);
}
ok=TRUE;
for (i=0;i<500;i++)
  if (ptrs[i][i*7]!=i&255 || MSize(ptrs[i])<i*7+1) ok=FALSE;
for (i=0;i<500;i++)
  Free(ptrs[i]);
"stress=%d\n",ok;

"%s\n",StrNew("TempleOS heap");
Free(NULL);

//Out of memory: _MALLOC throws 'OutMem'.
try {
  MAlloc(1<<40);
  "no throw\n";
} catch {
  Fs->catch_except=TRUE;
  "caught %c%c%c%c%c%c\n",Fs->except_ch.u8[0],Fs->except_ch.u8[1],Fs->except_ch.u8[2],
	Fs->except_ch.u8[3],Fs->except_ch.u8[4],Fs->except_ch.u8[5];
}
