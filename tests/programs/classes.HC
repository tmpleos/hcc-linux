/* classes (packed, no padding), unions, member access, nested and linked structures */
class Point { I64 x, y; };
class Rec { U8 tag; I32 id; Point pos; I16 hist[3]; Rec *next; };
union Word { I64 q; U8 b[8]; U16 h; };

U0 Show(Point *p) { "(%d, %d)\n", p->x, p->y; }
I64 Dist(Point *a, Point *b) { return (a->x - b->x) * (a->x - b->x) + (a->y - b->y) * (a->y - b->y); }

Point o;
o.x = 3; o.y = 4;
Show(&o);

Rec r;
r.tag = 'A'; r.id = -7; r.pos.x = 10; r.pos.y = 20;
r.hist[0] = 1; r.hist[2] = -3;
"%c %d %d %d %d %d\n", r.tag, r.id, r.pos.x, r.pos.y, r.hist[0], r.hist[2];

Rec s;
s.id = 99;
r.next = &s;
r.next->pos.x = 5;
"%d %d\n", r.next->id, s.pos.x;

Point pts[3];
I64 i;
for (i = 0; i < 3; i++) { pts[i].x = i; pts[i].y = i * i; }
"%d\n", Dist(&pts[0], &pts[2]);
Show(&pts[1]);
"%d\n", &pts[1] - &pts[0];
Word w;
w.q = 0;
w.b[0] = 52; w.b[1] = 18;
"%d %d\n", w.h, w.q;
Point *pp = &o;
pp.x += 10;
"%d\n", o.x;
