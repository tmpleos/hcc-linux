// CallExtStr: KUtils.HC's asm finds a function by name in the task's hash table and calls it.
// hcc's functions are in the hash table at boot; a program's own are too.
I64 Add3(I64 a,I64 b,I64 c) { return a+b+c; }
U0 Hello(U8 *who) { "hello %s\n",who; }
I64 x=CallExtStr("Add3",1,2,3);
"%d\n",x+CallExtStr("Add3",10,20,30)*2;
CallExtStr("Hello","world");
"missing %d\n",CallExtStr("NoSuchFun",1);
I64 (*f)(U8 *name,...)=&CallExtStr;
"via ptr %d\n",f("Add3",4,5,6)+f("Add3",1,1,1)*2;
"kernel %d\n",CallExtStr("StrLen","TempleOS");
