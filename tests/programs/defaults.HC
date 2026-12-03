/* default arguments and the ` power operator */
I64 Vol(I64 w, I64 h = 2, I64 d = 3) { return w * h * d; }
"%d %d %d %d\n", Vol(1), Vol(1, 5), Vol(1, 5, 7), Vol(2, , 10);
I64 base = 10;
I64 Scale(I64 x, I64 k = base) { return x * k; }
"%d %d\n", Scale(4), Scale(4, 2);
U0 Greet(U8 *who = "world", I64 n = 1) {
  for (I64 i = 0; i < n; i++) "hello, %s!\n", who;
}
Greet;
Greet("HolyC");
Greet("TempleOS", 2);
Greet(, 2);
"%d %d %d %d\n", 2 ` 10, 3 ` 0, 7 ` 1, (-2) ` 3;
"%d\n", 2 * 3 ` 2;
"%d\n", 2 ` 3 ` 2;
"%d\n", 1 << 2 ` 2;
