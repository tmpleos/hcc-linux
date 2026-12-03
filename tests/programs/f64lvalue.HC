class C { I64 d; };
C c;
c.d(F64) = 2.5;
"%d %5.2f\n", c.d(I64) != 0, c.d(F64);
