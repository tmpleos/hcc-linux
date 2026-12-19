I64 LoopInTry(I64 limit)
{
  I64 n = 0;
  try {
again:
    n++;
    if (n < limit) goto again;
    if (!limit) throw(9);
  } catch { n = except_ch + 100; }
  return n;
}

I64 LoopInCatch()
{
  I64 n = 0;
  try { throw(3); }
  catch {
again:
    n++;
    if (n < 4) goto again;
  }
  return n;
}

I64 SkipTry()
{
  goto done;
  try { throw(1); } catch { return 99; }
done:
  return 7;
}

I64 CrossTry()
{
  try { goto done; } catch { return 99; }
done:
  return 1;
}

I64 CheckCrossTry()
{
  I64 n = 0;
  try { n = CrossTry(); throw(4); }
  catch { n += except_ch; }
  return n;
}

I64 EnterTry()
{
  goto inside;
  try { inside: return 1; } catch { return 2; }
}

I64 SiblingTry()
{
  try { goto other; } catch { return 3; }
  try { other: return 1; } catch { return 2; }
}

"%d %d %d %d %d\n", LoopInTry(3), LoopInTry(0), LoopInCatch(), SkipTry(), CheckCrossTry();
