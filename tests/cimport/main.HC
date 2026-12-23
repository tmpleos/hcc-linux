// C functions called from HolyC: every kind of argument and result.
class Div { I32 quot, rem; };
extern "C" I32 aligned();
extern "C" I8 neg8();
extern "C" I16 neg16();
extern "C" I32 neg32();
extern "C" U8 u8v();
extern "C" U32 u32v();
extern "C" F64 mix(I64 a,F64 b,I64 c,F64 d,I64 e,F64 f,I64 g,F64 h,I64 i,F64 j,I64 k,
      F64 l,I64 m,F64 n,I64 o,F64 p,I64 q,F64 r,F64 s,F64 t);
extern "C" F64 vsum(I32 n,...);
extern "C" I32 narrow_args(I8 a,I16 b,U8 c=7);
extern "C" U0 clobber();
extern "C" U0 use_heap();
extern "C" F64 cos(F64 x);
extern "C" I64 strlen(U8 *s);
extern "C" I64 strlen(U8 *s); // as when a header is read twice
extern "C" "strlen" I64 CLen(U8 *s);
extern "C" "toupper" I32 ToUpper(I32 c); // instead of the built-in one
extern "C" I32 printf(U8 *fmt,...);
extern "C" I32 snprintf(U8 *buf,I64 size,U8 *fmt,...);
extern "C" U8 *getenv(U8 *name);
extern "C" U0 *memset(U8 *p,I32 c,I64 n);

I64 Live(I64 a,I64 b,F64 x)
{ // Values kept in registers across C calls.
  I64 c=a*3,d=b*5,e=a+b,f=a-b,g=a*b,i;
  F64 y=x*2,z=x+1;
  for (i=0;i<3;i++) {
    clobber;
    c+=d;
    y+=z;
  }
  return c+d+e+f+g+ToI64(y*10)+i;
}
I64 Aligned1(I64 a) { return a*0+aligned; }
I64 Aligned2(I64 a,I64 b) { return (a+b)*0+aligned; }

U0 Main()
{
  U8 buf[64],*p=MAlloc(5000);
  I64 i,sum=0;
  F64 (*fp)(F64 x)=&cos;
  Div div;
  MemSet(p,7,5000);
  use_heap;
  for (i=0;i<5000;i++)
    sum+=p[i];
  Free(p);
  "heap %d\n",sum;
  "results %d %d %d %d %d\n",neg8,neg16,neg32,u8v,u32v;
  "arguments %.1f %d %d\n",mix(1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20),
        narrow_args(-1,-2),narrow_args(0x1FF,0x1FFFE,0x107);
  "variadic %.2f %.2f %.2f\n",vsum(0),vsum(1,1,.5),
        vsum(10,1,.5,2,.5,3,.5,4,.5,5,.5,6,.5,7,.5,8,.5,9,.5,10,.5);
  "kept %d\n",Live(11,7,1.5);
  "aligned %d %d %d\n",Aligned1(1),Aligned2(1,2),1+aligned;
  "nested %d\n",strlen("abc")+CLen("hello")*strlen("xy");
  "pointer %.3f\n",fp(0.0)+cos(cos(0.0));
  "upper %c\n",ToUpper('q');
  snprintf(buf,64,"%d|%s|%.2f|%ld",42,"str",2.5,-9);
  "%s\n",buf;
  memset(&div,1,sizeof(Div));
  "class %X\n",div.rem;
  "%s %d %s\n",getenv("HCC_CIMPORT"),ArgC,ArgV(1);
  try {
    clobber;
    throw('ABC');
  } catch
    "caught\n";
}
Main;
printf("C's buffer is written %s, %.1f","at the end",1.5);
