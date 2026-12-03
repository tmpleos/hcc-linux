/* HolyC operator rules: bitwise above comparison, shifts above '*', chained comparisons, ^^, Foo; */
"%d\n", 6 & 3;
"%d\n", 6 | 3;
"%d\n", 6 ^ 3;
"%d\n", 1 << 4;
"%d\n", -16 >> 2;
"%d\n", 2 * 1 << 3;          /* 2 * (1 << 3) = 16 */
"%d\n", 1 + 6 & 3;           /* 1 + (6 & 3) = 3 */
"%d\n", 1 | 2 == 3;          /* (1 | 2) == 3 -> 1 */
I64 i = 5;
"%d %d %d\n", 1 < i < 9, 1 < i < 5, 9 > i >= 5;
"%d %d %d %d\n", 1 ^^ 0, 1 ^^ 1, 0 ^^ 0, 3 ^^ 0;
I64 flags = 0;
flags = flags | 1 << 3;
flags = flags | 1 << 0;
"flags = %d, bit3 = %d, bit2 = %d\n", flags, (flags >> 3) & 1, (flags >> 2) & 1;
U0 Hi() { "hi\n"; }
Hi;
Hi();
"%d\n", 'AB';
