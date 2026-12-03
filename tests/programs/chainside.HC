/* A middle operand with side effects in a chained comparison is evaluated once (ACFill.HC) */
I64 calls=0;
I64 Mid(I64 v) { calls++; return v; }
F64 FMid(F64 v) { calls++; return v; }

U0 Fill(I64 n, I64 cnt)
{
  if (0<=--n<cnt)
    "in %d\n",n;
  else
    "out %d\n",n;
}

U0 Main()
{
  I64 i;
  Fill(3,5); Fill(0,5); Fill(6,5);
  i=1<Mid(2)<3; "%d %d\n",i,calls;
  i=1<Mid(5)<3; "%d %d\n",i,calls;
  i=1<Mid(2)<Mid(3)<4; "%d %d\n",i,calls;
  i=1.0<FMid(1.5)<2.0; "%d %d\n",i,calls;
  i=5;
  "%d %d\n",0<i++<=5,i;
  "%d %d\n",0<i++<=5,i;
}
Main;
"%d\n",0<Mid(2)<3;
"%d\n",calls;
