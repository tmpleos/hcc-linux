// The hardware-free part of TempleOS's boot (Kernel/KMain.HC SysGlblsInit), for running Kernel
// library code as a Linux program. Paste it after the Kernel files and before the program.
// Not TempleOS source: it repeats the table setup that the library functions rely on.

U0 LinuxBootTables()
{
  I64 i,j;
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
