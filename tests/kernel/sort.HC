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
//Widths other than 8 take QSort2b's MemCpy path.
class CRec { I64 key; U8 name[8]; };
I64 ByKey(CRec *x, CRec *y) { return x->key - y->key; }
CRec r[6];
I64 keys[6] = {40, -2, 17, 40, 0, 8};
for (i = 0; i < 6; i++) {
  r[i].key = keys[i];
  StrPrint(r[i].name, "n%d", keys[i]);
}
QSort(r, 6, sizeof(CRec), &ByKey);
for (i = 0; i < 6; i++) "%d:%s ", r[i].key, r[i].name;
"\n";
I64 ByByte(U8 *x, U8 *y) { return *x - *y; }
U8 b[16];
StrCpy(b, "holyc templeos");
QSort(b, StrLen(b), 1, &ByByte);
"[%s]\n", b;
