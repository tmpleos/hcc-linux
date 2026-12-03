/* integer widths and pointer-returning functions */
I8 a = 200; "%d\n", a;
U8 b = 300; "%d\n", b;
I16 c = 40000; "%d\n", c;
U16 d = 70000; "%d\n", d;
I32 e = 3000000000; "%d\n", e;
U32 f = -1; "%d\n", f;
U64 g = 5; "%d\n", g;
I16 arr[4];
arr[0] = -2; arr[1] = 30000; arr[2] = arr[1] + arr[1]; arr[3] = 7;
"%d %d %d %d\n", arr[0], arr[1], arr[2], arr[3];
I32 *p = &e; "%d\n", *p;
U32 w[2];
w[1] = 4294967295; w[0] = w[1] + 2;
"%d %d\n", w[0], w[1];
I8 *q = arr; q++; "%d\n", q - arr;
U8 *Pick(U8 *s, I64 n) { return s + n; }
"%s\n", Pick("hello", 2);
I16 Dbl(I16 x) { return x * 2; }
"%d\n", Dbl(5);
I8 Wrap(I8 x) { return x; }
"%d\n", Wrap(200);
U16 Low(I64 x) { return x; }
"%d\n", Low(70000);
