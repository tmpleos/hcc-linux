/* switch: fallthrough, ranges, auto-numbered case:, default, break/continue */
U0 Describe(I64 n) {
  switch (n) {
    case 0:
      "zero";
      break;
    case 1:
    case 2:
      "one-or-two";
      break;
    case 3...9:
      "small";
    case 10:                 /* 3...9 falls through to here */
      "(ten-ish)";
      break;
    case -1:
      "minus-one";
      break;
    default:
      "big";
  }
  "\n";
}
for (I64 i = -2; i <= 12; i++) { "%d: ", i; Describe(i); }

/* auto-numbered cases count up from 0 */
for (I64 i = 0; i < 4; i++) {
  switch (i) {
    case: "a"; break;
    case: "b"; break;
    case: "c"; break;
    default: "?"; break;
  }
}
"\n";

/* no default: no match skips the whole switch; continue targets the loop */
I64 total = 0;
for (I64 i = 0; i < 6; i++) {
  switch (i % 3) {
    case 0: continue;
    case 1: total += 10; break;
  }
  total += 1;
}
"%d\n", total;

/* nested switches and char cases */
U8 *s = "a1 b?";
while (*s) {
  switch (*s) {
    case 'a'...'z':
      switch (*s) { case 'a': "<A>"; break; default: "<letter>"; }
      break;
    case '0'...'9': "<digit>"; break;
    case ' ': "<sp>"; break;
    default: "<other>";
  }
  s++;
}
"\n";
