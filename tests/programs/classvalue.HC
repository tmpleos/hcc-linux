/* classes passed and returned by value */
class Point { I64 x, y; };
class Rect { Point lo, hi; U8 tag; };

Point Make(I64 x, I64 y)
{
  Point p;
  p.x = x;
  p.y = y;
  return p;
}

I64 Dot(Point a, Point b) { return a.x * b.x + a.y * b.y; }

Point Bump(Point p)
{
  p.x += 100;       /* changes the copy only */
  return p;
}

Point Fact(I64 n, Point acc)
{
  if (n == 0) return acc;
  acc.x *= n;
  return Fact(n - 1, acc);
}

Rect Box(Point a, Point b)
{
  Rect r;
  r.lo = a;
  r.hi = b;
  r.tag = 'R';
  return r;
}

I64 Area(Rect r) { return (r.hi.x - r.lo.x) * (r.hi.y - r.lo.y); }

U0 Main()
{
  Point a = Make(3, 4);
  Point b = Bump(a);
  Point c;
  "%d %d | %d %d\n", a.x, a.y, b.x, b.y;
  "%d\n", Dot(a, Make(5, 6));
  "%d\n", Dot(Make(1, 2), Make(3, 4));   /* two temporaries alive at once */
  c = Bump(Bump(a));
  "%d\n", c.x;
  "%d\n", Fact(5, Make(1, 0)).x;
  "%d %c\n", Area(Box(Make(1, 1), Make(4, 5))), Box(a, b).tag;
  Make(9, 9);
}
Main;

/* class-returning calls also work outside functions */
Point g = Make(7, 8);
"%d %d\n", g.x, g.y;
"%d\n", Dot(Make(1, 2), Bump(Make(1, 1)));
Make(0, 0);
