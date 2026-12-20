// Run a program in a child process and wait for it.
U8 *argv[3];
argv[0] = "/bin/echo";
argv[1] = "from the child";
argv[2] = NULL;

I64 pid = SysFork;
if (pid == 0) {
  SysExecve("/bin/echo", argv);
  SysExit(127);       // only reached if exec failed
}
I64 status;
SysWait(pid, &status);
"child exited, status %d\n", status;
