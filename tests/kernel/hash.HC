// Kernel/KHashA.HC (hand-written TempleOS assembly) and KHashB.HC.
"HashStr: %d %d %d\n", HashStr("TempleOS"), HashStr("HolyC"), HashStr("");
CHashTable *t = HashTableNew(64);
U8 *names[4] = {"Terry", "Davis", "Temple", "OS"};
I64 i;
for (i = 0; i < 4; i++) {
  CHashGeneric *h = CAlloc(sizeof(CHashGeneric));
  h->str = names[i];
  h->type = HTT_FRAME_PTR;
  h->user_data0 = 100 + i;
  HashAdd(h, t);
}
for (i = 3; i >= 0; i--) {
  CHashGeneric *f = HashFind(names[i], t, HTT_FRAME_PTR);
  "%s -> %d\n", f->str, f->user_data0;
}
"missing: %d\n", HashFind("Linux", t, HTT_FRAME_PTR);
"wrong type: %d\n", HashFind("Terry", t, HTT_GLBL_VAR);
