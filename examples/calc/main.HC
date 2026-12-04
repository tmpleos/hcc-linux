// Reads one expression per line from stdin.
I64 ReadByte()
{
  U8 b = 0;
  I64 got = 0;
  asm {
    XOR RAX,RAX
    XOR RDI,RDI
    LEA RSI,&b[RBP]
    MOV RDX,1
    SYSCALL
    MOV &got[RBP],RAX
  }
  if (got != 1) return -1;
  return b;
}

U0 Repl()
{
  U8 line[256];
  I64 c = 0, n;
  while (c >= 0) {
    n = 0;
    while ((c = ReadByte) >= 0 && c != '\n')
      if (n < 255) line[n++] = c;
    line[n] = 0;
    if (n) {
      try
        "%.6f\n", Eval(line);
      catch
        "error: %s\n", &except_ch;
    }
  }
}

Repl;
