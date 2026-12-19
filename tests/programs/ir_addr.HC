// Address-taken locals live in stable IR frame slots and alias pointer loads/stores.
I64 LocalAlias()
{
  I64 x = 1;
  I64 *p = &x;
  *p = 7;
  x++;
  return *p + x;
}
I64 Repoint()
{
  I64 x = 3;
  I64 y = 9;
  I64 *p = &x;
  p = &y;
  *p += x;
  return x * 10 + y;
}
"%d %d\n", LocalAlias(), Repoint();
I64 ParamAlias(I64 x)
{
  I64 *p = &x;
  *p = 11;
  return x;
}
"%d\n", ParamAlias(2);
