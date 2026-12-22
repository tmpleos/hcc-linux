// Run by scripts/imagerun.sh --test: let the window manager task draw frames holding a task's
// window, without VGA. The globals SysGrInit() and KbdMsInit() would set are set here.
text.font=sys_font_std;text.aux_font=sys_font_cyrillic;
text.vga_text_alias=CAlloc(TEXT_ROWS*TEXT_COLS*sizeof(U16));
GrSetUpTables;
text.cols=TEXT_COLS;text.rows=TEXT_ROWS;
text.border_chars[2](I64)=0x0908070605040302;
text.border_chars[10](U32)=0x0D0C0B0A;
kbd.scan_code_fifo=FifoI64New(0x1000);
// The screen is in text mode, where GrUpdateScrn() leaves out the graphics layers: add them here.
I64 frames=0;
U0 Frame(CDC *)
{
  GrUpdateTextBG;
  GrUpdateTextFG;
  DCBlotColor8(gr.dc2,gr.dc);
  frames++;
}
gr.fp_final_scrn_update=&Frame;
U0 WaitFrames(I64 n)
{
  I64 end=frames+n;
  while (frames<end)
    Sleep(10);
}
sys_winmgr_task=Spawn(&WinMgrTask,NULL,"Window Mgr",,adam_task);
WaitFrames(2);
@APPS@
//The prompt compiles HolyC as it runs: load the headers, constants, classes and globals.
ExePrint("#include \"/Kernel/KernelA.HH\"\n#include \"/Compiler/CompilerA.HH\"\n"
      "#include \"/Kernel/KernelB.HH\"\n#include \"/Kernel/KernelC.HH\"\n"
      "#include \"/Compiler/CompilerB.HH\"\n");
ExePrint("#include \"/Adam/Gr/Gr.HH\"\n");
LinuxDeclDefines;
LinuxDeclClasses;
LinuxDeclGlbls;
LinuxDeclFuns;
LBts(&sys_run_level,RLf_DOC); //#include reads files as DolDocs
LBts(&sys_run_level,RLf_ADAM_SERVER);
Cd("B:/Home");
ACInit; //Load the dictionary.
U8 sweep_name[512];
MemSet(sweep_name,0,512);
LinuxSyscall(0,0,sweep_name,511);
"[sweep]\n";
// Adam is core 0's Seth task: run the file in a child, so that Adam can serve its jobs.
U0 SweepRun(I64)
{
  //DolDoc demos print to the task's document: output still goes to stdout.
  Fs->put_doc=Fs->display_doc=DocNew;
  Fs->border_doc=DocNew;
  // TempleOS MakeHome loads these before the user's programs.
  if (StrCmp(sweep_name,"::/Demo/AcctExample/MakeHome.HC"))
    ExePrint("#include \"B:/Adam/Opt/Boot/MakeBoot\";"
          "#include \"B:/Adam/Opt/Utils/MakeUtils\";");
  if (!StrCmp(sweep_name,"::/Demo/SortFileDemo/F64FileSort.HC"))
    ExePrint("#include \"B:/Demo/SortFileDemo/F64FileGen\";");
  if (!StrCmp(sweep_name,"::/Demo/DolDoc/NumBible.HC") ||
      !StrCmp(sweep_name,"::/Demo/MultiCore/Palindrome.HC")) {
    DirMk("B:/Misc");
    LinuxCopyFile("@BIBLE@","B:/Misc/Bible.TXT");
  }
  if (!StrCmp(sweep_name,"::/Apps/Budget/Run.HC")) {
    // Install supplies Accts only. A new ledger has no strings, entries or templates.
    DirMk("B:/Home/Budget");
    Copy("B:/Apps/Budget/Accts.DD","B:/Home/Budget/Accts.DD.Z");
    FileWrite("B:/Home/Budget/Strs.DD.Z","",0);
    I64 empty_ledger[2]={0,0};
    FileWrite("B:/Home/Budget/Bgt.DATA.Z",empty_ledger,sizeof(empty_ledger));
  }
  if (!StrCmp(sweep_name,"::/Demo/AcctExample/MakeHome.HC")) {
    // These are one installed Home workflow, not independent source programs.
    CopyTree("B:/Demo/AcctExample","B:/Home");
    RegInit;
    StrCpy(sweep_name,"B:/Home/MakeHome.HC");
  }
  ExePrint("#include \"%s\";",sweep_name);
  "\n[done]\n";
  LinuxSyscall(60,0);
}
Spawn(&SweepRun,NULL,"Sweep",,adam_task);
SrvTaskCont;
