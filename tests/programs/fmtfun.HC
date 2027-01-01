// `%p` and `%P` print an address in a function as its name and offset.
U0 Alpha() { }
I64 Beta(I64 a) { return a; }
I64 x;
"[%p] [%P] [%,p]\n", &Alpha, &Alpha + 1, &Beta;
"[%16p] [%-16p] [%-9,p]\n", &Beta, &Beta, &Beta;
"[%10tp] [%4,tp]\n", &Alpha, &Alpha;
"[%p] [%p] [%,p]\n", 0, 0x1F, 255;
"%d\n", StrLen(MStrPrint("%p", &x)) > 2 && *MStrPrint("%p", "text") != '&';
U0 Alpha() { Beta(1); }
"[%p]\n", &Alpha;
