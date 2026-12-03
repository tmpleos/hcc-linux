/* whole-class assignment and brace / copy initializers */
class Point { I64 x, y; };
class Mixed { U8 tag; I32 n; Point *p; U8 name[4]; };
union Word { I64 q; U8 b; };

U0 Show(Point *p) { "(%d,%d)\n", p->x, p->y; }

U0 Main()
{
  Point a = {3, 4}, b;
  Point c = a;
  Point *pp = &b;
  Point arr[2];
  Mixed m = {65, -7, &a};
  Word w = {258};
  b = a;
  Show(&b);
  a.x = 99;
  Show(&a); Show(&b); Show(&c);
  *pp = c;
  Show(&b);
  arr[1] = a;
  arr[0] = arr[1] = c;
  Show(&arr[0]); Show(&arr[1]);
  (b = a).y = 5;
  Show(&b);
  Point z = {1};
  Show(&z);
  "%d %d %d %d\n", m.tag, m.n, m.p->x, w.b;
}
class Line { Point a, b; I64 tag; };
class Buf { U8 n; I64 v[3]; };
U0 Nested()
{
  Line l = {{1, 2}, {3, 4}, 9};
  Buf f = {7, {10, 20}};
  "%d %d %d %d %d\n", l.a.x, l.a.y, l.b.x, l.b.y, l.tag;
  "%d %d %d %d\n", f.n, f.v[0], f.v[1], f.v[2];
}
Nested;
Main;
