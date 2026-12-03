class T { I64 rsp; U8 name[8]; };
T t;
I64 slot[2];
t.rsp = &slot[0];
*t.rsp = 42;
U8 *p = &t.name;
"%d %d\n", slot[0], p == t.name;
