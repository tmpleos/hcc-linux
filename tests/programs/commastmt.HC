// Comma operator in expression statements (SpriteInterpolate: i=SpriteSize(e), res=MAlloc(i);).
I64 Twice(I64 x) { "twice %d\n", x; return 2*x; }
U0 F()
{
  I64 i, j, *p;
  i=Twice(3),
    p=MAlloc(i*8);
  p[0]=i, j=p[0]+1, Twice(j);
  Twice(j), i++;
  "%d %d\n", i, j;
  Free(p);
}
F;
U0 Out(I64 *_a, I64 *_b) { *_a=1,*_b=2; ++*_a, (*_b)++; }
I64 a, b;
Out(&a, &b);
"%d %d\n", a, b;
