// Kernel/KMisc.HC, KMathB.HC and KDataTypes.HC.
"BCnt: %d %d %d\n", BCnt(0), BCnt(0xFF), BCnt(-1);
"EndianU32: %X\n", EndianU32(0x11223344);
"EndianU16: %X\n", EndianU16(0xABCD);
U8 out[32];
StrPrint(out, "%.2f %.2f %.2f", Clamp(5.0, 0.0, 1.0), Min(2.0, -3.0), Max(2.0, -3.0));
"%s\n", out;
StrPrint(out, "%.0f %.0f %.0f", Pow10I64(3), Pow10I64(0), Pow10I64(-2) * 100);
"%s\n", out;
CFifoI64 *f = FifoI64New(4);
I64 i, q;
for (i = 1; i <= 5; i++) "ins %d: %d\n", i, FifoI64Ins(f, i * 10);
"count %d\n", FifoI64Cnt(f);
while (FifoI64Rem(f, &q)) "rem %d\n", q;
CQue head;
QueInit(&head);
for (i = 0; i < 3; i++) QueIns(CAlloc(sizeof(CQue)), head.last);
"que count %d\n", QueCnt(&head);
