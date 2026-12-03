#define ST_BIBLE_LINES 100110 // GodBible.HC BibleInit DefinePrint: last ST_BIBLE_BOOK_LINES - 1
#define KW_SWITCH	20
#define KW_UNION	2
#define KW_CLASS	4
#define KW_ASM		16
#define KW_WHILE	9
#define KW_FOR		8
#define KW_LOCK		42
#define KW_TRY		5
#define KW_IF		6
#define KW_END		22
#define KW_START	21
#define KW_DFT		24
#define KW_CASE		23
#define KW_DO		15
#define KW_CATCH	3
#define KW_ELSE		7
#define	GR_SCALE	(1<<32)
#define	FM_NORMAL	0
F64 Arg(F64 x,F64 y) {return 0;}
U0 DefinePrint(U8 *dname,U8 *src,...) {}
CDate Now() {return 0;}
CDate Str2Date(U8 *src) {return 0;}
U8 *ScanCode2KeyName(I64 sc) {return 0;}
U8 *SrcEdLink(U8 *addr,I64 cnt=1,CTask *mem_task=NULL) {return 0;}
I64 Str2I64(U8 *st,I64 radix=10,U8 **_end_ptr=NULL) {return 0;}
CDoc *DocRead(U8 *name=NULL,I64 flags=0) {return 0;}
U8 PCIReadU8(I64 bus,I64 dev,I64 fun,I64 rg) {return 0;}
U0 Reboot() {}
I64 WinToTop(CTask *task=NULL,Bool update_z_buf=TRUE) {return 0;}
I64 Char2ScanCode(I64 ch,I64 sc_flags=0) {return 0;}
U8 ScanCode2Char(I64 sc) {return 0;}
U0 PostMsg(CTask *task, I64 msg_code,I64 arg1,I64 arg2,I64 flags=0) {}
U0 Refresh(I64 cnt=1,Bool force=FALSE) {}
U0 Sleep(I64 mS) {}
I64 DocMax(I64 i=I64_MAX) {return 0;}
U16 RandU16() {return 0;}
CDocEntry *DocEntryCopy(CDoc *doc,CDocEntry *doc_e) {return 0;}
U0 DocInsEntry(CDoc *doc,CDocEntry *doc_e) {}
CDoc *DocPut(CTask *task=NULL) {return 0;}
U0 DocInsDoc(CDoc *doc=NULL,CDoc *doc2) {}
I64 HashVal(CHash *tmph) {return 0;}
U0 XTalkWait(CTask *task,U8 *fmt,...) {}
U8 *MStrUtil(U8 *src,I64 flags,F64 indent_scale_factor=0) {return 0;}
U0 ScanFlags(U8 *_dst_flags,U8 *lst,U8 *src) {}
I64 HashEntrySize(CHashSrcSym *tmph) {return 0;}
Bool DocRecalc(CDoc *doc,I64 recalc_flags=RECALCt_NORMAL) {return 0;}
Bool DocLock(CDoc *doc) {return 0;}
#define TEXT_ROWS 60
#define TEXT_COLS 80
U8 *StrLastRem(U8 *src,U8 *marker,U8 *dst=NULL) {return 0;}
#define DHT_DOC_CMD 1
#define DHT_DOC_FLAG 2
#define DHT_COLOR 4
#define BIBLE_FILENAME "::/Misc/Bible.TXT.Z"
public class CDolDocGlbls
{
  CHashTable *hash;
  I64	dft_de_flags		[DOCT_TYPES_NUM],
	type_flags_nontag_invis [(DOCT_TYPES_NUM+63)/64],
	type_flags_form		[(DOCT_TYPES_NUM+63)/64],
	type_flags_data		[(DOCT_TYPES_NUM+63)/64],
	type_flags_chk_dup	[(DOCT_TYPES_NUM+63)/64],
	clean_scan_codes	[4];
  I32	dft_type_flags		[DOCT_TYPES_NUM];
} doldoc;
U8 *StrScan(U8 *src,U8 *fmt,...) {return 0;}
I64 MemberMetaData(U8 *st,CMemberLst *ml) {return 0;}
CHashClass *OptClassFwd(CHashClass *tmpc) {return 0;}
I64 PopUpPrint(U8 *fmt,...) {return 0;}
I64 LexExpressionI64(CCmpCtrl *cc) {return 0;}
U8 *LexExtStr(CCmpCtrl *cc,I64 *_size=NULL,Bool lex_next=TRUE) {return 0;}
I64 LexExpression(CCmpCtrl *cc) {return 0;}
I64 HashDefineLstAdd(U8 *dname,I64 type,CHashTable *table) {return 0;}
U0 WinScrollNull(CTask *task,CD3I64 *s) {}
I64 EndianI64(I64 d) {return 0;}
Bool TextChar(CTask *task,Bool allow_border=FALSE,I64 x,I64 y,I64 d) {return 0;}
U0 WinScrollRestore(CTask *task,CD3I64 *s) {}
F64 tS() {return 0;}
Bool Blink(F64 Hz=2.5) {return 0;}
CHashGeneric *HashPublic(U8 *st,I64 mask,Bool val=TRUE) {return 0;}
Bool TextLenStr(CTask *task,I64 x,I64 y,I64 len, I64 attr,U8 *s) {return 0;}
U8 *DC2Sprite(CDC *tmpb) {return 0;}
U0 ODEsUpdate(CTask *task) {}
U0 DocUpdateTaskDocs(CTask *task) {}
U0 DrawCtrls(CTask *task) {}
CWinMgrGlbls winmgr;
F64 ode_alloced_factor;
F64 Clamp(F64 d,F64 lo,F64 hi) {return 0;}
F64 LowPass1(F64 a,F64 y0,F64 y,F64 dt=1.0) {return 0;}
U0 GrRopEquU8NoClipping(I64 ch, U8 *dst,I64 width_internal) {}
U0 GrUpdateLine64FlushCache( U64 **_vga,U64 **_src,I64 d,U8 **_dst) {}
U0 GrUpdateLine64( U64 **_vga,U64 **_src,I64 d,U8 **_dst) {}
U0 DCBlotColor4( U8 *dst,I64 *img,I64 *img_cache,I64 cnt) {}
Bool Option(I64 num,Bool val) {return 0;}
I64 DistSqrI64(I64 x1,I64 y1,I64 x2,I64 y2) {return 0;}
Bool IsPixCovered0( CTask *task,I64 x,I64 y) {return 0;}
U0 R2P(F64 *_mag=NULL,F64 *_arg=NULL,F64 x,F64 y) {}
U8 *StrUtil(U8 *_src,I64 flags) {return 0;}
CDirEntry *FilesFind(U8 *files_find_mask,I64 fuf_flags=0) {return 0;}
Bool Silent(Bool val=ON) {return 0;}
U0 DirTreeDel(CDirEntry *tmpde) {}
I64 QueCnt(CQue *head) {return 0;}
U8 *Color2Str(U8 *buf,CColorROPU32 c) {return 0;}
Bool PopUpTransform(I64 *r) {return 0;}
I64 RoundI64(I64 num,I64 to) {return 0;}
F64 Max(F64 n1,F64 n2) {return 0;}
F64 Min(F64 n1,F64 n2) {return 0;}
CCtrl *CtrlFindUnique(CTask *haystack_task,I64 needle_type) {return 0;}
I64 FramePtr(U8 *name,CTask *task=NULL) {return 0;}
CJob *JobQue(I64 (*fp_addr)(U8 *data),U8 *data=NULL, I64 target_cpu=1,I64 flags=1<<JOBf_FREE_ON_COMPLETE, I64 job_code=JOBT_CALL,U8 *aux_str=NULL,I64 aux1=0,I64 aux2=0) {return 0;}
Bool CtrlInside(CCtrl *c,I64 x,I64 y) {return 0;}
U0 GridInit() {}
CMenuEntry *MenuEntryFind(CMenu *haystack_menu,U8 *needle_full_name) {return 0;}
CCtrl *ViewAnglesNew(CTask *task=NULL) {return 0;}
CMenu *MenuPush(U8 *st) {return 0;}
CTaskSettings *SettingsPush(CTask *task=NULL,I64 flags=0) {return 0;}
Bool AutoComplete(Bool val=OFF) {return 0;}
U0 RegOneTimePopUp(I64 flag_num,U8 *msg) {}
CHashGeneric *FramePtrAdd(U8 *name,I64 val=0,CTask *task=NULL) {return 0;}
I64 GetMsg(I64 *_arg1=NULL,I64 *_arg2=NULL, I64 mask=~1,CTask *task=NULL) {return 0;}
I64 PopUpGetI64(U8 *msg,I64 dft,I64 lo=I64_MIN,I64 hi=I64_MAX) {return 0;}
Bool PopUpNoYes(U8 *header=NULL,U8 *footer=NULL) {return 0;}
U0 Snd(I8 ona=0) {}
U0 Beep(I8 ona=62,Bool busy=FALSE) {}
Bool WinBorder(Bool val=OFF,CTask *task=NULL) {return 0;}
I64 PopUpColorLighting(U8 *header=NULL) {return 0;}
I64 PopUpRangeI64( I64 lo,I64 hi,I64 step=1,U8 *header=NULL,U8 *footer=NULL) {return 0;}
CTask *Noise(I64 mS,F64 min_ona,F64 max_ona) {return 0;}
I8 Freq2Ona(F64 freq) {return 0;}
U0 SettingsPop(CTask *task=NULL,I64 flags=0) {}
U0 MenuPop() {}
I64 FramePtrDel(U8 *name,CTask *task=NULL) {return 0;}
U0 ViewAnglesDel(CTask *task=NULL) {}
I64 PopUpMenu(CDoc *doc,I64 dof_flags=0) {return 0;}
I64 ScanMsg(I64 *_arg1=NULL,I64 *_arg2=NULL, I64 mask=~1,CTask *task=NULL) {return 0;}
#define SPE_ABORT (-1)
#define SPE_EXIT 0
#define SPE_CONT 1
I64 PopUpColor(U8 *header=NULL, Bool allow_transparent=TRUE,Bool allow_dft=TRUE) {return 0;}
Bool DocForm(U8 *_d,U8 *class_name=lastclass, I64 dof_flags=0,U8 *header=NULL,U8 *footer=NULL) {return 0;}
I64 PopUpColorDither(U8 *header=NULL) {return 0;}
U8 *PopUpGetStr(U8 *header=NULL) {return 0;}
F64 Wrap(F64 é,F64 base=-ã) {return 0;}
U8 *LexFirstRem(CCmpCtrl *cc,U8 *marker,I64 _len=NULL) {return 0;}
CColorROPU32 Str2ColorU32(U8 *st) {return 0;}
CD2I32 *LexD2I32(CCmpCtrl *cc,CD2I32 *p) {return 0;}
U0 LexExcept(CCmpCtrl *cc,U8 *str=NULL) {}
F64 LexExpressionF64(CCmpCtrl *cc) {return 0;}
CD3I32 *LexD3I32(CCmpCtrl *cc,CD3I32 *p) {return 0;}
I64 LexGetChar(CCmpCtrl *cc) {return 0;}
U0 LexAttachDoc(CCmpCtrl *cc,CLexFile *tmpf=NULL, CDoc *doc=NULL,U8 *abs_filename=NULL,CDocEntry *doc_e=NULL,I64 col=0) {}
Bool WinHorz(I64 left,I64 right,CTask *task=NULL) {return 0;}
Bool WinVert(I64 top,I64 bottom,CTask *task=NULL) {return 0;}
Bool DocHighlightCursor(Bool show=OFF,CDoc *doc=NULL) {return 0;}
Bool View() {return 0;}
U0 DocClear(CDoc *doc=NULL,Bool clear_holds=FALSE) {}
U0 DocDataFmt(CDoc *doc,CDocEntry *doc_e,I64 d=DOCM_CANCEL) {}
Bool PopUpOk(U8 *header=NULL,U8 *footer=NULL) {return 0;}
U8 *EdSprite(I64 bin_num) {return 0;}
U0 DocEntryDel(CDoc *doc,CDocEntry *doc_e) {}
U0 DocBinDel(CDoc *doc,CDocBin *b) {}
U0 CtrlAltCBSet(U8 ch,U0 (*fp_hndlr)(I64 sc), U8 *no_shift_desc=NULL,U8 *shift_desc=NULL,Bool in_irq=FALSE) {}
U0 ClipDel() {}
CDC *DCAlias(CDC *dc=NULL,CTask *task=NULL) {return 0;}
Bool FilesFindMatch(U8 *_test_name, U8 *files_find_mask,I64 fuf_flags=0) {return 0;}
Bool TextLenAttrStr(CTask *task,I64 x,I64 y,I64 len,U32 *_attr) {return 0;}
Bool TextLenAttr(CTask *task,I64 x,I64 y,I64 len, I64 attr) {return 0;}
U0 DCRst(CDC *dc) {}
I64 SpriteTypeMask(U8 *elems) {return 0;}
I32 *DCDepthBufAlloc(CDC *dc) {return 0;}
I64 *Mat4x4IdentEqu(I64 *r) {return 0;}
I64 *Mat4x4RotZ(I64 *m,F64 é) {return 0;}
I64 *Mat4x4RotY(I64 *m,F64 ê) {return 0;}
I64 *Mat4x4RotX(I64 *m,F64 è) {return 0;}
public class CGrGlbls
{
  I64	*to_8_bits,*to_8_colors;
  CDC	*scrn_image,	//Read only.
	*dc,		//Persistent
	*dc1,
	*dc2,		//Updated every refresh
	*dc_cache,
	*zoomed_dc;
  U32	*text_base;	//See $LK,"TextBase Layer",A="HI:TextBase Layer"$. (Similar to 0xB8000 but 32 bits)
  U16	*win_z_buf;

  #define SPHT_ELEM_CODE	1
  CHashTable *sprite_hash;

  U16	*win_uncovered_bitmap;
  I64	highest_uncovered;
  U16	*vga_text_cache;
  I64	pan_text_x,pan_text_y;	//[-7,7]
  U0	(*fp_final_scrn_update)(CDC *dc);//Mouse cursor is handled here.
  U0	(*fp_wall_paper)(CTask *task);
  U0	(*fp_draw_ms)(CDC *dc,I64 x,I64 y);
  U0	(*fp_draw_grab_ms)(CDC *dc,I64 x,I64 y,Bool closed);
  U8	*empty_sprite; //Gets assigned $LK,"gr.empty_sprite",A="FF:::/Adam/AMouse.HC,empty_sprite"$

  #define GR_PEN_BRUSHES_NUM 64
  CDC	*pen_brushes[GR_PEN_BRUSHES_NUM],
	*collision_pen_brushes[GR_PEN_BRUSHES_NUM],
	*even_pen_brushes[GR_PEN_BRUSHES_NUM],
	*odd_pen_brushes[GR_PEN_BRUSHES_NUM];
  I8	circle_lo[GR_PEN_BRUSHES_NUM][GR_PEN_BRUSHES_NUM],
	circle_hi[GR_PEN_BRUSHES_NUM][GR_PEN_BRUSHES_NUM];

  #define GR_SCRN_ZOOM_MAX	8
  U8	*scrn_zoom_tables[GR_SCRN_ZOOM_MAX+1];
  I64	scrn_zoom,sx,sy;

  //When zoomed, this keeps the mouse centered.
  Bool	continuous_scroll,
	hide_row,hide_col;
} gr;
public class CMusicGlbls
{
  U8	*cur_song;
  CTask	*cur_song_task;
  I64	octave;
  F64	note_len;
  U8	note_map[7];
  Bool	mute;
  I64	meter_top,meter_bottom;
  F64	tempo,stacatto_factor;

  //If you wish to sync with a
  //note in a Play() string.  0 is the start
  I64	play_note_num;

  F64	tM_correction,last_Beat,last_tM;
} music;
#define GOD_BAD_BITS	4
#define GOD_GOOD_BITS	24

public class CGodGlbls
{
  U8	**words,
	*word_file_mask;
  I64	word_fuf_flags,
	num_words;
  CFifoU8 *fifo;
  CDC	*doodle_dc;
  I64	doodle_ch;
  CFifoU8 *doodle_fifo;
  Bool	doodle_done;
} god;
U0 Sprite3(CDC *dc=gr.dc,I64 x,I64 y,I64 z,U8 *elems, Bool just_one_elem=FALSE) {}
U0 MusicSettingsRst() {}
U0 TextBorder(CTask *task=NULL, I64 l,I64 r,I64 t,I64 b,I64 attr,Bool solid) {}
U0 DCDel(CDC *dc) {}
U0 StreamPrint(U8 *fmt,...) {}
U0 DocGR(CDoc *doc=NULL,U8 *filename) {}
U0 InStr(U8 *fmt,...) {}
U0 In(U8 *fmt,...) {}
I64 ExePrint2(U8 *fmt,...) {return 0;}
U8 *StrFind(U8 *needle,U8 *haystack_str,I64 flags=0) {return 0;}
U8 *StrLastOcc(U8 *src,U8 *marker) {return 0;}
U0 WinMax(CTask *task=NULL) {}
U0 WinZBufUpdate() {}
U0 ACDDefsPut(CDoc *doc=NULL,U8 *st,I64 num=-1) {}
U0 DocHelpIdx(CDoc *doc,U8 *idx) {}
Bool EdLite(U8 *filename,I64 num=1,I64 edf_dof_flags=0) {return 0;}
CJob *TaskExe(CTask *srv,CTask *master,U8 *data,I64 flags) {return 0;}
I64 Adam(U8 *fmt,...) {return 0;}
I64 GrRect(CDC *dc=gr.dc,I64 x,I64 y,I64 w,I64 h) {return 0;}
U0 XTalkStrWait(CTask *task,U8 *fmt,...) {}
Bool JobResScan(CJob *rqst=NULL,I64 *_res=NULL) {return 0;}
CTask *WinRefocus(CTask *task=NULL) {return 0;}
U8 *Char2KeyName(I64 ch,Bool include_ctrl=TRUE) {return 0;}
U0 KeyDescSet(U8 *fmt,...) {}
U0 ACMan(I64 n,CTask *parent_task=NULL) {}
U0 ACFillIn(I64 n) {}
U0 PostMsgWait(CTask *task,I64 msg_code, I64 arg1,I64 arg2,I64 flags=0) {}
U0 GodDoodle(U8 *hex=NULL) {}
U0 GodSong() {}
I64 KbdMsEvtTime() {return 0;}
U0 GodBitsIns(I64 num_bits,I64 n) {}
U0 GodBiblePassage(I64 num_lines=20) {}
U0 GodWord(I64 bits=17) {}
U8 *FileMgr(I64 mode=FM_NORMAL,CTask *mem_task=NULL) {return 0;}
I64 FindWiz() {return 0;}
U0 EdSpriteEd(CDoc *doc) {}
U0 EdSpriteIns(CDoc *doc) {}
U0 ACDDef(I64 n,CTask *parent=NULL) {}
U0 ACDFillin(I64 n) {}
U0 Busy(I64 æS) {}
I64 PrsKeyWord(CCmpCtrl *cc) {return 0;}
U0 ToFileLine(U8 *_fl_file_line,U8 **_filename,I64 *_linenum) {}
U0 TemplateCtrlSlider(CDoc *doc) {}
U8 *StrFirstRem(U8 *src,U8 *marker,U8 *dst=NULL) {return 0;}
CBlkDev *DrvIsWritable(U8 drv_let=0,Bool except=FALSE) {return 0;}
CMenu *MenuFile(U8 *filename,I64 flags=0,CTask *task=NULL) {return 0;}
U0 WinScrollsInit(CTask *task) {}
U8 *FileExtDot(U8 *src) {return 0;}
Bool Copy(U8 *src_files_find_mask,U8 *dst_files_find_mask=".") {return 0;}
Bool Move(U8 *f1,U8 *f2) {return 0;}
U8 MountFile(U8 *filename) {return 0;}
U0 InFile(U8 *filename) {}
U0 TextPrint(CTask *task,I64 x,I64 y,I64 attr,U8 *fmt,...) {}
U8 *TaskCaller(CTask *task=NULL, I64 num=0,Bool saved_context=FALSE) {return 0;}
I64 TaskMemAlloced(CTask *task=NULL,Bool override_validate=FALSE) {return 0;}
I64 TaskMemUsed(CTask *task=NULL,Bool override_validate=FALSE) {return 0;}
U0 Date2Struct(CDateStruct *_ds,CDate cdt) {}
U0 SpriteExtents(U8 *elems,I64 *min_x=NULL,I64 *max_x=NULL, I64 *min_y=NULL,I64 *max_y=NULL) {}
Bool GrLine(CDC *dc=gr.dc,I64 x1,I64 y1,I64 x2,I64 y2, I64 step=1,I64 start=0) {return 0;}
I64 GrPrint(CDC *dc=gr.dc,I64 x,I64 y,U8 *fmt,...) {return 0;}
U8 *LstSub(I64 sub, U8 *lst) {return 0;}
Bool DocCaptureUndo(CDoc *doc,Bool force=FALSE) {return 0;}
U0 DocBottom(CDoc *doc=NULL) {}
U0 MsSet(I64 x=I64_MAX,I64 y=I64_MAX,I64 z=I64_MAX, I64 l=I64_MAX,I64 r=I64_MAX) {}
Bool Line(U8 *aux_data,I64 x1,I64 y1,I64 z1,I64 x2,I64 y2,I64 z2, Bool (*fp_plot)(U8 *aux,I64 x,I64 y,I64 z),I64 step=1,I64 start=0) {return 0;}
Bool DocTreeFind(CDoc *haystack_doc,U8 *needle_path, CDocEntry **_tree_entry=NULL, CDocEntry **_start_indent=NULL, CDocEntry **_end_indent=NULL) {return 0;}
Bool DocTreeMake(CDoc *doc,U8 *path) {return 0;}
I64 DocTreeExe(CDoc *doc,U8 *path) {return 0;}
Bool DocTreeWriteJoin(CDoc *doc,U8 *path,Bool write,U8 *fmt,I64 argc,I64 *argv) {return 0;}
Bool DocTreeAppendJoin(CDoc *doc,U8 *path,Bool write,U8 *fmt,I64 argc,I64 *argv) {return 0;}
Bool PopUpForm(U8 *_d,U8 *class_name=lastclass, I64 dof_flags=DOF_SIZE_MIN,U8 *header=NULL,U8 *footer=NULL) {return 0;}
CDoc *sys_registry_doc;
Bool RegWrite(U8 *path,U8 *fmt,...) {return 0;}
I64 RegExe(U8 *path) {return 0;}
Bool FBlkRead(CFile *f,U8 *buf,I64 blk=FFB_NEXT_BLK,I64 cnt=1) {return 0;}
U0 FClose(CFile *f) {}
I64 PopUpEd(U8 *filename,CTask *parent=NULL,CTask **_pu_task=NULL) {return 0;}
U0 DocRst(CDoc *doc,Bool is_old) {}
Bool DocCursor(Bool show=OFF,CDoc *doc=NULL) {return 0;}
U8 *DocScanLine(CDoc *doc,CDocEntry *doc_e, I64 *cur_col=NULL,CDocEntry **_do_e_end=NULL) {return 0;}
Bool Type(U8 *filename,I64 trailing_new_lines=1) {return 0;}
U0 KeyMapFamily(CTask *task,I64 scf,Bool no_shift,Bool shift) {}
U0 KeyMapCtrlAltFamily(Bool no_shift,Bool shift) {}
U0 DocTermNew() {}
U0 DeathWait(CTask **_task,Bool send_exit=FALSE) {}
I64 Size(U8 *files_find_mask="/*",U8 *fu_flags=NULL,I64 round_to=0) {return 0;}
I64 HashTableSize2(CHashTable *table) {return 0;}
I64 DefineCnt(U8 *dname) {return 0;}
Bool DocGoToLine(CDoc *doc,I64 line_num) {return 0;}
U0 DocPutKey(CDoc *doc,I64 ch=0,I64 sc=0) {}
U0 EdFindNext(CDoc *doc) {}
I64 GrBlot(CDC *dc=gr.dc,I64 x,I64 y,CDC *img) {return 0;}
CDC *DCExt(CDC *dc=gr.dc,I64 x1,I64 y1,I64 x2,I64 y2, CTask *task=NULL) {return 0;}
I64 GrPeek(CDC *dc=gr.dc,I64 x,I64 y) {return 0;}
Bool GrPlot(CDC *dc=gr.dc,I64 x,I64 y) {return 0;}
U0 DCFill(CDC *dc=NULL,CColorROPU32 val=TRANSPARENT) {}
CDC *DCNew(I64 width,I64 height,CTask *task=NULL,Bool null_bitmap=FALSE) {return 0;}
Bool GrEllipse3(CDC *dc=gr.dc, I64 cx,I64 cy,I64 cz, I64 x_radius,I64 y_radius, F64 rot_angle=0, I64 step=1, F64 start_radians=0, F64 len_radians=2*ã) {return 0;}
Bool GrCircle3(CDC *dc=gr.dc,I64 cx,I64 cy,I64 cz,I64 radius, I64 step=1,F64 start_radians=0,F64 len_radians=2*ã) {return 0;}
U0 GrBorder(CDC *dc=gr.dc,I64 x1,I64 y1,I64 x2,I64 y2, I64 step=1,I64 start=0) {}
Bool GrLine3(CDC *dc=gr.dc,I64 x1,I64 y1,I64 z1,I64 x2,I64 y2,I64 z2, I64 step=1,I64 start=0) {return 0;}
I64 GrFloodFill3(CDC *dc=gr.dc,I64 x1,I64 y1,I64 z1,Bool not_color=FALSE) {return 0;}
CDocEntry *Sprite(U8 *elems,U8 *fmt=NULL) {return 0;}
Bool DocType(CDoc *doc=NULL,U8 *filename,I64 trailing_new_lines=1) {return 0;}
U0 GrPaletteGet(CBGR48 *bgr48) {}
U0 GrPaletteSet(CBGR48 *bgr48) {}
CInsReg ins_reg;
Bool IsDotC(U8 *filename) {return 0;}
I64 PressAKey() {return 0;}
CD3 *D3Sub(CD3 *diff,CD3 *d1,CD3 *d2) {return 0;}
F64 D3Norm(CD3 *d) {return 0;}
CD3 *D3MulEqu(CD3 *prod,F64 s) {return 0;}
CD3 *D3AddEqu(CD3 *sum,CD3 *d) {return 0;}
CD3 *D3SubEqu(CD3 *diff,CD3 *d) {return 0;}
F64 D3NormSqr(CD3 *d) {return 0;}
CD3 *D3Mul(CD3 *prod,F64 s,CD3 *d) {return 0;}
CD3 *D3Zero(CD3 *dst) {return 0;}
CD3 *D3Copy(CD3 *dst,CD3 *src) {return 0;}
CD3 *D3DivEqu(CD3 *quot,F64 s) {return 0;}
U0 SleepUntil(I64 wake_jiffy) {}
U0 SndRst() {}
F64 Ona2Freq(I64 ona) {return 0;}
U0 DrawMenu(CDC *dc) {}
CMenuEntry *sys_cur_submenu_entry;
U0 MsUpdate(I64 x,I64 y,I64 z,Bool l,Bool r) {}
U0 GrScaleZoom(F64 scale) {}
CMsStateGlbls old_ms;
Bool ChkPtr(U8 *ptr) {return 0;}
U0 DocDump(CDoc *doc,I64 uS_delay=0) {}
I64 *TaskRegAddr(CTask *task,I64 reg_num) {return 0;}
I64 Un(U8 *rip,I64 cnt=0x80,I64 seg_size=64) {return 0;}
I64 TimeCal() {return 0;}
U0 WinMsUpdate() {}
U0 GrUpdateScrn() {}
CDC *DCCopy(CDC *dc,CTask *task=NULL) {return 0;}
I64 GRWrite(U8 *filename,CDC *dc,I64 dcsf_flags=DCSF_COMPRESSED) {return 0;}
CDC *DCDiff(CDC *base,CDC *update) {return 0;}
U0 CurSongTask() {}
Bool WinInside(I64 x,I64 y,CTask *task=NULL,I64 border=0) {return 0;}
CDoc *DocDisplay(CTask *task=NULL) {return 0;}
CTask *MenuTask() {return 0;}
I64 MenuEntryWidth(CMenuEntry *tmpme) {return 0;}
U0 GrSetUpTables() {}
U0 DocD(U8 *buf,I64 cnt=0x80) {}
I64 ClusRead(CDrv *dv,U8 *buf,I64 c,I64 cnt) {return 0;}
Bool CopySingle(U8 *f1,U8 *f2) {return 0;}
Bool DirMk(U8 *filename,I64 entry_cnt=0) {return 0;}
U0 DirEntryDel(CDirEntry *tmpde) {}
U8 *StrPrintFlags(U8 *dst,U8 *lst,I64 flags) {return 0;}
Bool IsDotZ(U8 *filename) {return 0;}
Bool YorN() {return 0;}
U64 FloorU64(U64 num,U64 to) {return 0;}
Bool AreYouSure() {return 0;}
I64 BlkDevAdd(CBlkDev *bd,I64 prt_num=I64_MIN, Bool whole_drv,Bool make_free) {return 0;}
U0 Fmt(U8 drv_let,Bool quick=TRUE, Bool confirm=TRUE,I64 type=FSt_FAT32) {}
I64 Let2BlkDevType(U8 drv_let) {return 0;}
I64 ATARep(Bool pmt=TRUE, Bool just_ide=FALSE,CATARep **_head=NULL) {return 0;}
CATARep *ATARepFind(CATARep *haystack_head,I64 needle_num) {return 0;}
I64 ExeDoc(CDoc *doc,I64 ccf_flags=0) {return 0;}
U0 BlkDevDel(CBlkDev *bd) {}
CBlkDev *BlkDevNextFreeSlot(U8 first_drv_let,I64 type) {return 0;}
U0 RedSeaFreeClus(CDrv *dv,I64 c,I64 cnt) {}
U0 FAT32FreeClus(CDrv *dv,I64 c) {}
Bool ScanKey(I64 *_ch=NULL,I64 *_scan_code=NULL,Bool echo=FALSE) {return 0;}
Bool GrCircle(CDC *dc=gr.dc,I64 cx,I64 cy,I64 radius, I64 step=1,F64 start_radians=0,F64 len_radians=2*ã) {return 0;}
I64 GrFloodFill(CDC *dc=gr.dc,I64 x,I64 y, Bool not_color=FALSE,I64 z=0,I32 *db=NULL) {return 0;}
U0 DocTop(CDoc *doc=NULL) {}
U0 DocCenter(CDoc *doc=NULL,I64 recalc_flags=RECALCt_NORMAL) {}
Bool PopUpCancelOk(U8 *header=NULL,U8 *footer=NULL) {return 0;}
I64 RedSeaISO(U8 *_iso_filename=NULL,U8 *_src_dir, U8 *_stage2_filename=NULL) {return 0;}
U0 DVDImageWrite(U8 dvd_drv_let, U8 *in_name=NULL,I64 media_type=MT_DVD) {}
CMenu *MenuFilePush(U8 *filename) {return 0;}
CDirEntry *Cd2DirEntry(CDirEntry *tmpde,U8 *abs_name) {return 0;}
CDoc *WinCursorPosSet(CTask *task,I64 msx,I64 msy,Bool set_cursor=TRUE) {return 0;}
Bool Plain(U8 *filename,I64 edf_dof_flags=0) {return 0;}
I64 AdamFile(U8 *filename,Bool warn_ext=TRUE) {return 0;}
I64 PopUpFile(U8 *filename, Bool warn_ext=TRUE,CTask *parent=NULL,CTask **_pu_task=NULL) {return 0;}
