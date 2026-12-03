class CExcept { CExcept *next, *last; I64 hndlr_catch, hndlr_untry, rsp, rbp, rflags, rsi, rdi, r10, r11, r12, r13, r14, r15; };
class CQue { CQue *next, *last; };
// Minimal stand-ins for kernel state that Kernel/StrB.HC touches. Not the real TempleOS definitions.
class CDoc { I64 flags; };
class CTextGlobals { I64 raw_flags; };
CTextGlobals text;
class CHash { CHash *next; U8 *str; U32 type, use_cnt; };
class CHashTable { CHashTable *next; I64 mask, locked_flags; CHash **body; };
class CTask { I64 rand_seed; I64 task_flags; I64 wake_jiffy; I64 display_flags; I64 except_ch; U8 *except_callers[8]; I64 catch_except; I64 except_rbp; I64 rip, rsp, rbp, rflags; CHashTable *hash_table; CQue *next_except; CExcept *last_except; CTask *next_task, *last_task; };
CTask *Fs;
I64 GetChar(I64 *scan_code = NULL, Bool echo = TRUE, Bool raw_cursor = FALSE) { return 0; }
U0 DbgHelp() { }
U0 PopUp(U8 *s) { }
CDoc *(*fp_doc_put)(I64 task);
F64 *pow10_I64;
I64 GetTSC() { return 0; }
I64 class CDate { U32 time; I32 date; };
class CDateStruct { U8 sec10000, sec100, sec, min, hour, day_of_week, day_of_mon, mon; I32 year; };
U8 sys_semas[64];
I64 InU8(I64 port) { return 0; }
U0 OutU8(I64 port, I64 val) { }
CDate local_time_offset;
U8 *DocSave(CDoc *doc, I64 *_size=NULL) { return NULL; }
U8 *FileRead(U8 *filename, I64 *_size=NULL, I64 *_attr=NULL) { return NULL; }
U8 *DefineSub(I64 sub, U8 *dname) { return NULL; }
U0 StrPrintFunSeg(U8 *buf, I64 addr, I64 field_len, I64 flags) { }
U0 PutS(U8 *st) { "%s", st; }
I64 Caller(I64 num=1) { return 0; }
I64 DefineMatch(U8 *needle, U8 *haystack_lst_dname, I64 flags=0) { return -1; }
U8 *set_bits_table;
U0 Yield() { }
Bool FarCall32(U8 *fp_addr) { return FALSE; }
class CCntsGlbls
{
  I64	jiffies,	//
	timer,		//. Use ().
	time_stamp_freq,
	time_stamp_kHz_freq,
	time_stamp_freq_initial, //Initial freq, sampled once at boot time.
	HPET_freq,
	HPET_kHz_freq,
	HPET_initial;	//Initial count, sampled at boot time.
  Bool	time_stamp_calibrated;
};
CCntsGlbls cnts = {1,0,2676302000,2676302,2676302000,0,0,0,FALSE};
U0 MPInt(U8 num,I64 cpu_num=1) { }
class CDevGlbls { I64 *idt; U8 *mem64_ptr; U8 *uncached_alias; };
CDevGlbls dev;
U0 AdamErr(U8 *fmt,...) { }
Bool LBEqu(
	U8 *bit_field,I64 bit,Bool val) { return 0; }
class CSndData { CSndData *next, *last; F64 tS; I8 ona; };
class CScrnCastGlbls { CSndData snd_head; CDate t0_now; F64 t0_tS; U8 *print_fmt; U8 *dc, *dc2_alias; Bool record, just_audio; I8 ona; };
CScrnCastGlbls scrncast;
U8 *ACAlloc(I64 size) { return CAlloc(size); }
U0 QueIns(CQue *entry, CQue *pred) { CQue *n = pred->next; entry->last = pred; entry->next = n; pred->next = entry; n->last = entry; }
U0 QueRem(CQue *entry) { CQue *p = entry->last, *n = entry->next; p->next = n; n->last = p; }
U0 QueInit(CQue *head) { head->next = head; head->last = head; }
U8 *AStrNew(U8 *buf) { return StrNew(buf); }
U0 VGAFlush() { }
I64 CallExtStr(
	/*argpop*/ U8 *name,...) { return 0; }
#define PROGRESS_BARS_NUM 4
#define PROGRESS_DESC_LEN (64-8-8)
class CProgress { I64 val, max; F64 t0, tf; U8 desc[PROGRESS_DESC_LEN]; };
CProgress sys_progresses[PROGRESS_BARS_NUM];
U8 *GetRBP() { return 0; }
U0 SetRBP(U8 *rbp) { }
I64 GetRFlags() { return 0; }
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
class CDbgInfo { I32 min_line, max_line; U32 body[1]; };
class CAOTImportExport { CAOTImportExport *next; I64 rip; };
class CHashSrcSym:CHash { U8 *src_link, *idx; CDbgInfo *dbg_info; U8 *import_name; CAOTImportExport *ie_lst; };
class CHashDefineStr:CHashSrcSym { U8 *data, **sub_idx; I64 cnt; };
class CArcEntry { CArcEntry *next; U16 basecode; U8 ch, pad; U32 pad2; };
class CArcCtrl {
  I64 src_pos, src_size, dst_pos, dst_size;
  U8 *src_buf, *dst_buf;
  I64 min_bits, min_table_entry;
  CArcEntry *cur_entry, *next_entry;
  I64 cur_bits_in_use, next_bits_in_use;
  U8 *stk_ptr, *stk_base;
  I64 free_idx, free_limit, saved_basecode, entry_used, last_ch;
  CArcEntry compress[1<<ARC_BITS_MAX], *hash[1<<ARC_BITS_MAX];
};
class CHashExport:CHashSrcSym { I64 val; };
class CHashImport:CHashSrcSym { U8 *module_base, *module_header_entry; };
U0 ArcEntryGet(CArcCtrl *c) { }
U0 BFieldOrU32(U8 *bit_field, I64 bit, U32 pattern) { }
U32 BFieldExtU32(U8 *bit_field, I64 bit, I64 size) { return 0; }
class CExternUsage { CExternUsage *next; I64 rip; };
class CArrayDim { CArrayDim *next; I64 cnt, total_cnt; };
class CMemberLstMeta { CMemberLstMeta *next; U8 *str; I64 flags, user_data; };

class CMemberLst { CMemberLst *next, *left, *right, *left_class_base, *right_class_base; U8 *str; U8 *member_class, *member_class_base; CMemberLstMeta *meta; U32 use_cnt; U16 flags; I8 reg, pad; I64 offset, size; CArrayDim dim; U8 *static_data; I64 static_data_rip; U8 *fun_ptr; };
class CHashClass:CHashSrcSym { I64 size, neg_offset; U32 member_cnt; U8 ptr_stars_cnt, raw_type; U16 flags; CMemberLst *member_lst_and_root, *member_class_base_root, *last_in_member_lst; CHashClass *base_class, *fwd_class; };
class CHashFun:CHashClass { CHashClass *return_class; U32 arg_cnt, pad, used_reg_mask, clobbered_reg_mask; U8 *exe_addr; CExternUsage *ext_lst; };
class CArcCompress { I64 compressed_size, expanded_size; U8 compression_type; U8 body; };
class CCPU { CTask *seth_task; };
CCPU cpu_structs[1];
I64 HashStr(U8 *st) { return 0; }
CHash *HashFind(U8 *needle_str, CHashTable *haystack_table, I64 mask, I64 instance=1) { return NULL; }
CHash *HashSingleTableFind(U8 *needle_str, CHashTable *haystack_table, I64 mask, I64 instance=1) { return NULL; }
CHash **HashBucketFind(U8 *needle_str, CHashTable *haystack_table) { return NULL; }
U0 HashAdd(CHash *tmph, CHashTable *table) { }
Bool HashRemDel(CHash *tmph, CHashTable *table, I64 instance=1) { return FALSE; }
I64 mp_cnt = 1;
U8 *mem_mapped_space;
Bool ChkCodePtr(U8 *ptr) { return TRUE; }
U8 *Define(U8 *dname) { return NULL; }
U16 class CColorROPU16 { U8 color, rop; };
U32 class CColorROPU32 { CColorROPU16 c0, c1; };
Bool TaskValidate(CTask *task) { return TRUE; }
class CFunSegCache { I64 base, limit; F64 time_stamp; U8 str[40]; };
#define FUN_SEG_CACHE_STR_LEN 40
class CMPCrash { I64 cpu_num; };
class CDbgGlbls { CTask *focus_task; U8 *msg; I64 msg_num; CMPCrash *mp_crash; U8 *int_fault_code, *fix_file_line; CFunSegCache *fun_seg_cache; I64 fun_seg_cache_index; Bool panic; };
CDbgGlbls dbg;
U8 *SYS_IDLE_PT;
Bool EdLiteFileLine(U8 *fl_file_line, I64 edf_dof_flags=0) { return FALSE; }
Bool Ed(U8 *link_st, I64 edf_dof_flags=0) { return FALSE; }
