// Kernel/KDbg.HC: pointer checks, callers, dumps, register slots and the breakpoint list.
I64 local=0;
U8 *heap=MAlloc(16);
"ChkOnStk %d %d %d\n",ChkOnStk(&Fs->stk->stk_base,Fs),ChkOnStk(heap,Fs),ChkOnStk(NULL,Fs);

U8 *Who() { return Caller; }
U8 *from=0;
U0 Outer() { from=Who; }
Outer;
"Caller is in Outer: %d\n",&Outer<from<&Outer+0x100;

U8 data[24];
I64 i;
for (i=0;i<24;i++) data[i]=i*5;
data[1]='$$';
D(data,20);

I64 *r=TaskRegAddr(Fs,REG_RAX);
"regs %d %d %d %d\n",r==&Fs->rax,TaskRegAddr(Fs,REG_RDI)==&Fs->rdi,
	TaskRegAddr(Fs,15)==&Fs->r15,TaskRegAddr(Fs,16)==NULL;

//live=FALSE records breakpoints without patching the code.
U8 code[4];
code[0]=0x90; code[1]=0x91;
Bool a=BptS(&code[0],,FALSE),b=BptS(&code[0],,FALSE);
"BptS %d %d find %d %d code %02X\n",a,b,BptFind(&code[0])!=NULL,BptFind(&code[1])!=NULL,code[0];
a=BptR(&code[0],,FALSE); b=BptR(&code[0],,FALSE);
"BptR %d %d\n",a,b;
a=B(&code[0],,FALSE); b=B(&code[0],,FALSE);
"B %d %d\n",a,b;
B(&code[0],,FALSE); B(&code[1],,FALSE);
I64 cnt=B2(,FALSE);
"B2 %d then %d\n",cnt,B2(,FALSE);
//A live breakpoint patches in INT3 and restores the byte.
BptS(&code[1]);
U8 patched=code[1];
BptR(&code[1]);
"live %02X %02X\n",patched,code[1];
Free(heap);
