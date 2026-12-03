// Kernel/KInts.HC: writing and reading entries of an interrupt table (not loaded: no LIDT).
U0 Hndlr() {}
dev.idt=CAlloc(16*256);
IntEntrySet(5,&Hndlr);
"%d %d\n",IntEntryGet(5)==&Hndlr,IntEntryGet(6)==NULL;
