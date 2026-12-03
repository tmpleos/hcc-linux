"%d\n", Twice(Inc(4));
I64 Inc(I64 x) { return x + 1; }
I64 Twice(I64 x, I64 k = 2) { return x * k; }
class Q { I64 v; };
Q MakeQ(I64 n) { Q q; q.v = n; return q; }
"%d\n", MakeQ(9).v;
