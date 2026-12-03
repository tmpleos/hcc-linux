class CGl
{
  I64 a;
  F64 b;
} *gl=MAlloc(sizeof(CGl)),*gl2;
gl->a=7;
gl->b=1.5;
gl2=gl;
"%d %5.2f\n",gl2->a,gl2->b;
