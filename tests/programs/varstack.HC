// Variadic functions whose hidden argc/argv (and named parameters) spill onto the stack.
I64 V4(I64 a, I64 b, I64 c, I64 d, ...)
{
  I64 i, s = a + 10*b + 100*c + 1000*d;
  for (i = 0; i < argc; i++) s += argv[i] * 10000;
  return s;
}
I64 V5(I64 a, I64 b, I64 c, I64 d, I64 e, ...)
{
  I64 i, s = 0;
  for (i = 0; i < argc; i++) s = s*10 + argv[i];
  "V5 %d %d %d %d %d argc=%d s=%d\n", a, b, c, d, e, argc, s;
  return argc;
}
U0 V6(I64 a, I64 b, I64 c, I64 d, I64 e, I64 f, ...)
{
  "V6 %d%d%d%d%d%d argc=%d", a, b, c, d, e, f, argc;
  I64 i;
  for (i = 0; i < argc; i++) " [%d]", argv[i];
  "\n";
}
U0 V8(I64 a, I64 b, I64 c, I64 d, I64 e, I64 f, U8 g, I64 h, ...)
{
  "V8 %d %d %d %d %d %d %d %d argc=%d", a, b, c, d, e, f, g, h, argc;
  I64 i;
  for (i = 0; i < argc; i++) " %s", argv[i];
  "\n";
}
U0 TextPrintish(I64 *task, I64 x, I64 y, I64 attr, U8 *fmt, ...)
{
  U8 buf[256];
  _Fmt(buf, fmt, argc, argv);
  "%d,%d,%d,%d: %s", *task, x, y, attr, buf;
}
U0 Fwd(U8 *fmt, ...)
{
  U8 buf[256];
  _Fmt(buf, fmt, argc, argv);
  "%s", buf;
}
"%d\n", V4(1, 2, 3, 4);
"%d\n", V4(1, 2, 3, 4, 5);
V5(1, 2, 3, 4, 5);
V5(1, 2, 3, 4, 5, 6, 7, 8);
V5(V5(9, 9, 9, 9, 9, 1), 2, 3, 4, V4(0, 0, 0, 0, 1), 7, V5(0, 0, 0, 0, 0, 1, 2), 9);
V6(1, 2, 3, 4, 5, 6);
V6(1, 2, 3, 4, 5, 6, 70, 80, 90);
V8(1, 2, 3, 4, 5, 6, 300, 8);
V8(1, 2, 3, 4, 5, 6, 7, 8, "x", "yy", "zzz");
I64 t = 42;
TextPrintish(&t, 10, 20, 15, "%s=%d\n", "n", 5);
Fwd("%d %d %d %d %d %d %d %d\n", 1, 2, 3, 4, 5, 6, 7, 8);
