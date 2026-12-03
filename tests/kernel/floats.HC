// Float formats of TempleOS's StrPrint, with TempleOS's x87-style rounding (halves to even).
U8 buf[256];
U0 F(U8 *fmt, F64 d)
{
  StrPrint(buf, fmt, d);
  "[%s]\n", buf;
}
F("%f", 3.14159);
F("%f", 2.5);
F("%f", 3.5);
F("%.3f", 3.14159);
F("%8.2f", -1.005);
F("%.4f", 0.0001);
F("%e", 12345.678);
F("%e", 0.000123);
F("%g", 0.5);
F("%g", 1234.5);
F("%n", 3e8);
F("%.2f", 1e18);
