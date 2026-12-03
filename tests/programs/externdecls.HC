extern I64 shared_total;
extern I64 AddTo(I64 a, I64 b=1);
_intern IC_FAKE I64 Fake(I64 x);
public argpop extern I64 Other(I64 a);
I64 shared_total = 40;
I64 AddTo(I64 a, I64 b=1) { return a + b; }
class CBox { I64 n; U8 str[1]; $$=24; };
Print("%d %d %d\n", shared_total, AddTo(1), sizeof(CBox));
Print("%d\n", offset(CBox.str));
