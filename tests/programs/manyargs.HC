I64 Sum9(I64 a, I64 b, I64 c, I64 d, I64 e, I64 f, I64 g, I64 h, I64 i)
{
  return a + 2*b + 3*c + 4*d + 5*e + 6*f + 7*g + 8*h + 9*i;
}
U8 Pick(I64 a, I64 b, I64 c, I64 d, I64 e, I64 f, U8 g, I64 h=7)
{
  return g + h;
}
I64 (*fp)(I64 a, I64 b, I64 c, I64 d, I64 e, I64 f, I64 g, I64 h, I64 i) = &Sum9;
"%d\n", Sum9(1,2,3,4,5,6,7,8,9);
"%d\n", Sum9(1,1,1,1,1,1,1,1,Sum9(0,0,0,0,0,0,0,0,1));
"%d\n", Pick(0,0,0,0,0,0,300);
"%d\n", fp(9,8,7,6,5,4,3,2,1);
