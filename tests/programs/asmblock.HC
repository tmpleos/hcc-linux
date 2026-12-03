asm {
// Returns rdi * 3 in rax.
TRIPLE::
	PUSH	RBP
	MOV	RBP,RSP
	MOV	RAX,RDI
	ADD	RAX,RAX
	ADD	RAX,RDI
	POP	RBP
	RET
COUNT_DOWN::
	XOR	RAX,RAX
@@05:	INC	RAX
	CMP	RAX,RDI
	JB	@@05
	RET
}

I64 Five() { return 5; }

U0 Main()
{
  I64 x = 7;
  asm {
	MOV	RAX,42
	MOV	RCX,RAX
	NOP
@@05:	DEC	RCX
	JNZ	@@05
	CALL	&Five
	MOV	RDI,RAX
	CALL	TRIPLE
  }
  "x=%d five=%d\n", x, Five();
}
Main;
