// Metadata after a class member, as in TempleOS's Demo/ClassMeta.HC. It takes no room.
#define RED 4
U0 RankOut(I64 i) { "%d", i; }
class Test {
  I64 age print_str "%2d" dft_val 38 percentile 54.20, b dft_val (1, 2);
  I32 color dft_val RED;
  U8 c[4] format "x" "y";
  I64 rank print_str "%1d" dft_val 6/2 output_fun &RankOut;
};
Test t;
t.rank = 7;
"%d %d %d %d\n", sizeof(Test), offset(Test.b), offset(Test.rank), t.rank;
