U8 *a = MAlloc(32);
StrCpy(a, "Templ");
StrCpy(a + StrLen(a), "eOS");
"%s %d\n", a, StrLen(a);
U8 *b = CAlloc(8);
MemSet(b, 'x', 3);
MemCpy(b + 3, "yz", 3);
"%s %d %d\n", b, StrCmp(a, "TempleOS"), StrCmp("a", "b") < 0;
Free(a);
