// Run by scripts/livewin.sh under tools/hccwin.c, which shows the frames and sends input: frames go
// to fd 3, events come from fd 4. The globals SysGrInit() and KbdMsInit() would set are set here.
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
ms_hard.installed=TRUE; //The top line opens the pull-down menu only with a mouse.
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
      // This adapter bypasses the PS/2 IRQ's KbdPktRead(), which normally
      // captures this timestamp before KbdHndlr latches a new key event.
      kbd.timestamp=GetTSC;
      FifoU8Ins(kbd.fifo2,e[1]);
      if (e[1]!=0xE0) // KbdHndlr() reads both bytes of an E0 key
        KbdHndlr;
    } else {
      MsSet(e[2]+e[3]<<8,e[4]+e[5]<<8,,e[1]&1,e[1]>>1&1);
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
//StartOS.HC's end, then MakeHome.HC without the symbol maps of the original Kernel and Compiler.
RegInit;
LBts(&sys_run_level,RLf_REGISTRY);
WallPaperInit;
LBts(&sys_run_level,RLf_HOME);
//@KEYPLUGINS@ (scripts/livewin.sh)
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
