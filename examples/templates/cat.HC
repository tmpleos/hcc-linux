// Read stdin line by line, number the lines, count bytes.
U8 line[1024];
I64 n, lines = 0, bytes = 0;
while ((n = ReadLine(line, 1024)) >= 0) {
  lines++;
  bytes += n;
  "%4d  %s\n", lines, line;
}
"-- %d lines, %d bytes\n", lines, bytes;
