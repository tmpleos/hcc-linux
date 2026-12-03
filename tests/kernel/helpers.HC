// Kernel hash entries (KHashB), QSort2a, RandI64 and the StrPrint date/time helpers.
CHashGeneric *g=HashGenericAdd("MySym",HTT_FRAME_PTR,11,22,33);
CHashGeneric *f=HashFind("MySym",Fs->hash_table,HTT_FRAME_PTR);
"Generic: %d %d %d %d\n",f==g,f->user_data0,f->user_data1,f->user_data2;
HashRemDel(g,Fs->hash_table);
"Removed: %d\n",HashFind("MySym",Fs->hash_table,HTT_FRAME_PTR)==NULL;
CHashSrcSym *h=CAlloc(sizeof(CHashGeneric));
h->str=StrNew("Loose");
h->type=HTT_FRAME_PTR;
HashDel(h);
HashDel(NULL);

DefineLstLoad("MY_LST","a\0b\0");
//Adds each name of the list to the table, numbered from 0.
I64 cnt=HashDefineLstAdd("MY_LST",HTT_FRAME_PTR,Fs->hash_table);
"Lst add: %d %d %d %d\n",cnt,FramePtr("a"),FramePtr("b"),
	HashDefineLstAdd("NO_SUCH",HTT_FRAME_PTR,Fs->hash_table);

I64 Cmp(I64 *a,I64 *b) {return *a-*b;}
I64 v[7]={5,-2,9,0,5,3,-8},i;
QSort2a(v,7,&Cmp);
"QSort2a:";
for (i=0;i<7;i++) " %d",v[i];
"\n";

//A seeded generator that skips the timer repeats itself.
Bts(&Fs->task_flags,TASKf_NONTIMER_RAND);
Fs->rand_seed=1234;
I64 a=RandI64,b=RandI64;
Fs->rand_seed=1234;
"RandI64 repeats: %d differs: %d\n",a==RandI64 && b==RandI64,a!=b;

U8 *s=StrPrintJoin(NULL,"x",0,NULL);
"Join: %s\n",s;
Free(s);
CDateStruct ds;
MemSet(&ds,0,sizeof(CDateStruct));
ds.year=2024;ds.mon=3;ds.day_of_mon=9;ds.hour=14;ds.min=5;ds.sec=7;
CDate d=Struct2Date(&ds)-local_time_offset;
U8 *md=MPrintDate(d),*mt=MPrintTime(d);
"Date: %s Time: %s\n",md,mt;
Free(md);Free(mt);
