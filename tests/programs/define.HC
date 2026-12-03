#define N 5
#define TWICE (N+N)
#define CH_SPACE 0x20
I64 F(I64 a) { return a + TWICE; }
"%d %d %d\n", N, F(1), CH_SPACE;
