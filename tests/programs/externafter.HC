/* `extern T name;` after the global's definition declares nothing new (stub header, then AExts.HC) */
class CW { I64 a,b; };
CW w;
I64 n=5;
extern CW w;
extern I64 n;
w.b=3;
"%d %d %d\n", w.a, w.b, n;
