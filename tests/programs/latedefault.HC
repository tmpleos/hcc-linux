// A default that names a global declared after an earlier call site (TempleOS: CDC *dc=gr.dc).
class CDC { I64 v; };
class CG { CDC *dc; I64 n; };
U0 Early() { "early %d\n", Later2(); }
I64 Later2() { return Show(NULL, 5) + 1; }
CDC d0;
CG g;
I64 Show(CDC *dc=g.dc, I64 k=g.n*(2+1)) { if (!dc) dc = g.dc; "v=%d k=%d\n", dc->v, k; return dc->v; }
d0.v = 7; g.dc = &d0; g.n = 3;
Show;
Show(, 9);
Early;
