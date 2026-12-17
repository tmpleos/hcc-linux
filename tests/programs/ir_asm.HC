I64 SafeAsm(I64 x)
{
  asm {
    XOR EAX,EAX
    INC EAX
  }
  return x + 1;
}
"%d\n", SafeAsm(8);
