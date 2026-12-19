I64 PlusOne(I64 x) { return x + 1; }
I64 CallPointer(I64 n) { I64 (*p)(I64) = &PlusOne; return p(n); }
I64 AddPair(I64 a, I64 b) { return a + b; }
I64 CallBinaryPointer(I64 a, I64 b) { I64 (*p)(I64, I64) = &AddPair; return p(a, b); }
"%d\n", CallPointer(41);
"%d\n", CallBinaryPointer(20, 22);
U0 VariadicTarget(I64 fixed, ...) { "%d %d\n", fixed, argc; }
U0 CallVariadicPointer() { U0 (*p)(I64, ...) = &VariadicTarget; p(5, 6, 7); }
CallVariadicPointer;
class Small { I32 value; };
U0 AggregateTarget(Small item) { "%d\n", item.value; }
U0 CallAggregatePointer() { Small item; item.value = 42; U0 (*p)(Small) = &AggregateTarget; p(item); }
CallAggregatePointer;
