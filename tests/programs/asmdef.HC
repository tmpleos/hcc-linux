#define OFF 16
asm {
ADDOFF::
	PUSH	RBP
	MOV	RBP,RSP
	MOV	RAX,RDI
	ADD	RAX,OFF
	POP	RBP
	RET
}
U0 Main()
{
  I64 r = 0;
  asm {
	MOV	RDI,5
	CALL	ADDOFF
  }
  "ok\n";
}
Main;
