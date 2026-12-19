I64 SavedValue()
{
  I64 reg RDI value = 7;
  I64 pid = Syscall(39);
  return value + (pid > 0);
}
I64 UnbalancedAsm()
{
  asm { PUSH RSI }
  return 0;
}
I64 BranchAroundPop()
{
  asm {
    PUSH RSI
    JMP @@01
    POP RSI
@@01:
  }
  return 0;
}
I64 pid = Syscall(39);
I64 written = Syscall(1, 1, "direct syscall\n", 15);
"pid %d write %d saved %d\n", pid > 0, written, SavedValue();
"bad %d\n", Syscall(999999) < 0;
