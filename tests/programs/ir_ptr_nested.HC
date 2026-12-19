// Nested calls in indirect-call targets and arguments must keep their values alive.
I64 trace = 0;
class Target { I64 (*fn)(I64, I64); };
I64 Mark(I64 digit, I64 value) { trace = trace * 10 + digit; return value; }
I64 Add(I64 a, I64 b) { return a + b; }
I64 Times(I64 a, I64 b) { return a * b; }
Target targets[2];
targets[0].fn = &Add;
targets[1].fn = &Times;
I64 TargetIndex() { return Mark(1, 0); }
I64 NestedArg() { return Mark(2, 20); }
I64 OtherArg() { return Mark(3, 22); }

// The target index call and both arguments execute in source order.
I64 CallNestedTarget() { return targets[TargetIndex()].fn(NestedArg(), OtherArg()); }
I64 result = CallNestedTarget();
"%d %d\n", result, trace;

// A nested indirect call in an argument must preserve the already computed value.
I64 Inner(I64 x) { return x + 5; }
I64 (*inner)(I64) = &Inner;
I64 NestedPointerArg() { return Add(100, inner(Mark(4, 17))); }
result = NestedPointerArg();
"%d %d\n", result, trace;

// Variadic extras are evaluated before fixed arguments; preserve the extra's old local value.
I64 VariadicTarget(I64 fixed, ...) { return fixed * 100 + argv[0]; }
I64 (*variadic)(I64 fixed, ...) = &VariadicTarget;
I64 VariadicSnapshot() { I64 local = 7; I64 value = variadic((local = 5), local); return value * 10 + local; }
"%d\n", VariadicSnapshot();
I64 DirectVariadicSnapshot() { I64 local = 7; I64 value = VariadicTarget((local = 5), local); return value * 10 + local; }
"%d\n", DirectVariadicSnapshot();
