// Kernel/KInts.HC: writing and reading entries of an interrupt table (not loaded: no LIDT).
U0 Hndlr() {}
dev.idt=CAlloc(16*256);
IntEntrySet(5,&Hndlr);
"%d %d\n",IntEntryGet(5)==&Hndlr,IntEntryGet(6)==NULL;
//The asm labels: IntMPCrash()'s address, and INT_WAKE's code.
"%d %d\n",*INT_MP_CRASH_ADDR(U32 *)==&IntMPCrash,*INT_WAKE(U8 *)!=0;
