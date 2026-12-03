/* A pointer mixed with an F64 in arithmetic counts as its integer value (CPURep.HC `I64 **swaps`) */
I64 **swaps=MAlloc(2*sizeof(I64));
swaps[0]=30;
swaps[1]=7;
F64 t=2.0;
"%d %d\n",ToI64(swaps[0]/t),ToI64(swaps[1]*t);
"%d\n",swaps[0]<t;
Free(swaps);
