// A program with its own versions of names the library uses itself.
I64 StrLen(U8 *s) { return 1000; }
F64 Round(F64 x) { return -1.0; }
U8 *Define(I64 x) { return "mine"; }
class CDate { I64 y; };
class CQue { I64 z; };
I64 Seed = 7, Min = 3;
I64 Now() { return 5; }
U0 F(I64 Max) { I64 Arg = Max + Min; "%d %d %d\n", Arg, Now, Seed; }
CDate d; d.y = 9;
F(4);
"%5.2f %,d %s %d %s\n", 2.345, 1234567, "abc", d.y, Define(1);
"%D %S\n", 719527 << 32, "ST_OFF_ON";
"%d\n", StrLen("abc");
