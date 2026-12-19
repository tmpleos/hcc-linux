I64 KeepAcrossCpuid(I64 n)
{
  I64 x = n * 2 + 1;
  asm {
    MOV EAX, 0
    CPUID
  }
  return x;
}
I64 KeepAcrossXlat(I64 n)
{
  I64 x = n + 100;
  asm {
    XOR EAX, EAX
    XLATB
  }
  return x;
}
"%d %d\n", KeepAcrossCpuid(20), 1;
