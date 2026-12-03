// TempleOS asm forms: LOOP, scaled index, string instructions, SHL1 and RET1.
#define SF_ARG1 0x10
#define SF_ARG2 0x18
asm {
// Sum of the first n entries of an I64 array (n >= 1).
_SUM::
	PUSH	RBP
	MOV	RBP,RSP
	MOV	RDX,U64 SF_ARG1[RBP]
	MOV	RCX,U64 SF_ARG2[RBP]
	XOR	RAX,RAX
@@05:	ADD	RAX,U64 -8[RDX+RCX*8]
	LOOP	@@05
	POP	RBP
	RET1	16
// Length of a string, with LODSB, and twice it with SHL1.
_LEN2::
	PUSH	RBP
	MOV	RBP,RSP
	PUSH	RSI
	MOV	RSI,U64 SF_ARG1[RBP]
	XOR	RCX,RCX
@@05:	LODSB
	TEST	AL,AL
	JZ	@@10
	INC	RCX
	JMP	@@05
@@10:	MOV	RAX,RCX
	SHL1	RAX
	POP	RSI
	POP	RBP
	RET1	8
}
_extern _SUM I64 Sum(I64 *a, I64 n);
_extern _LEN2 I64 Len2(U8 *s);
I64 a[5] = {1, 2, 3, 4, 50};
"%d %d %d\n", Sum(a, 5), Sum(a, 1), Len2("TempleOS");
