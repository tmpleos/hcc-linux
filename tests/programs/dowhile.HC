I64 i = 0, s = 0;
do { i++; if (i == 2) continue; s += i; if (i > 10) break; } while (i < 5);
"%d %d\n", i, s;
do s = 0; while (0);
"%d\n", s;
