class Pair { I64 first, second; };

I64 LocalArrayInit()
{
  I64 values[3] = {10, 20, 30};
  return values[0] + values[1] * 2 + values[2] * 3;
}

I64 LocalClassCopy()
{
  Pair original = {7, 11};
  Pair copy = original;
  copy.first += 3;
  return original.first * 100 + original.second * 10 + copy.first + copy.second;
}

I64 PairValue(Pair value)
{
  return value.first * 10 + value.second;
}

I64 CallPairValue()
{
  Pair value = {4, 9};
  return PairValue(value);
}

"%d %d %d\n", LocalArrayInit(), LocalClassCopy(), CallPairValue();
