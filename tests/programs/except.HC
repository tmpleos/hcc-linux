/* try / catch / throw, including across calls, loops and returns */
U0 Boom(I64 code)
{
  "boom %d\n", code;
  throw(code);
  "not reached\n";
}

I64 Safe(I64 x)
{
  try {
    if (x > 2) return 100;
    Boom(x);
  } catch {
    return except_ch + 1000;
  }
  return -1;
}

U0 Main()
{
  I64 i;
  try {
    "in try\n";
    Boom(7);
    "not reached\n";
  } catch {
    "caught %d\n", except_ch;
  }
  "after\n";
  try { "no throw\n"; } catch { "never\n"; }
  "%d %d\n", Safe(1), Safe(5);
  for (i = 0; i < 5; i++) {
    try {
      if (i == 1) continue;
      if (i == 3) break;
      if (i == 2) throw(20 + i);
      "i=%d\n", i;
    } catch {
      "loop caught %d\n", except_ch;
    }
  }
  try {
    try { throw(1); } catch { "inner %d\n", except_ch; throw(except_ch + 1); }
  } catch {
    "outer %d\n", except_ch;
  }
  try { try { throw(5); } catch { throw; } } catch { "rethrown %d\n", except_ch; }
}
Main;
