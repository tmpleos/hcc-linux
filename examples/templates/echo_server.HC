// A one-connection TCP echo server on a free port, with a client in a forked child.
I64 listener = TcpListen("127.0.0.1", 0);
I64 port = TcpPort(listener);
"listening on %d\n", port;

if (SysFork == 0) {                  // child: the client
  I64 c = TcpConnect("127.0.0.1", port);
  SysWrite(c, "ping\n", 5);
  U8 reply[16];
  I64 n = SysRead(c, reply, 15);
  reply[n] = 0;
  "client got: %s", reply;
  SysClose(c);
  SysExit(0);
}

I64 conn = TcpAccept(listener);      // parent: the server
U8 buf[256];
I64 n = SysRead(conn, buf, 256);
SysWrite(conn, buf, n);              // echo it back
SysClose(conn);
SysWait(-1);
