I64 NarrowUnsigned(U32 x)
{
  switch (x) {
    case 0x80000000...0xFFFFFFFF: return 1;
    default: return 0;
  }
}
I64 WideSigned(I64 x)
{
  switch (x) {
    case 0x7000000000000000...0x7000000000000001: return 2;
    default: return 0;
  }
}
"%d %d %d\n", NarrowUnsigned(0xFFFFFFFF), WideSigned(0x7000000000000001), WideSigned(0);
