// Kernel/Compress.HC: TempleOS's LZW compressor (part of it in assembly), round trip.
U8 *text = "TempleOS TempleOS TempleOS: God's temple. HolyC, HolyC, HolyC compiles HolyC.";
I64 n = StrLen(text) + 1;
CArcCompress *c = CompressBuf(text, n);
"expanded size %d, compression type %d, smaller: %d\n", c->expanded_size, c->compression_type, c->compressed_size < n;
U8 *back = ExpandBuf(c);
"round trip: %d\n", !StrCmp(back, text);
"%s\n", back;
U8 zeros[4096];
MemSet(zeros, 0, 4096);
c = CompressBuf(zeros, 4096);
back = ExpandBuf(c);
"zeros: %d -> smaller than 400: %d, back ok: %d\n", c->expanded_size, c->compressed_size < 400, !MemCmp(back, zeros, 4096);
