U8 *b = MAlloc(16);
I64 a = b;
*(a+2)(U16) = 0x1234;
"%x %x\n", b[2], b[3];
