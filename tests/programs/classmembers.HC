U16i union U16 { I8i i8[2]; U8i u8[2]; };
class CThing {
  I64 id, pad;
  U0 (*cb)(I64 x);
  U0 marker;
  union { I64 as_int; U8 bytes[8]; };
  I64 fmt_field format "$$DA,A=\"x\"$$\n";
  I64 pad;
};
U0 Hello(I64 x) { Print("hello %d\n", x); }
CThing t;
t.id = 3;
t.cb = &Hello;
t.as_int = 0x0102;
Print("%d %d %d\n", t.id, t.bytes[0], t.bytes[1]);
Print("%d\n", sizeof(CThing));
(*t.cb)(5);
