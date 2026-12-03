I64 Mask(I64 a;I64 b) { return (a+b) & ~7; }

"%d %d %d\n", ~0, ~5 & 15, Mask(13,6);
