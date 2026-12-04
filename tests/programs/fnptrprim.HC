// A primitive-class parameter of a call through a function pointer takes an integer.
class W { U16 a,b; };
U32 class C { W c0,c1; };
class T { I32 c; };
U0 L(I64 a,C col) { "%d %X\n",a,col.c0.a+col.c1.a<<16; }
class D { U0 (*m)(I64 a,C col); };
U0 P(U0 (*g)(I64 a,C col)) { T t; t.c=0x20001; (*g)(3,t.c); g(4,0x40003); }
U0 M() {
  T t; D d; C v;
  U0 (*f)(I64 a,C col)=&L;
  t.c=0x60005; v=t.c; d.m=&L;
  L(1,t.c); (*f)(2,t.c); P(&L); d.m(5,v); (&L)(6,t.c);
}
M;
T g; g.c=0x80007;
U0 (*h)(I64 a,C col)=&L; (*h)(7,g.c);
