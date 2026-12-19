I64 marker = 7;
I64 got_fun = 0, got_global = 0, got_asm = 0;

asm {
RAW_TAG::
  RET
}

U0 Demo() {}

U0 LinuxExportFun(U8 *name, U8 *addr)
{
  if (!StrCmp(name, "Demo")) got_fun = addr == &Demo;
  if (!StrCmp(name, "RAW_TAG")) got_asm = addr != 0;
}

U0 LinuxExportGlbl(U8 *name, U8 *class_name, U8 *decl, U8 *addr)
{
  if (!StrCmp(name, "marker")) got_global = addr == &marker;
}

U0 LinuxExportFuns() {}
LinuxExportFuns;
"%d %d %d\n", got_fun, got_global, got_asm;
