// Command-line arguments and environment.
// Build it, then pass arguments:
//   hcc build args.HC -o args
//   ./args one "two words"
// (with "hcc run" only the program name is visible)
I64 i;
"%d argument(s)\n", ArgC;
for (i = 0; i < ArgC; i++)
  "  [%d] %s\n", i, ArgV(i);
U8 *home = GetEnv("HOME");
if (home) "HOME = %s\n", home;
