// For scripts/imagerun.sh, pasted before the Compiler files. TempleOS compiles the Compiler on its
// own, against KernelC.HH; in one unit, Kernel definitions that omit the header's default arguments
// hide them. hcc ignores `extern` prototypes, so such functions are redefined here as wrappers:
// code from here on calls the wrapper.
U0 (*img_sys_sym_imports_resolve)(U8 *st_ptr,I64 ld_flags)=&SysSymImportsResolve;
U0 SysSymImportsResolve(U8 *st_ptr,I64 ld_flags=0)
{
  (*img_sys_sym_imports_resolve)(st_ptr,ld_flags);
}
