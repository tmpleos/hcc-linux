// `U0 *`, an untyped address: results, parameters, globals and locals.
U0 *Same(U0 *a) { return a; }
U0 *g=5;
U0 Show()
{
  I64 x=42;
  U0 *q=Same(&x);
  I64 *p=q;
  "%d %d\n",*p,g;
}
Show;
"%d\n",Same(7);
