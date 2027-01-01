// Minimal stand-ins for kernel functions/state, used with the real KernelA/B/C.HH. Not the real TempleOS definitions.
I64 GetChar(I64 *scan_code = NULL, Bool echo = TRUE, Bool raw_cursor = FALSE) { return 0; }
U0 DbgHelp() { }
I64 PopUp(U8 *buf,CTask *parent=NULL,CTask **_pu_task=NULL) {return 0;}
F64 *pow10_I64;
// RDTSC is available in Linux user space. The real input handlers and
// HolySpirit.HC must see changing timestamps, not a constant stand-in.
I64 GetTSC()
{
  I64 reg R15 ticks=0;
  asm {
    RDTSC
    SHL RDX,32
    OR RAX,RDX
    MOV R15,RAX
  }
  return ticks;
}
// No hardware ports, but for the PC's speaker and clock chip. Snd() loads the timer chip's channel 2
// with the wave's period through port 0x42, low byte first, and gates it with port 0x61's low two
// bits. fp_linux_spkr gets the period in ticks of SYS_TIMER_FREQ, 0 for silence. Clock chip: port 0x70 selects a register and 0x71 reads it.
// Selecting the seconds, which KDate.HC reads first, fills them all in (LinuxBoot.HC).
I64 linux_rtc_reg=0;
U8 linux_rtc[128];
U0 (*fp_linux_rtc)()=NULL;
I64 linux_spkr_gate=0,linux_spkr_period=0,linux_spkr_lo=-1;
U0 (*fp_linux_spkr)(I64 period)=NULL;
// SysTimerRead() latches the chip's channel 0 and reads it at port 0x40, low byte first. It counts down
// from SYS_TIMER0_PERIOD in each jiffy. fp_linux_timer returns the count (LinuxBoot.HC).
I64 (*fp_linux_timer)()=NULL;
I64 linux_timer_cnt=0;
I64 InU8(I64 port)
{
  if (port==0x71)
    return linux_rtc[linux_rtc_reg];
  if (port==0x61)
    return linux_spkr_gate;
  if (port==0x40) {
    I64 res=linux_timer_cnt&0xFF;
    linux_timer_cnt>>=8;
    return res;
  }
  return 0;
}
U0 OutU8(I64 port, I64 val)
{
  if (port==0x70) {
    linux_rtc_reg=val&0x7F;
    if (!linux_rtc_reg && fp_linux_rtc)
      (*fp_linux_rtc)();
  } else if (port==0x43 && !(val&0xF0)) {
    if (fp_linux_timer)
      linux_timer_cnt=(*fp_linux_timer)();
  } else if (port==0x43)
    linux_spkr_lo=-1;
  else if (port==0x42 && linux_spkr_lo<0)
    linux_spkr_lo=val&0xFF;
  else if (port==0x42 || port==0x61) {
    if (port==0x61)
      linux_spkr_gate=val&0xFF;
    else {
      linux_spkr_period=linux_spkr_lo|(val&0xFF)<<8;
      linux_spkr_lo=-1;
    }
    if (fp_linux_spkr) {
      if (linux_spkr_gate&3==3)
	(*fp_linux_spkr)(linux_spkr_period);
      else
	(*fp_linux_spkr)(0);
    }
  }
}
U8 *DocSave(CDoc *doc, I64 *_size=NULL) { return NULL; }
//An in-memory disk: FileWrite stores a copy under the exact name, FileRead returns a new copy.
U8 *mem_file_name[8],*mem_file_data[8];
I64 mem_file_size[8];
I64 MemFileFind(U8 *filename)
{
  I64 i;
  for (i=0;i<8;i++)
    if (mem_file_name[i] && !StrCmp(mem_file_name[i],filename))
      return i;
  return -1;
}
U8 *FileRead(U8 *filename, I64 *_size=NULL, I64 *_attr=NULL)
{
  I64 i=MemFileFind(filename),size=0;
  U8 *res=NULL;
  if (i>=0) {
    size=mem_file_size[i];
    res=MAlloc(size+1);
    MemCpy(res,mem_file_data[i],size);
    res[size]=0;
  }
  if (_size) *_size=size;
  if (_attr) *_attr=0;
  return res;
}
U8 *DefineSub(I64 sub, U8 *dname) { return NULL; }
U0 StrPrintFunSeg(U8 *buf, I64 addr, I64 field_len, I64 flags) { }
U0 PutS(U8 *st) { "%s", st; }
U0 throw(I64 ch=0,Bool no_log=FALSE) { no_log=no_log; throw(ch); }
U0 PutChars(U64 ch) { U8 buf[9]; I64 i = 0; while (ch) { buf[i++] = ch & 255; ch >>= 8; } buf[i] = 0; "%s", buf; }
I64 Caller(I64 num=1) { return 0; }
I64 DefineMatch(U8 *needle, U8 *haystack_lst_dname, I64 flags=0) { return -1; }
U0 Yield() { }
Bool FarCall32(U8 *fp_addr) { return FALSE; }
U0 MPInt(U8 num,I64 cpu_num=1) { }
U0 AdamErr(U8 *fmt,...) { }
Bool LBEqu(U8 *bit_field,I64 bit,Bool val) { return 0; }
CScrnCastGlbls scrncast;
U8 *ACAlloc(I64 size) { return CAlloc(size); }
U0 QueIns(CQue *entry, CQue *pred) { CQue *n = pred->next; entry->last = pred; entry->next = n; pred->next = entry; n->last = entry; }
U0 QueRem(CQue *entry) { CQue *p = entry->last, *n = entry->next; p->next = n; n->last = p; }
U0 QueInit(CQue *head) { head->next = head; head->last = head; }
U8 *AStrNew(U8 *buf) { return StrNew(buf); }
U0 VGAFlush() { }
I64 CallExtStr(U8 *name,...) { return 0; }
CProgress sys_progresses[PROGRESS_BARS_NUM];
U0 SaveExceptRegs(CExcept *t) { }
U0 AdamLog(U8 *fmt,...) { }
U0 TestExcept() { }
U0 TakeExcept() { }
U0 Panic(U8 *msg=NULL,I64 msg_num=0,Bool panic=TRUE) { }
U0 Msg(I64 msg_code,I64 arg1,I64 arg2,I64 flags=0) { }
U0 TaskRstAwaitingMsg(CTask *task=NULL) { }
U0 DrvsRelease() { }
U0 BlkDevsRelease() { }
I64 FlushMsgs(CTask *task=NULL) { return 0; }
U0 ArcEntryGet(CArcCtrl *c) { }
U0 BFieldOrU32(U8 *bit_field, I64 bit, U32 pattern) { }
U32 BFieldExtU32(U8 *bit_field, I64 bit, I64 size) { return 0; }

I64 HashStr(U8 *st) { return 0; }
CHash *HashFind(U8 *needle_str, CHashTable *haystack_table, I64 mask, I64 instance=1) { return NULL; }
CHash *HashSingleTableFind(U8 *needle_str, CHashTable *haystack_table, I64 mask, I64 instance=1) { return NULL; }
CHash **HashBucketFind(U8 *needle_str, CHashTable *haystack_table) { return NULL; }
U0 HashAdd(CHash *tmph, CHashTable *table) { }
Bool HashRemDel(CHash *tmph, CHashTable *table, I64 instance=1) { return FALSE; }
Bool ChkCodePtr(U8 *ptr) { return TRUE; }
U8 *Define(U8 *dname) { return NULL; }
Bool TaskValidate(CTask *task) { return TRUE; }
U8 *SYS_IDLE_PT;
Bool EdLiteFileLine(U8 *fl_file_line, I64 edf_dof_flags=0) { return FALSE; }
Bool Ed(U8 *link_st, I64 edf_dof_flags=0) { return FALSE; }
I64 *MemPageTable(U8 *a) {return NULL;}
I64 _RET;
U8 *Ui(U8 *buf,I64 *_rip,I64 seg_size=64,I64 *_jmp_dst=NULL,Bool just_ins=FALSE) {return NULL;}
I64 GetS(U8 *buf,I64 size,Bool allow_ext=TRUE) {return 0;}
Bool Suspend(CTask *task=NULL,Bool state=TRUE) {return 0;}
U0 Exit() {}
I64 (**ext)(...);
I64 CallExtNum(I64 num,...) {return 0;}
U8 *U(U8 *rip,I64 cnt=20,I64 seg_size=64) {return NULL;}
U0 UserTaskCont() {}
U0 SysHlt() {}
I64 GetRAX() {return 0;}
U0 RawPutChar(I64 ch) {}
I64 GetKey(I64 *_scan_code=NULL,Bool echo=FALSE,Bool raw_cursor=FALSE) {return 0;}
I64 FileWrite(U8 *filename, U8 *fbuf,I64 size,I64 cdt=0,I64 attr=0)
{
  I64 i=MemFileFind(filename);
  if (i<0) {
    for (i=0;i<8 && mem_file_name[i];i++);
    if (i==8) return 0;
    mem_file_name[i]=StrNew(filename);
  }
  Free(mem_file_data[i]);
  mem_file_data[i]=MAlloc(size);
  MemCpy(mem_file_data[i],fbuf,size);
  mem_file_size[i]=size;
  return 1;
}
U8 *MAllocIdent(U8 *src,CTask *mem_task=NULL) {return 0;}
I64 MSize2(U8 *src) {return 0;}
U0 LinkedLstDel(U8 **_lst) {}
U0 InputFilterTask() {}
U0 G(U8 *ms=INVALID_PTR,CTask *task=NULL) {}
Bool BptS(U8 *addr,CTask *task=NULL,Bool live=TRUE) {return 0;}
CTask *User(U8 *fmt=NULL,...) {return 0;}
Bool BEqu( U8 *bit_field,I64 bit,Bool val) {return 0;}
U0 CPUId( U32 rax,CRAXRBCRCXRDX *res) {}
class CKernelCfgStub
{
  I64 mount_ide_auto_hd_let, mount_ide_auto_cd_let, mem_init_val, heap_init_val, var_init_val;
  I64 opts[16], dsk_cache_size_exp, boot_drv_let;
  U8 *home_dir, *dbg_distro_file;
  I64 dbg_distro_start;
};
CKernelCfgStub *kernel_cfg;
I64 Call(U8 *machine_code) {return 0;}
U8 *ExtDft(U8 *filename,U8 *extension) {return 0;}
U8 *MAllocAligned(I64 size,I64 alignment, CTask *mem_task=NULL,I64 misalignment=0) {return 0;}
U8 *FileNameAbs(U8 *filename,I64 fuf_flags=0) {return 0;}
U8 *FileExtRem(U8 *src,U8 *dst=NULL) {return 0;}
CHashGeneric *HashGenericAdd(U8 *name, I64 type,I64 val=0,I64 u8=0,I64 u16=0,CTask *task=NULL) {return 0;}
U0 ClassMemberLstDel(CHashClass *c) {}
CTask *Spawn(U0 (*fp_addr)(U8 *data),U8 *data=NULL,U8 *task_name=NULL,I64 target_cpu=-1,CTask *parent=NULL,I64 stk_size=0,I64 flags=1<<JOBf_ADD_TO_QUE) {return 0;}
CDoc *DocNew(U8 *filename=NULL,CTask *task=NULL) {return 0;}
U8 *AMAllocIdent(U8 *src) {return 0;}
U8 Let2Let(U8 drv_let=0) {return 0;}
U8 Drv2Let(CDrv *dv=NULL) {return 0;}
Bool Mount2(U8 drv_let,CDoc *_doc,Bool repartition) {return 0;}
U8 *GetStr(U8 *msg=NULL,U8 *dft=NULL,I64 flags=0) {return 0;}
I64 GetI64(U8 *msg,I64 dft=0,I64 lo=I64_MIN,I64 hi=I64_MAX) {return 0;}
U0 DocDel(CDoc *doc) {}
U0 SetRFlags(I64 d) {}
I64 ExePrint(U8 *fmt,...) {return 0;}
U0 SrvCmdLine() {}
Bool Kill(CTask *task,Bool wait=TRUE,Bool just_break=FALSE) {return 0;}
U8 *SysGetStr2(I64) {return 0;}
U0 KeyDevInit() {}
#define ONA_REST (-128)
class CSndRecStub { CSndRecStub *next,*last; F64 time; };
class CSndGlbls { I8 ona; CSndRecStub record_head; };
extern CSndGlbls snd;
U8 *IntFaultHndlrsNew() {return 0;}
extern U64 sys_font_std[256];
extern U64 sys_font_cyrillic[256];
U16 PCIReadU16(I64 bus,I64 dev,I64 fun,I64 rg) {return 0;}
U32 PCIReadU32(I64 bus,I64 dev,I64 fun,I64 rg) {return 0;}
U0 MPHalt() {}
U0 BlkPoolsInit() {}
U0 Mem32DevInit() {}
U0 UncachedAliasAlloc() {}
U0 LoadKernel() {}
U0 TaskDerivedValsUpdate(CTask *task=NULL,Bool update_z_buf=TRUE) {}
U0 SysDefinesLoad() {}
U0 Core0Init() {}
U0 IntInit1() {}
I64 BIOSTotalMem() { return 0;}
U0 RawPrint(I64 mS=100,U8 *fmt,...) {}
U0 IntsInit() {}
U0 IntInit2() {}
U0 BlkDevsInitAll() {}
U0 DskChg(U8 drv_let=0) {}
U0 DrvRep() {}
CBlkDev *Let2BlkDev(U8 drv_let=0,Bool except=TRUE) { return 0;}
U0 KbdMsInit() {}
U0 MsInit() {}
U0 KbdInit() {}
Bool MsHardDrvrInstall(I64 dummy=0) { return 0;}
Bool Cd(U8 *dirname=NULL,Bool make_dirs=FALSE) { return 0;}
CBinFile *Load(U8 *filename,I64 ld_flags=0,CBinFile *bfh_addr=INVALID_PTR) { return 0;}
I64 ExeFile(U8 *name,I64 ccf_flags=0) {return 0;}
U0 PutExcept(Bool catch_it=TRUE) {}
U0 Dbg(U8 *msg=NULL,I64 msg_num=0) {}
U0 SrvTaskCont() {}
I64 TimeStampFreqCal() {return 0;}
U0 TaskEndNow() {}
U0 TaskWait(CTask *task=NULL,Bool cmd_line_pmt=FALSE) {}
U0 XTalk(CTask *task,U8 *fmt,...) {}
U0 Break() {}
I64 UnusedStk(CTask *task=NULL) {return 0;}
U0 JobCtrlInit(CJobCtrl *ctrl) {}
CHashTable *HashTableNew(I64 size,CTask *mem_task=NULL) { return 0;}
U8 DrvTextAttrGet(U8 drv_let=0) { return 0;}
CTask *SpawnQue(U0 (*fp_addr)(U8 *data),U8 *data=NULL,U8 *task_name=NULL,I64 target_cpu=-1,CTask *parent=NULL,I64 stk_size=0,I64 flags=1<<JOBf_ADD_TO_QUE) {return 0;}
CHeapCtrl *HeapCtrlInit(CHeapCtrl *hc=NULL, CTask *task=NULL,CBlkPool *bp) {return 0;}
U0 TaskQueInsChild(CTask *task) {}
U0 TaskQueIns(CTask *task,CTask *pred=NULL) {}
U0 WinDerivedValsUpdate(CTask *task) {}
U8 *LexStmt2Bin(CCmpCtrl *cc,I64 *_type,I64 cmp_flags=0) {return 0;}
I64 JobsHndlr(I64 run_flags,CTask *task=NULL) {return 0;}
U0 CmpCtrlDel(CCmpCtrl *cc) {}
CCmpCtrl *CmpCtrlNew(U8 *buf=NULL,I64 flags=0,U8 *filename=NULL) {return 0;}
I64 Lex(CCmpCtrl *cc) {return 0;}
U0 LexPutToken(CCmpCtrl *cc) {}
Bool DocUnlock(CDoc *doc) { return 0;}
U0 HeapCtrlDel(CHeapCtrl *hc) {}
U0 JobQueDel(CJob *head) {}
U0 TaskQueRem(CTask *task) {}
U0 MemPagTaskFree(CMemBlk *m,CHeapCtrl *hc) {}
U8 *AMAlloc(I64 size) {return 0;}
U0 QueInsRev(CQue *entry, CQue *succ) { CQue *p = succ->last; entry->next = succ; entry->last = p; p->next = entry; succ->last = entry; }
U0 JobDel(CJob *tmpc) {}
U0 PutKey(I64 ch=0,I64 sc=0) {}
U0 KbdMsHndlr(Bool poll_kbd,Bool poll_ms) {}
I64 KbdMsgsQue() {return 0;}
U0 FifoU8Flush(CFifoU8 *f) {}
Bool FifoU8Ins(CFifoU8 *f,U8 b) {return 0;}
I64 FifoU8Cnt(CFifoU8 *f) {return 0;}
Bool FifoU8Rem(CFifoU8 *f,U8 *_b) {return 0;}
U8 MEM_E820[8];
U8 MEM_PML3[8];
U8 MEM_PML2[8];
U8 MEM_2MEG_NUM[8];
U8 MEM_1GIG_NUM[8];
U8 MEM_512GIG_NUM[8];
U8 MEM_PML4[8];
U0 InvlPg(U8 *a) {}
U8 MEM_E801[8];
U8 NORMAL_KEY_SCAN_DECODE_TABLE[8];
U8 SHIFT_KEY_SCAN_DECODE_TABLE[8];
U8 CTRL_KEY_SCAN_DECODE_TABLE[8];
U0 KbdMsCmdAck(...) {}
I64 KbdCmdRead() { return 0;}
U0 KbdCmdFlush() {}
U0 KbdCmdSend(I64 port, U8 val) {}
U0 FifoI64Flush(CFifoI64 *f) {}
U8 *IntEntrySet(I64 irq, U0 (*fp_new_hndlr)(),I64 type=IDTET_IRQ,I64 dpl=0) {return 0;}
U0 KbdPktRead() {}
U0 KbdHndlr() {}
CFifoU8 *FifoU8New(I64 size,CTask *mem_task=NULL) { return 0;}
CFifoI64 *FifoI64New(I64 size,CTask *mem_task=NULL) { return 0;}
U0 CtrlAltDel(I64) {}
Bool FifoI64Ins(CFifoI64 *f,I64 q) { return 0;}
Bool FifoI64Rem(CFifoI64 *f,I64 *_q) { return 0;}
CJob *TaskMsg(CTask *srv,CTask *master,I64 msg_code,I64 arg1,I64 arg2,I64 flags) {return 0;}
U8 INT_FAULT[8];
U0 SetRAX(I64 d) {}
U16 InU16(I64 port) {return 0;}
U32 InU32(I64 port) {return 0;}
U0 OutU16(I64 port, I64 val) {}
U0 OutU32(I64 port, I64 val) {}
I64 Carry() {return 0;}
I64 Pop() {return 0;}
U0 Push(I64 d) {}
U0 SetRSP(U8 *d) {}
U0 CLFlush(U8 *a) {}
U8 _SYS_HLT[8];
U0 TaskKillDying() {}
I64 JobRunOne(I64 run_flags,CJobCtrl *ctrl) { return 0;}
U0 TaskContextRestore() {}
U8 IRQ_TIMER[8];
U8 COREAP_16BIT_INIT[8];
U8 COREAP_16BIT_INIT_END[8];
U8 SYS_GDT_PTR[8];
U8 INT_MP_CRASH_ADDR[8];
U8 INT_WAKE[8];
CDrv *DrvMakeFreeSlot(U8 drv_let) {return 0;}
U8 DrvNextFreeLet(U8 first_drv_let='C') {return 0;}
U0 RepInU16( U8 *buf,I64 cnt,I64 port) {}
U0 RepInU32( U8 *buf,I64 cnt,I64 port) {}
Bool BlkDevLock(CBlkDev *bd) {return 0;}
Bool BlkDevUnlock(CBlkDev *bd,Bool rst=FALSE) {return 0;}
CDrv *Let2Drv(U8 drv_let=0,Bool except=TRUE) {return 0;}
I64 ATAProbe(I64 base0,I64 base1,I64 unit) {return 0;}
Bool ATAPIStartStop(CBlkDev *bd,F64 timeout,Bool start) {return 0;}
Bool DrvLock(CDrv *dv) {return 0;}
Bool BlkRead(CDrv *dv,U8 *buf, I64 blk, I64 cnt) {return 0;}
I64 FileAttr(U8 *name,I64 old_attr=0) {return 0;}
Bool FileFind(U8 *filename,CDirEntry *_de=NULL,I64 fuf_flags=0) {return 0;}
I64 Del(U8 *files_find_mask,Bool make_mask=FALSE, Bool del_dir=FALSE,Bool print_msg=TRUE) {return 0;}
CDirContext *DirContextNew(U8 *mask, Bool make_mask=FALSE,Bool make_dirs=FALSE,Bool no_mask=FALSE) {return 0;}
I64 ClusAlloc(CDrv *dv,I64 c=0, I64 cnt=1,Bool contiguous=FALSE) {return 0;}
Bool DirNew(CDrv *dv,U8 *cur_dir, CDirEntry *tmpde,Bool free_old_chain=TRUE) {return 0;}
U0 DirContextDel(CDirContext *dirc,Bool restore=TRUE) {}
I64 ClusWrite(CDrv *dv,U8 *buf,I64 c,I64 cnt) {return 0;}
I64 ClusBlkWrite(CDrv *dv,U8 *buf,I64 c,I64 blks) {return 0;}
I64 ClusBlkRead(CDrv *dv,U8 *buf,I64 c,I64 blks) {return 0;}
I64 Clus2Blk(CDrv *dv,I64 c) {return 0;}
I64 ClusNumNext(CDrv *dv,I64 c,I64 cnt=1) {return 0;}
Bool BlkWrite(CDrv *dv,U8 *buf, I64 blk, I64 cnt) {return 0;}
CDrv *DrvChk(CDrv *dv,Bool except=TRUE) {return 0;}
U8 *DirNameAbs(U8 *dirname) {return 0;}
Bool Drv(U8 drv_let) {return 0;}
I64 Name2DirClus(CDrv *dv,U8 *dirname) {return 0;}
Bool FileNameChk(U8 *filename) {return 0;}
U8 *ToggleZorNotZ(U8 *name) {return 0;}
U0 ATAReadBlks(CBlkDev *bd,U8 *buf, I64 blk, I64 cnt) {}
U0 ATAWriteBlks(CBlkDev *bd,U8 *buf, I64 blk, I64 cnt) {}
Bool IsDir(U8 *dir_name) {return 0;}
Bool DrvUnlock(CDrv *dv,Bool rst=FALSE) {return 0;}
U0 RepOutU32( U8 *buf,I64 cnt,I64 port) {}
I64 PCIClassFind(I64 class_code,I64 n) {return 0;}
CFile *FOpen(U8 *filename,U8 *flags,I64 cnt=0) {return 0;}
I64 LinkedLstCnt(U8 **_lst) {return 0;}
U0 QSortI64(I64 *base,I64 num, I64 (*fp_compare)(I64 e1,I64 e2)) {}
Bool BreakLock(CTask *task=NULL) {return 0;}
Bool BreakUnlock(CTask *task=NULL) {return 0;}
U8 *ExpandBuf(CArcCompress *arc,CTask *mem_task=NULL) {return 0;}
CArcCompress *CompressBuf(U8 *src,I64 size,CTask *mem_task=NULL) {return 0;}
CHashDefineStr *DefineLstLoad(U8 *dname,U8 *lst) {return 0;}
