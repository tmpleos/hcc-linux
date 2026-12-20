// Error handling with throw / try / catch.
U0 Check(I64 x) {
  if (x < 0) throw('Neg');
  "ok %d\n", x;
}

try {
  Check(3);
  Check(-1);
  Check(5);          // not reached
} catch {
  "caught, code = 0x%X\n", except_ch;
}
"done\n";
