I64 class CD { U32 time; I32 date; };
CD Mk(I64 d) { CD r; r.date=d; r.time=7; return r; }
CD Lit() { return 0x500000006; }
CD a=Mk(3);
"%d %d %d\n",a.date,a.time,Mk(4).date;
U0 F() { CD b=Lit(); I64 x=Mk(2); Mk(1); "%d %d %X %X\n",b.date,b.time,x,Mk(9)-Lit; }
F;
U0 G() { CD v; v=Lit; I64 x=v, y; y=v; "%X %X\n",x,y; }
G;
