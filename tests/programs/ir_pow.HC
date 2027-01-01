// Integer power uses wrapping multiplication; nonpositive exponents give one.
I64 Power(I64 base, I64 exponent) { return base ` exponent; }
"%d %d %d %d\n", Power(2, 10), Power(3, 0), Power(7, -2), Power(-2, 3);
"%d\n", Power(2, 63);

I64 Change(I64 *p) { *p = 9; return 3; }
I64 PowerWithMutation()
{
  I64 base = 2;
  I64 value = base ` Change(&base);
  return value * 10 + base;
}
"%d\n", PowerWithMutation();

I64 PowerWithLiveValue(I64 x)
{
  I64 saved = x + 1;
  return saved * 1000 + (x ` 3);
}
"%d\n", PowerWithLiveValue(2);

// Short constant powers use straight-line multiplication. The base still runs once.
I64 hits=0;
I64 Touch(I64 n) { hits++; return n; }
I64 Short(I64 x)
{
  I64 n=(Touch(x)`0)+(Touch(x)`-1)+(Touch(x)`1);
  return n+(x`5)+(x`16)+(x`31)+(x`256)+(3`42);
}
"%d\n",Short(-5);
"%d\n",hits;
