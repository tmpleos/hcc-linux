// Primitive classes keep their base width (U16/U32) and pass their value, not their address.
U16 class C16 { U8 a, b; };
U32 class C32 { C16 c0, c1; };
class D { C32 color; I64 after; };
D d;
d.after = 99;
d.color = 0x12345678;
"%X %X\n", d.color.c0, d.color.c1;
d.color = d.color.c1;
"%X %d\n", d.color, d.after;
d.color |= d.color.c0;
"%X\n", d.color;
Print("%X %X %d\n", d.color, d.color.c1, d.after);
U8 buf[64];
"%s\n", StrPrint(buf, "%X", d.color.c0);
C32 arr[3];
arr[0] = 0x11111111; arr[1] = 0x22222222; arr[2] = 0x33333333;
"%X %X %X %d\n", arr[0], arr[1], arr[2], sizeof(arr);
C16 Low(C32 v) { return v.c0; }
"%X\n", Low(arr[2]);
