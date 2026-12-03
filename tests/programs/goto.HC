I64 F(I64 n)
{
  I64 i = 0, s = 0;
top:
  if (i >= n) goto done;
  s += i;
  i++;
  goto top;
done:
  return s;
}
U0 G() { goto end; "skipped\n"; end: "G ok\n"; }
"%d\n", F(5);
G;
U8 *p = MAlloc(100);
"%d\n", MSize(p);
