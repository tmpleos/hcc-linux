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
//Task symbol table: frame pointers, define lists and deletion.
FramePtrAdd("depth", 5);
"frame: %d %d\n", FramePtr("depth"), FramePtr("absent");
"set: %d %d\n", FramePtrSet("depth", 9), FramePtr("depth");
"type %d val %d\n", HashTypeNum(HashFind("depth", Fs->hash_table, HTT_FRAME_PTR)) == HTt_FRAME_PTR,
	HashVal(HashFind("depth", Fs->hash_table, HTT_FRAME_PTR));
"del: %d %d %d\n", FramePtrDel("depth"), FramePtr("depth"), FramePtrDel("depth");
"null: %d %d\n", HashTypeNum(NULL), HashVal(NULL);
CHashTable *t2 = HashTableNew(16);
"added: %d\n", HashLstAdd("Red\0@Crimson\0Green\0Blue\0", HTT_FRAME_PTR, t2);
U8 *colors[4] = {"Red", "Crimson", "Green", "Blue"};
for (i = 0; i < 4; i++)
  "%s=%d ", colors[i], HashVal(HashFind(colors[i], t2, HTT_FRAME_PTR));
"\n";
HashTableDel(t2);
"done\n";
