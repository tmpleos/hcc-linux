I64 loaded = 0;
I64 counter = 40;
U8 *names[2] = {"zero", "one"};
loaded = 1;
"loaded\n";

I64 Loaded() { return loaded; }
I64 Next() { return ++counter; }
U8 *Name(I64 i) { return names[i]; }
I64 Digits(I64 a, I64 b, I64 c, I64 d, I64 e, I64 f, I64 g, I64 h)
{
  return a*10000000 + b*1000000 + c*100000 + d*10000 + e*1000 + f*100 + g*10 + h;
}
F64 Mix(I64 a, F64 x, I64 b, F64 y) { return a*1000 + x*100 + b*10 + y; }
I8 Narrow(I64 v) { return v; }
I64 Caught(I64 v)
{
  try {
    if (v) throw('Bad');
  } catch {
    return 7;
  }
  return 3;
}
U0 Say(U8 *who) { Print("hi %s %d\n", who, Next); }
I64 Nested(I64 v)
{
  I64 i, r = 0;
  for (i = 0; i < 1000; i++) {
    try {
      try { throw('In'); } catch { r++; }
      throw('Out');
    } catch { r += v; }
  }
  return r;
}
U8 *Block() { U8 *p = MAlloc(8); *p(I64 *) = p(I64); return p; }
I64 delete(I64 v) { return v + 1; }
I64 Sum(...) { return argc; }
class CPair { U8 tag; I64 val; };
CPair pair, pairs[3];
pair.tag = 5;
pair.val = 500;
pairs[2].val = 7;
I64 PairSum() { return pair.val + pairs[1].val + pairs[2].val; }
I64 Churn(I64 rounds, I64 size)
{
  I64 i, bad = 0;
  U8 *p;
  for (i = 0; i < rounds; i++) {
    p = MAlloc(size);
    if (!p) return -1;
    bad += MSize(p) != size || p[0] || p[size - 1];
    p[0] = 1;
    p[size - 1] = 1;
    Free(p);
    if (size < 1000) Free(p);
  }
  Free(0);
  return bad;
}
I64 Distinct()
{
  U8 *a = MAlloc(24), *b, *c;
  Free(a);
  Free(a);
  b = MAlloc(24);
  c = MAlloc(24);
  return b != c;
}
I64 Boom(I64 v) { if (v) throw(v); return 5; }
F64 FBoom(I64 a, I64 b, I64 c, I64 d, I64 e, I64 f, I64 g) { if (g) throw('Float'); return 2.5; }
I64 Code(I64 v)
{
  I64 i, bad = 0;
  I64 *p;
  for (i = 0; i < 100000; i++) {
    try { throw(v); } catch {
      p = &except_ch;
      bad += except_ch != v || *p != v;
    }
  }
  return bad;
}

// Eight threads each own one bit of the same byte.
U8 lock_bits[16];
I64 HammerBits(I64 bit)
{
  I64 i,bad=0;
  for (i=0;i<10000;i++) {
    bad+=LBts(lock_bits+7,bit)!=0;
    bad+=LBtc(lock_bits+7,bit)!=1;
    bad+=LBEqu(lock_bits+7,bit,TRUE)!=0;
    bad+=LBtr(lock_bits+7,bit)!=1;
  }
  return bad;
}
