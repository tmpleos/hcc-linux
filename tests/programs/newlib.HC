// Directives, #exe, constants, the heap, long prints and library classes.
#define N 5
#if N>2 && defined(N) && !defined(M)
"if ok\n";
#else
"if BAD\n";
#endif
#if (N+1)*2==12 || M
"expr ok\n";
#endif
#ifaot
"aot\n";
#endif
#ifjit
"jit BAD\n";
#endif
#exe { I64 i; StreamPrint("I64 sq[%d]={",N); for(i=0;i<N;i++) StreamPrint("%d,",i*i); StreamPrint("};\n"); }
I64 i; for(i=0;i<N;i++) "%d ",sq[i]; "\n";
"\x41\d\x7e %d %d %d\n",StrMatch("newlib.HC",__FILE__)!=NULL,__LINE__,StrLen(__DATE__)+StrLen(__TIME__)+(StrLen(__DIR__)>0);
"%X %d %d %.4f %g\n",U32_MAX,I64_MIN,I8_MIN,pi,F64_MAX;
"%d %d\n",sizeof(CQue),sizeof(CDateStruct);
U8 *p; for(i=0;i<200000;i++){p=MAlloc(100);if(!p){"NULL at %d\n",i;break;}*p=1;Free(p);} "heap %d\n",i;
p=CAlloc(5001); MemSet(p,'z',5000); U8 *q=MStrPrint("%s!",p); "%d\n",StrLen(q); Print("%s\n",q);
try { throw('Oops'); } catch { "caught %c\n",Fs->except_ch; PutExcept; Fs->catch_except=TRUE; }
CQue head,*e; QueInit(&head); for(i=0;i<3;i++){e=CAlloc(sizeof(CQue));QueIns(e,head.last);} "%d\n",QueCnt(&head); QueDel(&head,TRUE); "%d\n",QueCnt(&head);
CHashTable *t=HashTableNew(16); CHashGeneric *h; for(i=0;i<40;i++){h=CAlloc(sizeof(CHashGeneric));h->str=MStrPrint("k%d",i);h->type=HTT_FILE;h->user_data0=i*i;HashAdd(h,t);} h=HashFind("k33",t,HTT_FILE); "%d %d\n",h->user_data0,HashFind("k40",t,HTT_FILE)==NULL; HashTableDel(t);
CFifoI64 *f=FifoI64New(4); "%d",FifoI64Ins(f,1);"%d",FifoI64Ins(f,2);"%d",FifoI64Ins(f,3);"%d",FifoI64Ins(f,4); FifoI64Rem(f,&i); " %d %d\n",i,FifoI64Cnt(f); FifoI64Del(f);
"%d\n", 'AB'; "%c\n",'AB'; 'CD\n';
"%d\n",Now>>32>739000;
F64 t0=tS; "%d\n",tS>=t0; Seed; "%d\n",0<=Rand<1;
U8 gs[9]="xyz",gn[]="four"; "%s %d %s %d\n",gs,gs[8],gn,sizeof(gn);
U0 LocalStr() { U8 b[9]="Ab" "C",c[3]="def"; "%s %d %c%c%c\n",StrUtil(b,SUF_TO_UPPER),b[8],c[0],c[1],c[2]; } LocalStr;
Exit; "not reached\n";
