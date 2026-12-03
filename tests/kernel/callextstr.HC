// CallExtStr: KUtils.HC's asm finds a function by name in the task's hash table and calls it.
// hcc does not fill the hash table, so the functions are exported here by hand.
I64 Add3(I64 a,I64 b,I64 c) { return a+b+c; }
U0 Hello(U8 *who) { "hello %s\n",who; }
U0 Export(U8 *name,U8 *addr)
{
  CHashExport *e=CAlloc(sizeof(CHashExport));
  e->str=StrNew(name);
  e->type=HTT_EXPORT_SYS_SYM;
  e->val=addr;
  HashAdd(e,Fs->hash_table);
}
Export("Add3",&Add3);
Export("Hello",&Hello);
I64 x=CallExtStr("Add3",1,2,3);
"%d\n",x+CallExtStr("Add3",10,20,30)*2;
CallExtStr("Hello","world");
"missing %d\n",CallExtStr("NoSuchFun",1);
I64 (*f)(U8 *name,...)=&CallExtStr;
"via ptr %d\n",f("Add3",4,5,6)+f("Add3",1,1,1)*2;
