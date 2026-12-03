// Kernel/StrScan.HC: text to numbers.
U8 *end;
"%d\n", Str2I64("12345");
"%d\n", Str2I64("-77");
"%d\n", Str2I64("0x1F");
"%d\n", Str2I64("ff", 16);
"%d\n", Str2I64("101", 2);
"%d ", Str2I64("42abc", 10, &end); "rest=%s\n", end;
U8 out[64];
StrPrint(out, "%.6f", Str2F64("3.25"));
"%s\n", out;
StrPrint(out, "%.6f", Str2F64("-0.125e2"));
"%s\n", out;
