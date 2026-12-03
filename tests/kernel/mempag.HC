// Kernel/Mem/MemPag.HC: page allocation from a BlkPool, its free lists and task page links.
CBlkPool *bp=Fs->data_heap->bp;
I64 used=bp->used_u8s;
U0 Used(U8 *st)
{
  "%s used %d\n",st,(bp->used_u8s-used)>>MEM_PAG_BITS;
}
CMemBlk *a=MemPagAlloc(3,bp),*b,*c;
"pags %d\n",a->pags;
Used("alloc");
MemPagFree(a,bp);
"sig %d hashed %d\n",a->mb_signature==MBS_UNUSED_SIGNATURE_VAL,bp->free_pag_hash[3]==a;
Used("free");
b=MemPagAlloc(3,bp);
"reused %d hash empty %d\n",b==a,!bp->free_pag_hash[3];
MemPagFree(b,bp);

//Large requests round up to a power of two plus MEM_EXTRA_HASH2_PAGS.
a=MemPagAlloc(1000,bp);
"large pags %d extra %d\n",a->pags,MEM_EXTRA_HASH2_PAGS;
MemPagFree(a,bp);
b=MemPagAlloc(900,bp);
"large reused %d pags %d\n",b==a,b->pags;
MemPagFree(b,bp);
Used("large");

//Pages linked to a heap, as MAlloc takes them.
CHeapCtrl *hc=Fs->data_heap;
I64 alloced=hc->alloced_u8s;
c=MemPagTaskAlloc(5,hc);
"task pags %d linked %d sig %d alloced %d\n",c->pags,hc->last_mem_blk==c,
	c->mb_signature==MBS_USED_SIGNATURE_VAL,(hc->alloced_u8s-alloced)>>MEM_PAG_BITS;
MemPagTaskFree(c,hc);
"unlinked %d alloced %d\n",hc->last_mem_blk!=c,hc->alloced_u8s-alloced;
Used("task");

"too big %d\n",MemPagAlloc(1<<40,bp)==NULL;
MemPagFree(NULL,bp);
Used("end");
