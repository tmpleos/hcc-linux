I64 LocalThrow(I64 x)
{
  try {
    if (x) throw(42);
    return 1;
  } catch {
    return 7;
  }
}
"%d %d\n", LocalThrow(0), LocalThrow(1);
