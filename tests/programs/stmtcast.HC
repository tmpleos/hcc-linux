U8 *base=MAlloc(64);
U8 *res=base+16;
res(I64 *)[-1]=5;
res(I64 *)[0]=7;
"%d %d\n",base(I64 *)[1],res(I64 *)[0];
res(U8 *)+=8;
"%d\n",res-base;
