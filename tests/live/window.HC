// Run by scripts/livewin.sh under tools/hccwin.c, which shows the frames and sends input: frames go
// to fd 3, events come from fd 4. The globals SysGrInit() and KbdMsInit() would set are set here.
text.font=sys_font_std;text.aux_font=sys_font_cyrillic;
text.vga_text_alias=CAlloc(TEXT_ROWS*TEXT_COLS*sizeof(U16));
GrSetUpTables;
text.cols=TEXT_COLS;text.rows=TEXT_ROWS;
text.border_chars[2](I64)=0x0908070605040302;
text.border_chars[10](U32)=0x0D0C0B0A;
U0 LiveWin(I64)
{
  Fs->text_attr=WHITE<<4+BLUE;
  Fs->border_attr=WHITE<<4+LTBLUE;
  LBts(&Fs->display_flags,DISPLAYf_NOT_RAW); //else the raw screen device takes the output
  CDoc *doc=DocNew;
  Fs->put_doc=Fs->display_doc=doc;
  DocPrint(doc,"first line\nsecond line\nthird line\n");
  while (TRUE)
    DocEd(doc); //TempleOS's editor: click or arrows to move, Esc starts it again
}
kbd.scan_code_fifo=FifoI64New(0x1000);
kbd.fifo2=FifoU8New(0x1000);
MsInit;
U0 LiveEvents()
{
  U8 e[8];
  U32 p[2];
  while (TRUE) {
    p[0]=4; p[1]=1; //struct pollfd {fd=4, events=POLLIN}
    if (LinuxSyscall(7,p,1,0)<=0)
      return;
    if (LinuxSyscall(0,4,e,8)!=8)
      LinuxSyscall(60,0);
    if (e[0]=='K') {
      FifoU8Ins(kbd.fifo2,e[1]);
      if (e[1]!=0xE0) // KbdHndlr() reads both bytes of an E0 key
        KbdHndlr;
    } else {
      MsSet(e[2]+e[3]<<8,e[4]+e[5]<<8,,e[1]&1,e[1]>>1&1);
    }
  }
}
// The screen is in text mode, where GrUpdateScrn() leaves out the graphics layers: add them here.
U0 Frame(CDC *dc)
{
  GrUpdateTextBG;
  GrUpdateTextFG;
  DCBlotColor8(gr.dc2,gr.dc);
  //DrawMs() only marks a text cell in text mode, so draw the arrow here. It is colored by button.
  if (ms.lb)
    dc->color=ROP_XOR+LTPURPLE^TRANSPARENT;
  else if (ms.rb)
    dc->color=ROP_XOR+LTCYAN^TRANSPARENT;
  else
    dc->color=ROP_XOR+BLACK^TRANSPARENT;
  (*gr.fp_draw_ms)(dc,ms.pos.x,ms.pos.y);
  I64 n=GR_WIDTH*GR_HEIGHT,done=0,i;
  while (done<n) {
    i=LinuxSyscall(1,3,gr.dc2->body+done,n-done);
    if (i<=0)
      LinuxSyscall(60,0);
    done+=i;
  }
  LiveEvents;
}
gr.fp_final_scrn_update=&Frame;
//The editor compiles HolyC as it runs: load the headers, constants, classes and globals.
ExePrint("#include \"/Kernel/KernelA.HH\"\n#include \"/Compiler/CompilerA.HH\"\n"
      "#include \"/Kernel/KernelB.HH\"\n#include \"/Kernel/KernelC.HH\"\n"
      "#include \"/Compiler/CompilerB.HH\"\n");
ExePrint("#include \"/Adam/Gr/Gr.HH\"\n");
LinuxDeclDefines;
LinuxDeclClasses;
LinuxDeclGlbls;
//Printed text goes to the window, not to Linux stdout. Adding at the same priority replaces
//LinuxBoot.HC's entry and returns the new one to remove.
KeyDevRem(KeyDevAdd(&LinuxPutKey,&LinuxPutS,0x50000000));
sys_winmgr_task=Spawn(&WinMgrTask,NULL,"Window Mgr",,adam_task);
Sleep(200);
CTask *t=Spawn(&LiveWin,NULL,"Live",,adam_task);
Sleep(200);
WinHorz(10,60,t);
WinVert(5,20,t);
LBts(&t->display_flags,DISPLAYf_SHOW);
// Spawned from Adam, the task inherits a win_inhibit that keeps it from taking the focus.
t->win_inhibit=0;
WinToTop(t);
while (TRUE)
  Sleep(1000);
