/* A global may be declared `extern` more than once before its definition (AExts.HC + stubs) */
class CW { I64 a,b; };
extern CW w;
extern CW w;
extern I64 n;
extern I64 n;
extern I64 n;
U0 Show() { "%d %d %d\n", w.a, w.b, n; }
public CW w={1,2};
I64 n=7;
Show;
