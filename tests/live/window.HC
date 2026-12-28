// Run by scripts/livewin.sh under tools/hccwin.c, which shows the frames and sends input: frames go
// to fd 3, events come from fd 4, the speaker's periods go to fd 5 and fd 6 is the folder that
// keeps B:/Home (LinuxHome.HC). The globals SysGrInit() and KbdMsInit() would set are set here.
text.font=sys_font_std;text.aux_font=sys_font_cyrillic;
text.vga_text_alias=CAlloc(TEXT_ROWS*TEXT_COLS*sizeof(U16));
GrSetUpTables;
text.cols=TEXT_COLS;text.rows=TEXT_ROWS;
text.border_chars[2](I64)=0x0908070605040302;
text.border_chars[10](U32)=0x0D0C0B0A;
//UserCmdLine() calls this in the new prompt task.
U0 UserStartUp()
{
  DocTermNew;
  Type("::/Doc/Start.DD");
  LBts(&Fs->display_flags,DISPLAYf_SHOW);
  Fs->win_inhibit=0; //spawned from Adam, it would not take the focus
  Dir("*",FALSE); //the definition has no defaults
}
//SrvCmdLine() calls this. Pop-ups, such as the editor's F5, need its document.
U0 SrvStartUp()
{
  DocTermNew;
  LBts(&Fs->display_flags,DISPLAYf_SHOW);
  WinToTop;
  WinZBufUpdate;
}
sys_compile_time=Now;
sys_boot_src=BOOT_SRC_HARDDRV; //Once.HC: the tip of the day and the tour, not an install.
kbd.scan_code_fifo=FifoI64New(0x1000);
kbd.fifo2=FifoU8New(0x1000);
MsInit;
#include "@HCC@/include/LinuxHome.HC"
U0 LiveSpkr(I64 period)
{
  U32 p=period;
  LinuxSyscall(1,5,&p,4);
}
fp_linux_spkr=&LiveSpkr;
U0 LiveQuit()
{
  LinuxHomeSave;
  LinuxSyscall(231,0);
}
ms_hard.has_wheel=ms.has_wheel=TRUE;
MsSet(GR_WIDTH/2,GR_HEIGHT/2); //At the top it would open the pull-down menu.
ms_hard.installed=TRUE; //The top line opens the pull-down menu only with a mouse.
//Events that LiveTick() read while the window manager was held up, for LiveEvents() to handle.
U8 live_que[256][8];
I64 live_que_in=0,live_que_out=0,live_beat=0;
Bool live_ctrl=FALSE,live_alt=FALSE,live_break=FALSE;
Bool LiveRead(U8 *e)
{//FALSE: no event is waiting.
  U32 p[2];
  p[0]=4; p[1]=1; //struct pollfd {fd=4, events=POLLIN}
  if (LinuxSyscall(7,p,1,0)<=0)
    return FALSE;
  if (LinuxSyscall(0,4,e,8)!=8)
    e[0]='Q';
  return TRUE;
}
Bool LiveTick(U8 *rip)
{//The timer interrupt. Tasks switch only when they yield, so a program in an endless loop stops
 //the window manager and with it the keyboard: after half a second look for <CTRL-ALT-c> here.
  U8 *e;
  if (!live_beat || cnts.jiffies-live_beat<JIFFY_FREQ/2)
    return FALSE;
  while (live_que_in-live_que_out<256 && LiveRead(e=live_que[live_que_in&255])) {
    if (e[0]=='Q')
      LinuxSyscall(231,0);
    if (e[0]=='K') {
      if (e[1]&0x7F==0x1D)
	live_ctrl=!(e[1]&0x80);
      else if (e[1]&0x7F==0x38)
	live_alt=!(e[1]&0x80);
      else if (e[1]==0x2E && live_ctrl && live_alt) {
	live_break=TRUE;
	goto lt_next; //Handled: not for LiveEvents() too.
      }
    }
    live_que_in++;
lt_next:
  }
  //Not inside the system's own code, which may hold a lock: wait until the program is back in its.
  if (live_break && rip>=SYS_16MEG_AREA_LIMIT) {
    live_break=FALSE;
    return TRUE;
  }
  return FALSE;
}
U0 LiveEvents()
{
  U8 e[8];
  I64 lb,rb;
  live_beat=cnts.jiffies;
  live_break=FALSE;
  while (TRUE) {
    if (live_que_out<live_que_in)
      MemCpy(e,live_que[live_que_out++&255],8);
    else if (!LiveRead(e))
      return;
    if (e[0]=='Q')
      LiveQuit;
    if (e[0]=='K') {//For LiveTick(): what is held down when a program gets stuck.
      if (e[1]&0x7F==0x1D)
	live_ctrl=!(e[1]&0x80);
      else if (e[1]&0x7F==0x38)
	live_alt=!(e[1]&0x80);
    }
    if (e[0]=='K') {
      // This adapter bypasses the PS/2 IRQ's KbdPktRead(), which normally
      // captures this timestamp before KbdHndlr latches a new key event.
      kbd.timestamp=GetTSC;
      FifoU8Ins(kbd.fifo2,e[1]);
      if (e[1]!=0xE0) // KbdHndlr() reads both bytes of an E0 key
        KbdHndlr;
    } else {
      lb=ms.lb;
      rb=ms.rb;
      MsSet(e[2]+e[3]<<8,e[4]+e[5]<<8,ms.pos.z+(e[6]^0x80)-0x80,e[1]&1,e[1]>>1&1);
      //The window manager compares states: show it a press before the release behind it.
      if (lb!=ms.lb || rb!=ms.rb)
	return;
    }
  }
}
// The screen is in text mode, where GrUpdateScrn() leaves out the graphics layers: add them here.
// The tasks draw sprites into gr.dc2 before this runs, so the text layers go last, under the next
// frame's sprites.
U0 Frame(CDC *dc)
{
  DCBlotColor8(gr.dc2,gr.dc);
  //WinFinalUpdate(), which this replaces, but for the mouse.
  if (ms_grid.show)
    DrawWinGrid(dc);
  if (ms_grid.coord)
    GrPrint(dc,GR_WIDTH-FONT_WIDTH*10,FONT_HEIGHT*3,"(%03d,%03d)",ms.pos.x,ms.pos.y);
  DrawProgressBars(dc);
  if (winmgr.show_menu)
    DrawMenu(dc);
  else
    sys_cur_submenu_entry=NULL;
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
  GrUpdateTextBG;
  GrUpdateTextFG;
  LiveEvents;
}
gr.fp_final_scrn_update=&Frame;
//The prompt compiles HolyC as it runs: load the headers, constants, classes and globals.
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
//KMain() is not run: say boot is over, or a compile error enters the debugger and exits.
LBts(&sys_run_level,RLf_DOC); //#include reads files as DolDocs
LBts(&sys_run_level,RLf_ADAM_SERVER);
sys_winmgr_task=Spawn(&WinMgrTask,NULL,"Window Mgr",,adam_task);
Sleep(200);
LinuxHomeLoad;
linux_recover=TRUE;
fp_linux_tick=&LiveTick;
//StartOS.HC's end, then MakeHome.HC without the symbol maps of the original Kernel and Compiler.
RegInit;
LBts(&sys_run_level,RLf_REGISTRY);
WallPaperInit;
LBts(&sys_run_level,RLf_HOME);
//@KEYPLUGINS@ (scripts/livewin.sh)
LinuxHomeStart;
ExePrint("Cd(\"B:/\");;\n#include \"~/HomeLocalize\"\n#include \"/Adam/Opt/Boot/MakeBoot\"\n"
      "#include \"/Adam/Opt/Utils/MakeUtils\"\n#include \"~/HomeWrappers\"\n#include \"~/HomeKeyPlugIns\"\n");
Cd("B:/Home");
//HomeSys.HC's StartUpTasks().
CTask *user1=User,*user2=User; //TempleOS's command prompt: type HolyC, Enter runs it
Sleep(200);
WinToTop(user1);
WinTileVert;
"Boot Time:%7.3fs\n",tS;
XTalk(user1,"Cd;#include \"Once\";\n");
Silent;
ACInit("/*;!*/Bible.TXT*");
Silent(OFF);
"\nTempleOS V%5.3f\t%D %T\n\n",sys_os_version,sys_compile_time,sys_compile_time;
SrvTaskCont; //Adam runs jobs, such as AdamErr()'s: a compile error waits for one
