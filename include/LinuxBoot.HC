// The hardware-free part of TempleOS's boot (Kernel/KMain.HC SysGlblsInit), for running Kernel
// library code as a Linux program. Paste it after the Kernel files and before the program.
// Not TempleOS source: it sets up the heap and repeats the table setup that the library functions
// rely on.

// A Linux system call from HolyC: number, then up to six arguments. Returns RAX (-errno on error).
// Keeps RSI, RDI, R10 and R11 (SYSCALL overwrites R11), as TempleOS callers expect.
asm {
LINUX_SYSCALL::
	PUSH	RBP
	MOV	RBP,RSP
	PUSH	RSI
	PUSH	RDI
	PUSH	R10
	PUSH	R11
	MOV	RAX,U64 SF_ARG1[RBP]
	MOV	RDI,U64 SF_ARG2[RBP]
	MOV	RSI,U64 SF_ARG3[RBP]
	MOV	RDX,U64 SF_ARG4[RBP]
	MOV	R10,U64 SF_ARG5[RBP]
	MOV	R8,U64 SF_ARG6[RBP]
	MOV	R9,U64 SF_ARG7[RBP]
	SYSCALL
	POP	R11
	POP	R10
	POP	RDI
	POP	RSI
	POP	RBP
	RET1	56
}
_extern LINUX_SYSCALL I64 LinuxSyscall(I64 n,I64 a1=0,I64 a2=0,I64 a3=0,I64 a4=0,I64 a5=0,I64 a6=0);

// The heap (Kernel/Mem): TempleOS hands BlkPoolsInit() the physical memory the BIOS reports; here
// the two BlkPools cover mmap'd regions (address space only: Linux backs pages as they are
// touched). As in BlkPoolsInit, the code heap is the memory from 16 MB to 2 GB, so a CTask (Spawn
// allocates it there) passes TaskValidate's `0<task<=I32_MAX`; the data heap lies above it.
// As in KStart64.HC, Adam's CTask and CHeapCtrl, the code heap's CBlkPool and the FPU state every
// task starts with are in the CSysFixedArea at SYS_FIXED_AREA (0x100000, below the program at
// 0x400000). FS points to the current task: MAlloc() and Fs read it there
// (`MOV RDX,U64 FS:CTask.addr[RBX]` in _MALLOC).
#define LINUX_CODE_HEAP_LIMIT	0x80000000
#define LINUX_DATA_HEAP_SIZE	(1<<32)
#define LINUX_SYS_MMAP	9
#define LINUX_SYS_ARCH_PRCTL	158
#define LINUX_ARCH_SET_GS	0x1001
#define LINUX_ARCH_SET_FS	0x1002

asm {
LINUX_FPU_INIT:: //KStart64.HC: the FPU state tasks start with (TaskInit copies it).
	FNINIT
	MOV	RAX,SYS_FIXED_AREA+CSysFixedArea.init_fpu_mmx
	FXSAVE	U64 [RAX]
	RET
}
_extern LINUX_FPU_INIT U0 LinuxFPUInit();

U0 LinuxBootHeap()
{
  CSysFixedArea *sfa;
  CBlkPool *bp;
  CMemBlk *m;
  CTask *task;
  //PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANONYMOUS|MAP_FIXED_NOREPLACE
  sfa=LinuxSyscall(LINUX_SYS_MMAP,SYS_FIXED_AREA,sizeof(CSysFixedArea),3,0x100022,-1,0);
  if (sfa!=SYS_FIXED_AREA) {
    "LinuxBoot: cannot map SYS_FIXED_AREA\n";
    LinuxSyscall(60,1);
  }
  LinuxFPUInit;
  //PROT_READ|PROT_WRITE|PROT_EXEC, MAP_PRIVATE|MAP_ANONYMOUS|MAP_NORESERVE|MAP_FIXED_NOREPLACE
  m=LinuxSyscall(LINUX_SYS_MMAP,SYS_16MEG_AREA_LIMIT,
	LINUX_CODE_HEAP_LIMIT-SYS_16MEG_AREA_LIMIT,7,0x104022,-1,0);
  if (m!=SYS_16MEG_AREA_LIMIT) {
    "LinuxBoot: cannot map the code heap\n";
    LinuxSyscall(60,1);
  }
  sys_code_bp=&sfa->sys_code_bp;
  BlkPoolAdd(sys_code_bp,m,(LINUX_CODE_HEAP_LIMIT-SYS_16MEG_AREA_LIMIT)>>MEM_PAG_BITS);
  mem_heap_limit=LINUX_CODE_HEAP_LIMIT-1;
  task=&sfa->adam;
  task->addr=task;
  task->task_signature=TASK_SIGNATURE_VAL;
  task->code_heap=task->data_heap=HeapCtrlInit(&sfa->adam_hc,task,sys_code_bp);
  adam_task=task;
  LinuxSyscall(LINUX_SYS_ARCH_PRCTL,LINUX_ARCH_SET_FS,task);
  //PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANONYMOUS|MAP_NORESERVE
  bp=LinuxSyscall(LINUX_SYS_MMAP,0,LINUX_DATA_HEAP_SIZE,3,0x4022,-1,0);
  if (bp(I64)<0) {
    "LinuxBoot: no memory for the data heap\n";
    LinuxSyscall(60,1);
  }
  BlkPoolInit(bp,LINUX_DATA_HEAP_SIZE>>MEM_PAG_BITS);
  sys_data_bp=bp;
  task->data_heap=HeapCtrlInit(,task,sys_data_bp);
  LBts(&sys_run_level,RLf_FULL_HEAPS);
}
LinuxBootHeap;

U0 LinuxBootTables()
{
  I64 i,j;
  ext=CAlloc(EXT_EXTS_NUM*sizeof(U8 *)); //As in KMain.HC: the table CallExtNum() calls through.
  rev_bits_table=CAlloc(256);
  set_bits_table=CAlloc(256);
  for (i=0;i<256;i++)
    for (j=0;j<8;j++) {
      if (Bt(&i,7-j))	LBts(rev_bits_table+i,j);
      if (Bt(&i,j))	set_bits_table[i]++;
    }
  // Top of the mapped address space; ExpandBuf() rejects sizes above it.
  mem_mapped_space=1<<47;
  // ChkCodePtr() asks the page tables whether code is mapped.  Linux's own are out of reach:
  // this level 2 table (2 Meg pages) marks the program and code heap present, 4 Meg and up.
  U64 *pml2=CAlloc(sizeof(U64)*(LINUX_CODE_HEAP_LIMIT>>21));
  for (i=2;i<LINUX_CODE_HEAP_LIMIT>>21;i++)
    pml2[i]=1;
  *MEM_PML2(U64 *)=pml2;
  dbg.fun_seg_cache=CAlloc(FUN_SEG_CACHE_SIZE*sizeof(CFunSegCache));
  pow10_I64=CAlloc(sizeof(F64)*(308+308+1));
  for (i=-308;i<309;i++)
    pow10_I64[i+309]=Pow10(i);
}
LinuxBootTables;

// Print() hands its text to PutS() (Kernel/KeyDev.HC), which offers it to the StdOut devices.
// There is no window manager to draw it: the device here writes it to Linux's stdout.
#define LINUX_SYS_WRITE	1

Bool LinuxPutS(U8 *st)
{
  I64 n=StrLen(st),i;
  while (n>0 && (i=LinuxSyscall(LINUX_SYS_WRITE,1,st,n))>0) {
    st+=i;
    n-=i;
  }
  return TRUE;
}

Bool LinuxPutKey(I64 ch,I64)
{
  LinuxSyscall(LINUX_SYS_WRITE,1,&ch,1);
  return TRUE;
}
KeyDevInit;
KeyDevAdd(&LinuxPutKey,&LinuxPutS,0x50000000,FALSE); //Before the raw VGA screen (0x60000000).

// Kernel/KMain.HC's Reboot() resets the machine; here it ends the process (Sched.HC jumps to it
// on <CTRL-ALT-DEL>).
U0 Reboot()
{
  LinuxSyscall(60,0);
}

// Tasks (Kernel/Sched.HC, KTask.HC, Job.HC) run on Linux as they do on one TempleOS core.
// TempleOS runs in ring 0; a Linux process may not run HLT, IRETQ or WRMSR, which Sched.HC uses
// to idle, switch to a task and set the FS/GS base. They fault (SIGSEGV), and LinuxTrap does
// what they would have done, then the task continues after the instruction. (CLI and STI are
// left out by hcc.) TempleOS's timer interrupt (IRQ_TIMER, IntCore0TimerHndlr) counts jiffies
// and returns to the interrupted task; here a SIGALRM every jiffy does the same, so time passes
// while tasks run, not only while the core idles. The handler runs on its own stack, as task
// stacks are small.
#define LINUX_SYS_RT_SIGACTION	13
#define LINUX_SYS_NANOSLEEP	35
#define LINUX_SYS_SETITIMER	38
#define LINUX_SYS_GETRLIMIT	97
#define LINUX_SYS_SIGALTSTACK	131
#define LINUX_SYS_CLOCK_GETTIME	228
#define LINUX_SYS_EXIT_GROUP	231
#define LINUX_SIGSEGV	11
#define LINUX_SIGALRM	14
#define LINUX_SIGILL	4
#define LINUX_SIGBUS	7
#define LINUX_SIGFPE	8
//ucontext_t: uc_mcontext.gregs[] starts at byte 40; register numbers from <sys/ucontext.h>.
#define LINUX_UC_GREGS	40
#define LG_RDX		12
#define LG_RAX		13
#define LG_RCX		14
#define LG_RSP		15
#define LG_RIP		16
#define LG_EFL		17
//RFLAGS bits a ring 3 IRETQ may set: CF PF AF ZF SF DF OF.
#define LINUX_USER_FLAGS	0xCD5
#define LINUX_TRAP_STK	0x10000

I64 linux_boot_ns;

I64 LinuxNs()
{//CLOCK_MONOTONIC in ns.
  I64 ts[2];
  LinuxSyscall(LINUX_SYS_CLOCK_GETTIME,1,ts);
  return ts[0]*1000000000+ts[1];
}

I64 LinuxTimerTicks()
{//Ticks of SYS_TIMER_FREQ since boot.
  return (LinuxNs-linux_boot_ns)/1000*SYS_TIMER_FREQ/1000000;
}

I64 LinuxTimer()
{//SysTimerRead() adds cnts.timer to what has passed of the jiffy: bring that up to date, and nothing has.
//Reading the PC's chip takes three port accesses of about 1us, so TimeCal() relies on two reads differing.
  static I64 last=0;
  I64 now;
  do now=LinuxTimerTicks;
  while (last<=now<last+4);
  cnts.timer=last=now;
  return SYS_TIMER0_PERIOD;
}

fp_linux_timer=&LinuxTimer;

I64 linux_tz_secs=0; //Local time minus UTC. The clock chip keeps local time.

U0 LinuxRTC()
{//Fill in the clock chip's registers, which NowDateTimeStruct() reads.
  I64 ts[2];
  CDate cdt;
  CDateStruct ds;
  LinuxSyscall(LINUX_SYS_CLOCK_GETTIME,0,ts); //CLOCK_REALTIME
  ts[0]+=linux_tz_secs;
  cdt.time=0;
  cdt.date=YearStartDate(1970)+ts[0]/86400;
  Date2Struct(&ds,cdt);
  linux_rtc[0]=ts[0]%60;
  linux_rtc[2]=ts[0]/60%60;
  linux_rtc[4]=ts[0]/3600%24;
  linux_rtc[6]=ds.day_of_week;
  linux_rtc[7]=ds.day_of_mon;
  linux_rtc[8]=ds.mon;
  linux_rtc[9]=ds.year-2000;
  linux_rtc[0xB]=6; //Binary, 24 hours.
}
fp_linux_rtc=&LinuxRTC;

I64 linux_idle_ns=0;

//For the live window, where one program's fault must not end the others.
Bool linux_recover=FALSE;
//Called every jiffy with the interrupted address. TRUE: break the current task.
Bool (*fp_linux_tick)(U8 *rip)=NULL;
I64 linux_throw_ch,linux_throw_adr;

U0 LinuxThrow()
{//LinuxTrap() makes a task call this from wherever it was. It does not return there.
  if (linux_throw_ch=='Break') {//As Break() does.
    TaskRstAwaitingMsg;
    FlushMsgs;
  } else
    "\nFault at %X, address %X\n",Caller,linux_throw_adr;
  if (Fs->next_except==&Fs->next_except)
    Exit; //Nobody catches it: only this task ends.
  throw(linux_throw_ch);
}

Bool LinuxTaskCall(I64 *g,I64 ch,I64 adr)
{//Have the interrupted task call LinuxThrow(). FALSE: the system needs this task.
  I64 *s;
  if (Fs->next_except==&Fs->next_except && (Fs==adam_task || Fs==sys_winmgr_task))
    return FALSE;
  linux_throw_ch=ch;
  linux_throw_adr=adr;
  s=g[LG_RSP]-=8;
  *s=g[LG_RIP];
  g[LG_RIP]=&LinuxThrow;
  return TRUE;
}

U0 LinuxFault(I64 *g,U8 *info)
{
  if (!linux_recover || !LinuxTaskCall(g,'Fault',*(info+16)(I64 *))) {
    "LinuxBoot: fault at %X, address %X\n",g[LG_RIP],*(info+16)(I64 *);
    LinuxSyscall(LINUX_SYS_EXIT_GROUP,139);
  }
}

U0 LinuxTrap(I64 sig,U8 *info,U8 *uc)
{//Called by LINUX_TRAP_ENTRY with the signal's ucontext.
  I64 *g=uc+LINUX_UC_GREGS,*s,msr,val,ts[2];
  U8 *rip=g[LG_RIP];
  if (sig==LINUX_SIGALRM) {//The timer interrupt.
    val=LinuxNs-linux_boot_ns;
    cnts.jiffies=val*JIFFY_FREQ/1000000000;
    //The interrupt also counts the jiffies the core idled, for the CPU load.
    cpu_structs->total_jiffies=cnts.jiffies;
    cpu_structs->idle_pt_hits=linux_idle_ns*JIFFY_FREQ/1000000000;
    //SysTimerRead() brings this up to date by itself (LinuxTimer).
    cnts.timer=val/1000*SYS_TIMER_FREQ/1000000;
    if (fp_linux_tick && (*fp_linux_tick)(rip))
      LinuxTaskCall(g,'Break',0);
  } else if (sig!=LINUX_SIGSEGV)
    LinuxFault(g,info);
  else if (rip[0]==0xF4) {//HLT: the core idles until the timer interrupt, which counts a jiffy.
    ts[0]=0;
    ts[1]=1000000000/JIFFY_FREQ;
    val=LinuxNs;
    LinuxSyscall(LINUX_SYS_NANOSLEEP,ts);
    linux_idle_ns+=LinuxNs-val;
    cnts.jiffies=1+(LinuxNs-linux_boot_ns)*JIFFY_FREQ/1000000000;
    g[LG_RIP]++;
  } else if (rip[0]==0xFA || rip[0]==0xFB) {//CLI, STI in code compiled at run time.
    g[LG_RIP]++;
  } else if (rip[0]==0x48 && rip[1]==0xCF) {//IRETQ: pops RIP, CS, RFLAGS, RSP, SS.
    s=g[LG_RSP];
    g[LG_RIP]=s[0];
    g[LG_EFL]=(g[LG_EFL]&~LINUX_USER_FLAGS)|(s[2]&LINUX_USER_FLAGS);
    g[LG_RSP]=s[3];
  } else if (rip[0]==0x0F && rip[1]==0x30 &&
	((msr=g[LG_RCX]&0xFFFFFFFF)==IA32_FS_BASE || msr==IA32_GS_BASE)) {//WRMSR
    val=(g[LG_RDX]<<32)|(g[LG_RAX]&0xFFFFFFFF);
    if (msr==IA32_FS_BASE)
      LinuxSyscall(LINUX_SYS_ARCH_PRCTL,LINUX_ARCH_SET_FS,val);
    else
      LinuxSyscall(LINUX_SYS_ARCH_PRCTL,LINUX_ARCH_SET_GS,val);
    g[LG_RIP]+=2;
  } else if (rip[0]==0xCD && rip[1]==I_DBG) {//Panic(): there is no debugger.
    if (dbg.msg)
      "%s\n",dbg.msg;
    LinuxSyscall(LINUX_SYS_EXIT_GROUP,1);
  } else
    LinuxFault(g,info);
}

asm {
LINUX_TRAP_ENTRY:: //Signal handler: RDI=signal, RSI=siginfo, RDX=ucontext (System V).
	PUSH	RDX
	PUSH	RSI
	PUSH	RDI
	CALL	&LinuxTrap
	RET
LINUX_SIGRETURN::
	MOV	EAX,15	//rt_sigreturn
	SYSCALL
LINUX_TRAP_INIT:: //rt_sigaction(sig,{handler,flags,restorer,mask},NULL,8)
	PUSH	RBP
	MOV	RBP,RSP
	PUSH	RSI
	PUSH	RDI
	PUSH	R10
	PUSH	R11
	PUSH	0
	MOV	RAX,LINUX_SIGRETURN
	PUSH	RAX
	PUSH	0x1C000004	//SA_SIGINFO|SA_RESTORER|SA_ONSTACK|SA_RESTART
	MOV	RAX,LINUX_TRAP_ENTRY
	PUSH	RAX
	MOV	EAX,LINUX_SYS_RT_SIGACTION
	MOV	RDI,U64 SF_ARG1[RBP]
	MOV	RSI,RSP
	XOR	EDX,EDX
	MOV	R10,8
	SYSCALL
	ADD	RSP,32
	POP	R11
	POP	R10
	POP	RDI
	POP	RSI
	POP	RBP
	RET1	8
}
_extern LINUX_TRAP_INIT I64 LinuxTrapInit(I64 sig);

U0 LinuxBootAdamStk()
{//Adam runs on the process's stack.  Describe it in Adam's CTaskStk, so UnusedStk() is right:
 //the header goes near the lowest address RLIMIT_STACK lets the stack grow to.
  I64 rl[2],size=0x800000; //Used when there is no limit.
  CTaskStk *stk;
  if (!LinuxSyscall(LINUX_SYS_GETRLIMIT,3,rl) && 0<rl[0]<size)
    size=rl[0];
  size-=size>>3; //Above RSP: the callers' frames, argv and the environment.
  stk=(GetRSP-size)&~15;
  stk->next_stk=NULL;
  stk->stk_ptr=NULL;
  stk->stk_size=size+0x1000; //Reaches over the frames of LinuxBootAdamStk()'s callers.
  Free(adam_task->stk);
  adam_task->stk=stk;
}

U0 LinuxBootTasks()
{//KStart64.HC's TaskInit of Adam, then MultiProc.HC's Core0Init and CPUStructInit for CPU 0.
  CCPU *c;
  I64 st[4];
  linux_boot_ns=LinuxNs;
  st[0]=MAlloc(LINUX_TRAP_STK);
  st[1]=0;
  st[2]=LINUX_TRAP_STK;
  LinuxSyscall(LINUX_SYS_SIGALTSTACK,st,0);
  if (LinuxTrapInit(LINUX_SIGSEGV) || LinuxTrapInit(LINUX_SIGALRM) ||
	LinuxTrapInit(LINUX_SIGILL) || LinuxTrapInit(LINUX_SIGBUS) || LinuxTrapInit(LINUX_SIGFPE)) {
    "LinuxBoot: no signal handlers\n";
    LinuxSyscall(60,1);
  }
  TaskInit(adam_task,0);
  LinuxBootAdamStk;
  StrCpy(adam_task->task_name,"Adam Task CPU00");
  StrCpy(adam_task->task_title,adam_task->task_name);
  adam_task->title_src=TTS_TASK_NAME;
  adam_task->gs=cpu_structs=CAlloc(sizeof(CCPU)*MP_PROCESSORS_NUM,adam_task->code_heap);
  c=cpu_structs;
  c->addr=c;
  c->idle_factor=0.01;
  QueInit(&c->next_dying);
  c->seth_task=adam_task;
  //KStart32.HC's start values: one core, until Core0StartMP counts the others.
  mp_cnt=mp_cnt_initial=mp_cnt_lock=1;
  LinuxSyscall(LINUX_SYS_ARCH_PRCTL,LINUX_ARCH_SET_GS,c);
  c->idle_task=Spawn(0,NULL,"Idle Task",,adam_task,,0);
  LBts(&c->idle_task->task_flags,TASKf_IDLE);
  st[0]=st[2]=0; //setitimer(ITIMER_REAL): a SIGALRM every jiffy.
  st[1]=st[3]=1000000/JIFFY_FREQ;
  LinuxSyscall(LINUX_SYS_SETITIMER,0,st,0);
}
U0 LinuxExportFun(U8 *name,U8 *addr)
{//Enter a function in Adam's hash table, which every task searches, as the loader does.
  CHashExport *e=CAlloc(sizeof(CHashExport),adam_task->data_heap);
  e->str=StrNew(name,adam_task->data_heap);
  e->type=HTT_EXPORT_SYS_SYM|HTF_IMM; //A fixed address: asm CALLs adjust for it.
  e->val=addr;
  HashAdd(e,adam_task->hash_table);
}
class CLinuxGlbl
{
  CLinuxGlbl *next;
  U8 *name,*class_name,*decl;
} *linux_glbls;
U0 LinuxExportGlbl(U8 *name,U8 *class_name,U8 *decl,U8 *addr)
{//Export a global's address; keep its declaration for when the headers are loaded.
  CLinuxGlbl *g=CAlloc(sizeof(CLinuxGlbl),adam_task->data_heap);
  g->name=name;
  g->class_name=class_name;
  g->decl=decl;
  g->next=linux_glbls;
  linux_glbls=g;
  LinuxExportFun(name,addr);
}
U0 LinuxExportFuns()
{//hcc adds a LinuxExportFun() call here for every function in the program, and a
 //LinuxExportGlbl() call for every global.
}
LinuxBootTasks;
LinuxExportFuns;
Bool LinuxFarCall32(U0 (*fp_addr)())
{//KernelC.HH names _FAR_CALL32, but a Linux process has no 32-bit mode to call into.
  return FALSE;
}
LinuxExportFun("_FAR_CALL32",&LinuxFarCall32);
//KStart64.HC's reboot-to-RAM code, which BootRAM.HC copies high, needs real hardware and is not in
//the image: an empty range stands in for it.
LinuxExportFun("SYS_RAM_REBOOT",&LinuxFarCall32);
LinuxExportFun("SYS_RAM_REBOOT_END",&LinuxFarCall32);
