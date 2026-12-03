/* A function defined again replaces the name for the code after it (Gr/SpriteMesh.HC and
   DolDoc/DocGr.HC both define DrawIt); code before keeps the first one. */
I64 F(I64 x) { return x+1; }
I64 (*p1)(I64 x)=&F;
I64 UseFirst() { return F(10); }
"%d %d\n", F(1), UseFirst;
I64 F(I64 x) { if (x<=0) return 0; return 100+F(x-1); }
I64 (*p2)(I64 x)=&F;
"%d %d %d %d\n", F(2), UseFirst, (*p1)(5), (*p2)(1);
