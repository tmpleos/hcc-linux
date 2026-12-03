// Kernel/QSort.HC with HolyC compare callbacks.
I64 Asc(I64 a, I64 b) { return a - b; }
I64 Desc(I64 a, I64 b) { return b - a; }
I64 a[10] = {5, -3, 99, 0, 42, 7, 7, -100, 13, 1};
I64 i;
QSortI64(a, 10, &Asc);
for (i = 0; i < 10; i++) "%d ", a[i];
"\n";
QSortI64(a, 10, &Desc);
for (i = 0; i < 10; i++) "%d ", a[i];
"\n";
I64 ByStr(U8 **x, U8 **y) { return StrCmp(*x, *y); }
U8 *w[5] = {"pear", "apple", "fig", "kiwi", "banana"};
QSort(w, 5, sizeof(U8 *), &ByStr);
for (i = 0; i < 5; i++) "%s ", w[i];
"\n";
