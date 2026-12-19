// GrUpdateTextBG-style stores through register-bound pointers can alias frame slots.
I64 StorePixels(I64 *base, I64 stride, I64 color)
{
  I64 reg RSI *dst=base, reg R12 step=stride, reg R13 c=color;
  asm {
    MOV U64 [RSI],R13
    ADD RSI,R12
    MOV U64 [RSI],R13
  }
  return base[0]+base[stride/8];
}

I64 StoreOwnFrame()
{
  I64 x=3;
  I64 reg RSI *dst=&x, reg R13 c=9;
  asm { MOV U64 [RSI],R13 }
  return x;
}

I64 ExchangeSecondOperand()
{
  I64 x=3;
  I64 reg RSI *dst=&x, reg R13 c=9;
  asm { XCHG R13,U64 [RSI] }
  return x;
}

I64 StoreIntoFrame()
{
  I64 slots[3];
  slots[0]=1;
  slots[1]=2;
  slots[2]=3;
  I64 result=StorePixels(slots,8,7);
  return result+slots[0]+slots[1]+slots[2];
}

"%d %d %d\n",StoreIntoFrame(),StoreOwnFrame(),ExchangeSecondOperand();
