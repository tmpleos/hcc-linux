I64 PushAcrossBranch(I64 n)
{
  I64 reg R12 value = n;
  I64 reg R8 out = 0;
  asm {
    PUSH R12
    ADD R12, 10
    CMP R12, 15
    JA @@01
    ADD R12, 100
@@01:
    MOV R8, R12
    POP R12
  }
  return out * 1000 + value;
}
I64 MismatchedBranch(I64 n)
{
  I64 reg R12 value = n;
  asm {
    CMP R12, 0
    JZ @@01
    PUSH R12
@@01:
    POP R12
  }
  return value;
}
"%d %d\n", PushAcrossBranch(3), PushAcrossBranch(9);
"%d\n", MismatchedBranch(5);
