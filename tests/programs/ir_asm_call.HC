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

I64 IndirectAsm()
{
  asm {
    MOV RAX, &Five
    CALL RAX
  }
  return 1;
}

"%d %d\n", Caller(), CatchAsm();
