I64 Bits(I64 n,I64 mask)
{
  I64 j,s=0;
  for (j=0;j<n;j++) {
    if (j&8) s+=j;
    if (j&mask) s^=j;
    if (!(j&255)) s--;
  }
  return s;
}

// Driver
"%d\n",Bits(200000000,4);
