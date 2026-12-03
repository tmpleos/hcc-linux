// TempleOS's exceptions (Kernel/KExcept.HC): a catch block that does not set Fs->catch_except
// passes the exception on.
U0 Thr(I64 ch) { throw(ch); }
I64 Catch()
{
  try {
    Thr('A');
    "not reached\n";
  } catch {
    "got %c\n",Fs->except_ch;
    Fs->catch_except=TRUE;
  }
  return 1;
}
I64 Ret()
{
  try {
    Thr('R');
  } catch {
    Fs->catch_except=TRUE;
    return 7;
  }
  return 0;
}
U0 Nest()
{
  try {
    try
      Thr('N');
    catch
      "inner %c\n",Fs->except_ch;
    "not reached\n";
  } catch {
    "outer %c\n",Fs->except_ch;
    Fs->catch_except=TRUE;
  }
  "after\n";
}
I64 i,n=0;
"%d\n",Catch;
for (i=0;i<10000;i++)
  n+=Ret;
"%d\n",n;
Nest;
while (TRUE) {
  try
    break;
  catch
    "not reached\n";
}
"queue empty:%d\n",Fs->next_except==&Fs->next_except;
