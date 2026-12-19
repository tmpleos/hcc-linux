U0 RoundTrip()
{
  F64 source=3.25, result=0;
  asm {
    FLD U64 [rbp-8]
    FADD U64 [rbp-8]
    FSTP U64 [rbp-16]
  }
  "%.2f\n",result;
}

RoundTrip();
