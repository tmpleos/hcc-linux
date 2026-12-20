// Build as a shared library and call it from C or Python:
//   hcc build --shared lib.HC -o libmy.so
I64 Fib(I64 n) {
  if (n < 2) return n;
  return Fib(n - 1) + Fib(n - 2);
}

F64 Mean(F64 *xs, I64 n) {
  F64 s = 0;
  I64 i;
  for (i = 0; i < n; i++) s += xs[i];
  return s / n;
}
