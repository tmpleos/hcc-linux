class T { U8 a,pad[3],b; U8 *n; } t={1,2,3,4,5,"x"};
"%d %d %d %d %d %s\n", t.a, t.pad[0], t.pad[2], t.b, 0, t.n;
