/* pointers, arrays, strings */
I64 x = 5;
I64 *p = &x;
*p = *p + 10;
"x = %d\n", x;

I64 a[5];
for (I64 i = 0; i < 5; i = i + 1) a[i] = i * i;
I64 sum = 0;
for (I64 i = 0; i < 5; i = i + 1) sum = sum + a[i];
"sum = %d\n", sum;
I64 *q = &a[1];
"q[2] = %d, *(q+3) = %d, diff = %d\n", q[2], *(q + 3), &a[4] - q;

U8 *s = "hello";
"%s, len ", s;
I64 Len(U8 *t) { I64 n = 0; while (t[n]) n = n + 1; return n; }
"%d\n", Len(s);

U8 buf[16];
buf[0] = 'H'; buf[1] = 'C'; buf[2] = '!'; buf[3] = 0;
"%s %c%c\n", buf, buf[0], 'z';
U8 c = 300;
"%d\n", c;

I64 Sum(I64 *v, I64 n) {
  I64 t = 0;
  for (I64 i = 0; i < n; i = i + 1) t = t + v[i];
  return t;
}
"%d\n", Sum(a, 5);
U8 loc[4];
loc[0] = 'o'; loc[1] = 'k'; loc[2] = 0;
"%s\n", loc;
