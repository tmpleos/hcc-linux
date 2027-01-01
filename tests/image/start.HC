// Run by scripts/imagerun.sh --test after the image's start-up: the RAM drive and God's word list.
CDirEntry de;
I64 size;
U8 *st;
"words=%d first=%s\n",god.num_words,god.words[0];
"OpCodes=%d Vocab=%d\n",FileFind("B:/OpCodes.DD"),FileFind("B:/Adam/God/Vocab.DD");
DirMk("B:/Test");
"dir=%d\n",FileFind("B:/Test",&de,FUF_JUST_DIRS);
FileWrite("B:/Test/A.TXT","hello",6);
st=FileRead("B:/Test/A.TXT",&size);
"read=%s size=%d\n",st,size;
// The run-time compiler, directly and through Adam() (no headers are loaded: no types or Print).
"exe=%d\n",ExePrint("2+3*4;");
"adam=%d\n",Adam("5*6;");
// The headers, as StartOS.HC includes them; run-time code then has types, classes and printing.
ExePrint("#include \"/Kernel/KernelA.HH\"\n#include \"/Compiler/CompilerA.HH\"\n"
      "#include \"/Kernel/KernelB.HH\"\n#include \"/Kernel/KernelC.HH\"\n"
      "#include \"/Compiler/CompilerB.HH\"\n");
ExePrint("#include \"/Adam/Gr/Gr.HH\"\n");
// Adam's own globals, with their types.
LinuxDeclDefines;
LinuxDeclClasses;
LinuxDeclGlbls;
"gr=%d\n",ExePrint("sizeof(gr.pen_brushes);");
"glbl=%d\n",ExePrint("sys_msg_flags[0]=5;sizeof(sys_msg_flags)+sys_msg_flags[0];");
"glbl seen=%d\n",sys_msg_flags[0];
"typed=%d\n",ExePrint("I64 x=6;x*7;");
ExePrint("U8 *s=StrNew(\"run time\");\"%%s len=%%d\\n\",s,StrLen(s);");
// Operations the compiler copies from Templates.HC.
"templates=%d\n",ExePrint("AbsI64(-3)*100+SignI64(-9)*10+StrLen(\"abcd\")+ToUpper('a');");
ExePrint("F64 r=Sqrt(16.0)+Abs(-2.5);\"%%5.2f\\n\",r;");
// Array dimensions must update the caller's chain; [] is inferred by the initializer.
ExePrint("class ImageItem { I32 value; U8 name[8]; };"
      "ImageItem fixed_items[2]={{10,\"First\"},{30,\"Last\"}};"
      "ImageItem inferred_items[]={{10,\"First\"},{42.75,\"Last\"}};"
      "\"arrays %%d %%d %%d %%s\\n\",sizeof(fixed_items),sizeof(inferred_items),"
      "inferred_items[1].value,inferred_items[1].name;");
ExePrint("I64 matrix[][2]={{1,2},{3,4},{5,6}};U8 inferred_text[]=\"hello\";"
      "\"dimensions %%d %%d %%d %%s\\n\",sizeof(matrix),matrix[2][1],"
      "sizeof(inferred_text),inferred_text;");
ExePrint("U0 ImageStaticArray() {"
      "static ImageItem items[]={{40,\"Static1\"},{50,\"Static2\"}};"
      "\"static array %%d %%d %%s\\n\",sizeof(items),items[1].value,items[1].name;"
      "} ImageStaticArray;");
// The rest of the boot that needs no hardware (the window manager is left out), ending in server
// mode; another task has Adam compile and print.
LBts(&sys_run_level,RLf_COMPILER);
LBts(&sys_run_level,RLf_DOC); //As MakeAdam.HC: #include reads files as DolDocs.
HomeSet("/Home");
DirMk("/Home");
LBts(&sys_run_level,RLf_HOME);
RegInit;
"registry_version=%5.3f\n",registry_version;
// Once.HC's and MakeHome.HC's steps. /Home is empty, so "~/HomeLocalize" is the root's copy.
OnceExe;
"once=%d %d\n",Bt(&sys_run_level,RLf_ONCE_ADAM),Bt(&sys_run_level,RLf_ONCE_USER);
ms_hard.scale.x=0;
ExePrint("Cd(\"/Home\");;\n#include \"~/HomeLocalize\"\n");
"mouse scale=%3.1f\n",ms_hard.scale.x;
// HomeSys.HC spawns two user tasks and tiles them. WinTileVert() walks the task ring from the
// window manager's task, which is not run, so Adam stands in. Its "/Doc" files are not on B:.
// --test skips
// what is printed between the markers: listings and the boot time.
sys_winmgr_task=adam_task;
"[homesys]\n";
ExePrint("#include \"~/HomeSys\"\n");
"\n[/homesys]\n";
"homesys=%d\n",HashFind("StartUpTasks",Fs->hash_table,HTT_FUN)!=0;
// Functions are declared too, with their default arguments.
ExePrint("CopyTree(\"B:/Test\",\"B:/Test2\");;");
"copied=%d\n",FileFind("B:/Test2/A.TXT");
//Touch() takes a CDate by value.
ExePrint("CDate t;t.date=123;t.time=0;Touch(\"B:/Test2/A.TXT\",\"\",,t);;");
FileFind("B:/Test2/A.TXT",&de);
"touched=%d\n",de.datetime.date;
//MakeBoot.HC and MakeUtils.HC.
ExePrint("Cd(\"/Adam/Opt/Boot\");;\n#include \"MakeBoot\"\n");
ExePrint("Cd(\"/Adam/Opt/Utils\");;\n#include \"MakeUtils\"\n");
"utils=%d %d\n",HashFind("BootRAM",Fs->hash_table,HTT_FUN)!=0,
      HashFind("TOSStdIns",Fs->hash_table,HTT_FUN)!=0;
// HomeWrappers.HC (with Find.HC) and HomeKeyPlugIns.HC load; F() finds the text in B:/Test.
ExePrint("#include \"/Adam/Opt/Utils/Find\"\n#include \"~/HomeWrappers\"\n");
ExePrint("Cd(\"B:/Test\");;");
"found=%d\n",ExePrint("FD(\"hello\");");
ExePrint("#include \"~/HomeKeyPlugIns\"\n");
"plugins=%d %d\n",ExePrint("StrLen(BIBLE_FILENAME);"),ExePrint("GR_PEN_BRUSHES_NUM;");
// ChkPtr() asks Linux whether the page is mapped.
"chkptr=%d %d %d\n",ChkPtr(&sys_run_level),ChkPtr(NULL),ChkPtr(0x700000000000);
// The system timer advances between any two reads.
U0 ImageTimer()
{
  I64 i,last=SysTimerRead,now,stuck=0;
  F64 t0=tS;
  for (i=0;i<20000;i++) {
    now=SysTimerRead;
    if (now<=last) stuck++;
    last=now;
  }
  "timer=%d %d\n",stuck,tS>t0;
  TimeCal;
  Busy(200);
  "calibrated=%d\n",TimeCal>1000000;
}
ImageTimer;
// A default naming a global is declared to the prompt along with its function.
I64 ImageDft(I64 a=ms_hard.pos.x+9)
{
  return a;
}
LinuxDeclGlbls;
"default=%d %d\n",ExePrint("ms_hard.pos.x=0;ImageDft;"),ExePrint("ImageDft(3);");
// Now() returns its CDate in RAX, as code compiled at the prompt expects.
"now=%d\n",ExePrint("CDate c=Now;c.date>0;");
LBts(&sys_run_level,RLf_ADAM_SERVER);
U0 ImageProbe(I64)
{
  "served=%d\n",Adam("I64 y=6;y*7;");
  Adam("\"from adam\\n\";");
  LinuxSyscall(60,0);
}
Spawn(&ImageProbe,NULL,"Probe",,adam_task);
SrvTaskCont;
