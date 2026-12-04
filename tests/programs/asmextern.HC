// `_extern SYM` binds a HolyC prototype to an asm label: arguments arrive on the stack, as in
// TempleOS (first at SF_ARG1[RBP]), and the callee pops them with RET1.
#define SF_ARG1 0x10
#define SF_ARG2 0x18
#define SF_ARG3 0x20
asm {
_SUB3::
	PUSH	RBP
	MOV	RBP,RSP
	MOV	RAX,U64 SF_ARG1[RBP]
	SUB	RAX,U64 SF_ARG2[RBP]
	SUB	RAX,U64 SF_ARG3[RBP]
	POP	RBP
	RET1	24
_ARG::
	PUSH	RBP
	MOV	RBP,RSP
	MOV	RAX,U64 SF_ARG1[RBP]
	POP	RBP
	RET1	8
_LOW_BYTE::
	PUSH	RBP
	MOV	RBP,RSP
	MOV	RAX,0x1234
	POP	RBP
	RET
}
_extern _SUB3 I64 Sub3(I64 a, I64 b, I64 c = 1);
// The asm sees the whole argument, whatever the declared type.
_extern _ARG I64 Arg(Bool val);
_extern _LOW_BYTE U8 LowByte();

I64 Twice(I64 x) { return Sub3(x, -x, 0); }
"%d %d %d %d\n", Sub3(100, 20, 3), Sub3(10, 2), Twice(21), LowByte;
"%X\n", Arg(0x200);
