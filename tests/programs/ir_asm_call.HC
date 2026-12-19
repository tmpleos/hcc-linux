I64 Five() { return 5; }

I64 ClobberRdi(I64 x)
{
  asm {
    MOV RDI, 999
    CALL &Five
  }
  return x + 1;
}

I64 Caller()
{
  I64 reg RDI value = 17;
  return value + ClobberRdi(5);
}

I64 Throws() { throw(4); return 0; }

I64 CatchAsm()
{
  I64 n = 1;
  try { asm { CALL &Throws } }
  catch { n += except_ch; }
  return n;
}

I64 IndirectAsm(I64 x)
{
  I64 n = x;
  asm {
    MOV RAX, &Five
    CALL RAX
  }
  return n + 1;
}

I64 StackCallAsm()
{
  asm {
    PUSH RDI
    MOV RAX, &Five
    CALL RAX
    POP RDI
  }
  return 9;
}

I64 MemoryCallAsm(I64 x)
{
  I64 n = x;
  I64 fp = &Five;
  asm {
    LEA RAX, [rbp-16]
    CALL [RAX]
  }
  return n + 2;
}

"%d %d %d %d %d\n", Caller(), CatchAsm(), IndirectAsm(6), StackCallAsm(), MemoryCallAsm(7);
