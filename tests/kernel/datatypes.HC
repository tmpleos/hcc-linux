// Kernel/KDataTypes.HC: linked lists, circular queues, queue vectors and FIFOs.
class CNode { CNode *next; I64 val; };
class CEnt { CEnt *next,*last; I64 val; };

U0 PutList(CNode *n)
{
  "cnt %d:",LinkedLstCnt(n);
  while (n) {
    " %d",n->val;
    n=n->next;
  }
  "\n";
}
U0 PutQue(CEnt *head)
{
  CEnt *e=head->next;
  "cnt %d:",QueCnt(head);
  while (e!=head) {
    " %d",e->val;
    e=e->next;
  }
  "\n";
}

CNode *lst=NULL,*copy,*n;
CEnt *head,*qcopy,*e;
I64 i,q,used=Fs->data_heap->used_u8s;
U8 b;

for (i=3;i>0;i--) {
  n=MAlloc(sizeof(CNode));
  n->val=i;
  n->next=lst;
  lst=n;
}
copy=LinkedLstCopy(lst);
lst->val=100;
PutList(lst);
PutList(copy);
PutList(NULL);
"size ok %d\n",LinkedLstSize(copy)==3*MSize2(copy);
LinkedLstDel(lst);
LinkedLstDel(copy);

head=MAlloc(sizeof(CEnt));
QueInit(head);
PutQue(head);
for (i=1;i<=3;i++) {
  e=MAlloc(sizeof(CEnt));
  e->val=i*10;
  QueIns(e,head->last);
}
qcopy=QueCopy(head);
head->next->val=-1;
PutQue(head);
PutQue(qcopy);
"size ok %d\n",QueSize(qcopy)==3*MSize2(qcopy->next);
QueDel(head,TRUE);
PutQue(head);
QueDel(qcopy);
Free(head);
Free(qcopy);

//Indices below min_idx are ignored, gaps are zero filled, and blocks hold 512 bytes.
CQueVectU8 *v=QueVectU8New(10);
QueVectU8Put(v,9,'!');
"total %d\n",v->total_cnt;
QueVectU8Put(v,12,'a');
QueVectU8Put(v,1500,'z');
QueVectU8Put(v,11,'b');
QueVectU8Put(v,700,'m');
"total %d blocks %d\n",v->total_cnt,QueCnt(v)+1;
I64 idx[8]={9,10,11,12,700,1500,1501,521};
for (i=0;i<8;i++)
  "%d=%d ",idx[i],QueVectU8Get(v,idx[i]);
"\n";
QueVectU8Del(v);
QueVectU8Del(NULL);

//A FIFO of size 4 holds 3.
CFifoU8 *f=FifoU8New(4);
"empty %d %d cnt %d\n",FifoU8Rem(f,&b),FifoU8Peek(f,&b),FifoU8Cnt(f);
for (i=0;i<5;i++)
  "%d",FifoU8Ins(f,'A'+i);
" cnt %d\n",FifoU8Cnt(f);
FifoU8Rem(f,&b);
"%c",b;
FifoU8Rem(f,&b);
"%c\n",b;
FifoU8Ins(f,'X');
FifoU8Ins(f,'Y');		//wrapped
FifoU8Peek(f,&b);
"peek %c cnt %d: ",b,FifoU8Cnt(f);
while (FifoU8Rem(f,&b))
  "%c",b;
"\n";
FifoU8Ins(f,'Z');
FifoU8Flush(f);
"flushed %d\n",FifoU8Cnt(f);
FifoU8Del(f);

CFifoI64 *g=FifoI64New(4);
"empty %d %d cnt %d\n",FifoI64Rem(g,&q),FifoI64Peek(g,&q),FifoI64Cnt(g);
for (i=0;i<5;i++)
  "%d",FifoI64Ins(g,-i*10000000000);
" cnt %d\n",FifoI64Cnt(g);
FifoI64Rem(g,&q);
FifoI64Rem(g,&q);
FifoI64Ins(g,7);
FifoI64Ins(g,8);
FifoI64Peek(g,&q);
"peek %d cnt %d: ",q,FifoI64Cnt(g);
while (FifoI64Rem(g,&q))
  "%d ",q;
"\n";
FifoI64Ins(g,1);
FifoI64Flush(g);
"flushed %d\n",FifoI64Cnt(g);
FifoI64Del(g);

"leaked %d\n",Fs->data_heap->used_u8s-used;
