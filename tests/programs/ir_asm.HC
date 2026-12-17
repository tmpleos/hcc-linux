I64 SafeAsm(I64 x)
{
  asm {
    XOR EAX,EAX
    INC EAX
  }
  return x + 1;
}
I64 BoundRegister(I64 n)
{
  I64 reg R8 value = n;
  asm { ADD R8, 2 }
  return value;
}
I64 BranchAsm(I64 n)
{
  I64 reg R12 value = n;
  asm {
    CMP R12, 0
    JZ @@01
    ADD R12, 3
    JMP @@02
@@01: SUB R12, 1
@@02:
  }
  return value;
}
"%d %d %d\n", SafeAsm(8), BoundRegister(5), BranchAsm(2);
"%d\n", BranchAsm(0);
