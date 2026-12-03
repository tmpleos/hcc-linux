I64 calls=0;
I64 a[3];
I64 F() { calls++; return 1; }
U0 Run()
{
  I64 *p=a;
  a[1]=10;
  a[F()]+=5;
  "%d %d\n",a[1],calls;
  *p++|=2;
  *p++|=1;
  "%d %d %d\n",a[0],a[1],p-a;
}
Run;
