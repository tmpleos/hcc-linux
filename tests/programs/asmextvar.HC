// `_extern SYM T var;`: asm reaches the HolyC global through the label SYM (here with an
// absolute `[SYM]` operand), and an `_extern` function reads and writes it.
asm {
_BUMP::
	MOV	RAX,U64 [COUNTER]
	INC	RAX
	XCHG	U64 [COUNTER],RAX
	MOV	RAX,U64 [COUNTER+8]
	RET
}
_extern COUNTER I64 counter[2];
_extern _BUMP I64 Bump();
counter[0] = 41;
counter[1] = 7;
I64 second = Bump();
"%d %d\n", counter[0], second;
