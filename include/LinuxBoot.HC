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
// one BlkPool covers an mmap'd region (address space only: Linux backs pages as they are touched).
// MAlloc(size) with no task allocs from the current task, read through the FS register
// (`MOV RDX,U64 FS:CTask.addr[RBX]` in _MALLOC), so FS points to a CTask standing in for Adam.
#define LINUX_HEAP_SIZE	(1<<32)
#define LINUX_SYS_MMAP	9
#define LINUX_SYS_ARCH_PRCTL	158
#define LINUX_ARCH_SET_FS	0x1002

U0 LinuxBootHeap()
{
  CBlkPool *bp;
  CTask *task;
  CHeapCtrl *hc;
  //PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANONYMOUS|MAP_NORESERVE
  bp=LinuxSyscall(LINUX_SYS_MMAP,0,LINUX_HEAP_SIZE,3,0x4022,-1,0);
  if (bp(I64)<0) {
    "LinuxBoot: no memory for the heap\n";
    LinuxSyscall(60,1);
  }
  BlkPoolInit(bp,LINUX_HEAP_SIZE>>MEM_PAG_BITS);
  sys_code_bp=sys_data_bp=bp;
  //The task and its heap ctrl come straight from the BlkPool, as there is no heap yet.
  task=MemPagAlloc((sizeof(CTask)+sizeof(CHeapCtrl)+MEM_PAG_SIZE-1)>>MEM_PAG_BITS,bp);
  MemSet(task,0,sizeof(CTask)+sizeof(CHeapCtrl));
  hc=task(U8 *)+sizeof(CTask);
  task->addr=task;
  task->task_signature=TASK_SIGNATURE_VAL;
  task->code_heap=task->data_heap=HeapCtrlInit(hc,task,bp);
  Fs=adam_task=task;
  LinuxSyscall(LINUX_SYS_ARCH_PRCTL,LINUX_ARCH_SET_FS,task);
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
  pow10_I64=CAlloc(sizeof(F64)*(308+308+1));
  for (i=-308;i<309;i++)
    pow10_I64[i+309]=Pow10(i);
}
LinuxBootTables;
