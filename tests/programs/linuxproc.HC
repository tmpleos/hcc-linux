// Directories, processes and sockets through the Linux helpers.
U8 names[256], buf[64], found[26];
U8 *p;
I64 i, n, listener, port, conn, client, pid;

SysMkdir("/tmp/hcc-linuxproc");
"isdir %d %d\n", IsDir("/tmp/hcc-linuxproc"), IsDir("/tmp/hcc-linuxproc/none");
FileWrite("/tmp/hcc-linuxproc/b.txt", "12345", 5);
FileWrite("/tmp/hcc-linuxproc/a.txt", "x", 1);
"size %d %d\n", FileSize("/tmp/hcc-linuxproc/b.txt"), FileSize("/tmp/hcc-linuxproc/none");
SysRename("/tmp/hcc-linuxproc/a.txt", "/tmp/hcc-linuxproc/c.txt");
n = DirRead("/tmp/hcc-linuxproc", names, 256);
"entries %d\n", n;
p = names;
for (i = 0; i < n; i++) {   // the order is the file system's own
  found[p[0] - 'a'] = 1;
  p += StrLen(p) + 1;
}
"found a %d b %d c %d\n", found[0], found[1], found[2];
"short buffer %d\n", DirRead("/tmp/hcc-linuxproc", names, 4);
"missing dir %d\n", DirRead("/tmp/hcc-linuxproc-none", names, 256) < 0;
SysUnlink("/tmp/hcc-linuxproc/b.txt");
SysUnlink("/tmp/hcc-linuxproc/c.txt");
"rmdir %d\n", SysRmdir("/tmp/hcc-linuxproc");
SysGetCwd(buf, 64);
"cwd absolute %d\n", buf[0] == '/';

"shell ok %d\n", Shell("exit 0");
"shell status %d\n", Shell("exit 7");
"shell output: ";
Shell("echo from sh");

listener = TcpListen("127.0.0.1", 0);
port = TcpPort(listener);
"listening %d\n", listener >= 0 && port > 0;
pid = SysFork();
if (!pid) {
  client = TcpConnect("127.0.0.1", port);
  SysWrite(client, "ping", 4);
  SysClose(client);
  SysExit(0);
}
conn = TcpAccept(listener);
n = SysRead(conn, buf, 63);
buf[n] = 0;
"got %d: %s\n", n, buf;
SysWait(pid);
SysClose(conn);
SysClose(listener);
"refused %d\n", TcpConnect("127.0.0.1", 1) < 0;
