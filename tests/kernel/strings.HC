// Kernel/StrA.HC and StrB.HC string utilities.
U8 *s = StrNew("  Hello,   TempleOS  ");
"[%s]\n", StrUtil(StrNew(s), SUF_REM_LEADING | SUF_REM_TRAILING);
"[%s]\n", StrUtil(StrNew(s), SUF_SINGLE_SPACE);
"[%s]\n", StrUtil(StrNew("MiXeD"), SUF_TO_UPPER);
"[%s]\n", StrUtil(StrNew("MiXeD"), SUF_TO_LOWER);
"occ=%d\n", StrOcc("banana", 'a');
"find=%s\n", StrFind("ple", "TempleOS");
"ifind=%s\n", StrFind("PLE", "TempleOS", SFF_IGNORE_CASE);
"wild=%d %d %d\n", WildMatch("Kernel.HC", "*.HC"), WildMatch("Kernel.HH", "*.HC"), WildMatch("abc", "a?c");
U8 *lst = "Zero\0One\0Two\0Three\0";
"sub=%s match=%d miss=%d\n", LstSub(2, lst), LstMatch("Three", lst), LstMatch("Four", lst);
U8 dst[64];
U8 *src = StrNew("key=value");
StrFirstRem(src, "=", dst);
"first=[%s] rest=[%s]\n", dst, src;
"[%s]\n", Tabs2Spaces("a\tb");
