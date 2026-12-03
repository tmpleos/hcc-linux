/* bare instructions and asm blocks on reg-bound locals (as in GrUpdateTextBG, AsmAndC2) */
U0 Fill(I64 *buf, I64 val)
{
  I64 reg RSI *dst=buf, reg R13 c=val, i, reg R12 w1=16, w2=-2*16+8;
  for (i=0; i<2; i++) {
    MOV	U64 [RSI],R13
    ADD	RSI,R12
    MOV	U64 [RSI],R13
    ADD	RSI,R12
    MOV	U64 [RSI],R13
    dst(U8 *)+=w2;
    c++;
  }
}

I64 Twice(I64 n)
{
  I64 reg R15 k=n;
  asm {
    ADD R15,R15
  }
  return k;
}

I64 a[8], j;
Fill(a, 100);
for (j=0; j<8; j++)
  "%d ", a[j];
"\n%d\n", Twice(21);
