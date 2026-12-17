I64 PlusOne(I64 x) { return x + 1; }
I64 CallPointer(I64 n) { I64 (*p)(I64) = &PlusOne; return p(n); }
"%d\n", CallPointer(41);
