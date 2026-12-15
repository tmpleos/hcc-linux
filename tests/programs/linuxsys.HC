// Linux system calls and the helpers built on them, with no asm block in the program.
U8 line[32];
I64 size = 0, n;
U8 *back;

"argc %d\n", ArgC();
"path set %d\n", GetEnv("PATH") != NULL;
"no such var %d\n", GetEnv("HCC_SURELY_NOT_SET_XYZ") == NULL;

SysWrite(1, "raw write\n", 10);
Syscall(1, 1, "generic syscall\n", 16);

"write %d\n", FileWrite("/tmp/hcc-linuxsys.txt", "hello\nfile\n", 11);
"exists %d\n", FileFind("/tmp/hcc-linuxsys.txt");
back = FileRead("/tmp/hcc-linuxsys.txt", &size);
"read %d: %s", size, back;
SysUnlink("/tmp/hcc-linuxsys.txt");
"after unlink %d\n", FileFind("/tmp/hcc-linuxsys.txt");
"missing %d\n", FileRead("/tmp/hcc-linuxsys.txt") == NULL;

n = SysOpen("/tmp/hcc-linuxsys-missing/x", 0);
"open error %d\n", n < 0;

"stdin at eof %d\n", ReadLine(line, 32);

Sleep(20);
"clock %d\n", UnixMS() > 1700000000000;
"pid %d\n", SysGetPid() > 0;
