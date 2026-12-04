// Library-only additions on top of the core.
I64 calls = 0;

// 1 and *out on success, 0 on a bad expression.
I64 TryEval(U8 *s, F64 *out)
{
  calls++;
  try {
    *out = Eval(s);
    return 1;
  } catch { }
  return 0;
}

F64 SumLines(U8 **lines, I64 count)
{
  I64 i;
  F64 total = 0;
  for (i = 0; i < count; i++)
    total += Eval(lines[i]);
  return total;
}
