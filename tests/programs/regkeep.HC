/* a function that binds locals to R13-R15 for asm keeps its caller's values of them */
I64 Clobber(I64 n)
{
  I64 reg R13 a=n, reg R14 b=2*n, reg R15 c=3*n;
  asm {
    ADD R13,R14
    ADD R13,R15
  }
  return a+b+c;
}

I64 Param(I64 reg R15 n)
{
  asm {
    INC R15
  }
  return n;
}

asm {
KEEP_TEST::
	PUSH	RBP
	MOV	RBP,RSP
	PUSH	R13
	PUSH	R14
	PUSH	R15
	MOV	R13,100
	MOV	R14,20
	MOV	R15,3
	PUSH	7
	CALL	&Clobber
	PUSH	RAX
	CALL	&Param
	ADD	R13,R14
	ADD	R13,R15
	MOV	RBX,U64 16[RBP]
	MOV	U64 [RBX],RAX
	MOV	RAX,R13
	POP	R15
	POP	R14
	POP	R13
	POP	RBP
	RET1	8
}
_extern KEEP_TEST I64 KeepTest(I64 *res);

I64 res;
"%d\n", KeepTest(&res);
"%d\n", res;
