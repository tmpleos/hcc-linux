/* class inheritance: derived classes start with the base's members */
class Point { I64 x, y; };
class Point3 : Point { I64 z; };
class Named : Point3 { U8 tag; U8 name[6]; };

I64 Sum(Point *p) { return p->x + p->y; }

I64 ByVal(Point p) { p.x = 0; return p.x + p.y; }

U0 Main()
{
  Point3 a = {1, 2, 3};
  Named n;
  Point *base = &a;
  n.x = 10; n.y = 20; n.z = 30; n.tag = 'N';
  n.name[0] = 'h'; n.name[1] = 'i'; n.name[2] = 0;
  "%d %d %d\n", a.x, a.y, a.z;
  "%d %d\n", Sum(base), Sum(&n);
  "%c %s %d\n", n.tag, n.name, n.z;
  Point q = a;          /* a derived value copies into a base variable (extra members dropped) */
  Point r;
  r = n;
  "%d %d %d %d\n", q.x, q.y, r.x, r.y;
  "%d %d %d\n", ByVal(n), ByVal(a), n.x;  /* derived passed as base: a copy, caller unchanged */
}
Main;
