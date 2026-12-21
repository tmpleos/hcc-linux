// For scripts/imagerun.sh, pasted after the BlkDev files. Not TempleOS source: mount a RAM drive
// with TempleOS's BlkDev and RedSea code (KMain.HC's BlkDevsInitAll, without the hardware) and
// copy onto it, from Linux, the files that start-up reads. The script replaces @TEMPLEOS@.
#define LINUX_SYS_READ	0
#define LINUX_SYS_OPEN	2
#define LINUX_SYS_CLOSE	3
#define LINUX_SYS_LSEEK	8
#define LINUX_RAM_DSK_BLKS	0x20000 //64 Meg; room for the Bible and generated demo files.

U0 LinuxCopyFile(U8 *src,U8 *dst)
{
  I64 fd,size,i,n=0;
  U8 *buf;
  if ((fd=LinuxSyscall(LINUX_SYS_OPEN,src,0))<0) {
    "LinuxDrv: cannot open %s\n",src;
    LinuxSyscall(60,1);
  }
  size=LinuxSyscall(LINUX_SYS_LSEEK,fd,0,2);
  LinuxSyscall(LINUX_SYS_LSEEK,fd,0,0);
  buf=MAlloc(size+1);
  while (n<size && (i=LinuxSyscall(LINUX_SYS_READ,fd,buf+n,size-n))>0)
    n+=i;
  LinuxSyscall(LINUX_SYS_CLOSE,fd);
  FileWrite(dst,buf,n);
  Free(buf);
}

U0 LinuxBootDrv()
{
  I64 i;
  CBlkDev *bd;
  //ADefine.HC reports where the boot loader put the Kernel's .BIN file. There is none: an empty
  //header stands in, so DD_KERNEL and DD_KERNEL_END do not describe this program.
  CBinFile *bfh=CAlloc(sizeof(CBinFile),adam_task->code_heap); //mem_boot_base is 32-bit.
  bfh->file_size=sizeof(CBinFile);
  mem_boot_base=bfh+1;
  SysDefinesLoad; //KMain.HC: the string lists ScanFlags() and printing use.
  blkdev.blkdevs=CAlloc(sizeof(CBlkDev)*BLKDEVS_NUM);
  blkdev.drvs=CAlloc(sizeof(CDrv)*DRVS_NUM);
  for (i=0;i<DRVS_NUM;i++)
    blkdev.let_to_drv[i]=&blkdev.drvs[i];
  blkdev.tmp_filename=AStrNew("~/Tmp.DD.Z");
  blkdev.home_dir=AStrNew("B:/Home");
  blkdev.boot_drv_let='B';
  bd=BlkDevNextFreeSlot('B',BDT_RAM);
  bd->max_blk=LINUX_RAM_DSK_BLKS-1;
  BlkDevAdd(bd,,TRUE,FALSE);
  Drv('B');
  LinuxCopyFile("@TEMPLEOS@/Compiler/OpCodes.DD","B:/OpCodes.DD");
  DirMk("B:/Adam");
  DirMk("B:/Adam");
  DirMk("B:/Adam/God");
  LinuxCopyFile("@TEMPLEOS@/Adam/God/Vocab.DD","B:/Adam/God/Vocab.DD"); //HolySpirit.HC GodInit
  LinuxCopyFile("@TEMPLEOS@/HomeLocalize.HC","B:/HomeLocalize.HC"); //MakeHome.HC
  //HomeWrappers.HC, HomeKeyPlugIns.HC and the Find() the wrappers call.
  DirMk("B:/Adam/Opt");
  DirMk("B:/Adam/Opt/Utils");
  LinuxCopyFile("@TEMPLEOS@/HomeWrappers.HC","B:/HomeWrappers.HC");
  LinuxCopyFile("@TEMPLEOS@/HomeKeyPlugIns.HC","B:/HomeKeyPlugIns.HC");
  //MakeUtils.HC.
  U8 *utils="MakeUtils\0Diff\0Find\0HeapLog\0LineRep\0LinkChk\0MemRep\0Merge\0Profiler\0"
	"StrUtils\0DocUtils\0ToDolDoc\0ToTXT\0TOS\0",*src,*dst;
  for (;*utils;utils+=StrLen(utils)+1) {
    src=MStrPrint("@TEMPLEOS@/Adam/Opt/Utils/%s.HC",utils);
    dst=MStrPrint("B:/Adam/Opt/Utils/%s.HC",utils);
    LinuxCopyFile(src,dst);
    Free(src);
    Free(dst);
  }
  //MakeBoot.HC, which defines the BootRAM() that TOS.HC calls.
  DirMk("B:/Adam/Opt/Boot");
  U8 *boot="MakeBoot\0BootDVD\0BootDVDIns\0BootHD\0BootHDIns\0BootMHD\0BootMHD2\0BootMHDIns\0"
	"BootRAM\0DskISO9660\0DskISORedSea\0";
  for (;*boot;boot+=StrLen(boot)+1) {
    src=MStrPrint("@TEMPLEOS@/Adam/Opt/Boot/%s.HC",boot);
    dst=MStrPrint("B:/Adam/Opt/Boot/%s.HC",boot);
    LinuxCopyFile(src,dst);
    Free(src);
    Free(dst);
  }
  //All of Doc/ and Demo/, listed by the script: help links, the pull-down menus and the demos.
  @DOCS_AND_DEMOS@
  DirMk("B:/Tmp"); //StartOS.HC makes it.
  DirMk("B:/Home");
  LinuxCopyFile("@TEMPLEOS@/HomeSys.HC","B:/Home/HomeSys.HC"); //StartOS.HC
  LinuxCopyFile("@TEMPLEOS@/PersonalMenu.DD","B:/Home/PersonalMenu.DD"); //the MENU button opens it
  LinuxCopyFile("@TEMPLEOS@/PersonalNotes.DD","B:/Home/PersonalNotes.DD");
  DirMk("B:/Adam/Gr");
  LinuxCopyFile("@TEMPLEOS@/Adam/Gr/Gr.HH","B:/Adam/Gr/Gr.HH");
  //The headers StartOS.HC includes, for the run-time compiler.
  DirMk("B:/Kernel");
  DirMk("B:/Compiler");
  LinuxCopyFile("@TEMPLEOS@/Kernel/KernelA.HH","B:/Kernel/KernelA.HH");
  LinuxCopyFile("@TEMPLEOS@/Compiler/CompilerA.HH","B:/Compiler/CompilerA.HH");
  LinuxCopyFile("@TEMPLEOS@/Kernel/KernelB.HH","B:/Kernel/KernelB.HH");
  LinuxCopyFile("@TEMPLEOS@/Kernel/KernelC.HH","B:/Kernel/KernelC.HH");
  LinuxCopyFile("@TEMPLEOS@/Compiler/CompilerB.HH","B:/Compiler/CompilerB.HH");
}
LinuxBootDrv;
