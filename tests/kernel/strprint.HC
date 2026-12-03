// TempleOS's own StrPrint (Kernel/StrPrint.HC), not hcc's built-in formatter.
U8 buf[256];
U0 P(U8 *fmt, I64 a=0, I64 b=0, I64 c=0)
{
  StrPrint(buf, fmt, a, b, c);
  "[%s]\n", buf;
}
P("%d %d", 42, -42);
P("%5d|%-5d", 7, 7);
P("%05d", -7);
P("%X %x", 255, 0xBEEF);
P("%b %o", 5, 8);
P("%,d", 1234567);
P("%u", -1);
P("%s|%10s|%-6s|", "temple", "os", "HC");
P("%c%c", 'H', 'C');
P("%h3d", 1234567);
P("%h?d", 123456789);
P("%h*c", 3, '.');
P("100%%");
U8 *m = MStrPrint("%s %d", "malloc'd", 7);
"[%s]\n", m;
StrPrint(buf, "a=%d", 1);
CatPrint(buf, ", b=%d", 2);
"[%s]\n", buf;
//Escaping formats and dates.
P("%Q", "a\"b\\c\n$$d");
P("%q", "a\\\"b\\\\c\\n");
CDate cdt = Str2Date("12/03/2026");
P("%D %T", cdt, cdt);
U8 *s = MPrintQ("tab\there", 0);
U8 *u = MPrintq(s, 0);
"[%s] %d\n", s, StrCmp(u, "tab\there");
