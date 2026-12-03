"%d %d %d\n", StrICmp("abc", "ABC"), StrNCmp("abcd", "abxx", 2), StrNICmp("abcd", "ABxx", 3) < 0;
U8 *h = "Hello World";
"%s|%s|%d\n", StrMatch("World", h), StrIMatch("WORLD", h), StrMatch("zz", h);
