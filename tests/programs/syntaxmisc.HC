U16 class Small { U8 a, b; };
Small Mk(I64 v) { Small s = v; return s; }
I64 i, j;
i = 0; j = 10;
for (; i < 3; i++, j--)
  Print("%d %d\n", i, j);
I64 k = 2;
switch [k] {
  case 1: Print("one\n"); break;
  case 2: Print("two\n"); break;
}
Print("%d\n", MaxI64(3, 9) + MinI64(3, 9));
