CCmpGlbls cmp;
CUAsmGlbls uasm;
CDocEntry *DocPutLine(CDoc *doc,CDocEntry *doc_e) {return 0;}
U0 FixSet(U8 *filename,I64 line) {}
Bool IsRaw() {return 0;}
U0 PutFileLink(U8 *filename,U8 *full_name=NULL, I64 line=0,Bool plain_text=FALSE) {}
U0 PrintWarn(U8 *fmt,...) {}
Bool Raw(Bool val) {return 0;}
U0 PrintErr(U8 *fmt,...) {}
U0 HashDel(CHashSrcSym *tmph) {}
I64 LinkedLstSize(U8 **_lst) {return 0;}
I64 DocSize(CDoc *doc) {return 0;}
U8 *Doc2PlainText(CDoc *doc,CDocEntry *doc_e) {return 0;}
U8 *MStrPrint(U8 *fmt,...) {return 0;}
CQueVectU8 *QueVectU8New(I64 min_idx=0) {return 0;}
I64 StrOcc(U8 *src, U8 ch) {return 0;}
U0 QueVectU8Put(CQueVectU8 *v,I64 idx,U8 ch) {}
I64 QueVectU8Get(CQueVectU8 *v,I64 idx) {return 0;}
U0 QueVectU8Del(CQueVectU8 *v) {}
U0 DocLoad(CDoc *doc,U8 *src2,I64 size) {}
F64 Pow10I64(I64 i) {return 0;}
U0 HashSrcFileSet(CCmpCtrl *cc, CHashSrcSym *h,I64 line_num_offset=0) {}
I64 HashTypeNum(CHash *tmph) {return 0;}
CDocEntry *DocPrint(CDoc *doc=NULL,U8 *fmt,...) {return 0;}
U0 DocBinsValidate(CDoc *doc) {}
Bool DocWrite(CDoc *doc,Bool prompt=FALSE) {return 0;}
Bool PutSrcLink(U8 *addr,I64 cnt=1,U8 *buf=NULL) {return 0;}
Bool IsDbgMode() {return 0;}
U0 QueDel(CQue *head,Bool querem=FALSE) {}
I64 LstMatch(U8 *needle, U8 *haystack_lst,I64 flags=0) {return 0;}
U0 HashTableDel(CHashTable *table) {}
U64 CeilU64(U64 num,U64 to) {return 0;}
U0 HashAddAfter(CHash *tmph, CHash *pred,CHashTable *table) {}
U8 *StrPrintJoin(U8 *dst,U8 *fmt,I64 argc,I64 *argv) {return 0;}
U8 *DirFile(U8 *dirname,U8 *name=NULL,U8 *_extension=NULL) {return 0;}
U8 *DirCur(CTask *task=NULL,CTask *mem_task=NULL) {return 0;}
U0 RawDr(CTask *task=NULL) {}
U0 SysSymImportsResolve(U8 *sptr,I64 ld_flags=0) {}
U8 *ExtChg(U8 *filename,U8 *extension) {return 0;}
I64 ExeCmdLine(CCmpCtrl *cc) {return 0;}
I64 LastFun(I64 argc,I64 *argv) {return 0;}
CHeapCtrl *MHeapCtrl(U8 *src) {return 0;}
U0 QSort(U8 *base,I64 num, I64 width, I64 (*fp_compare)(U8 *e1,U8 *e2)) {}
