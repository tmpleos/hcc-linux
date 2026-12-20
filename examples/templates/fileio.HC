// Write a file, read it back, test for it, delete it.
U8 *path = "/tmp/hcc_template.txt";
I64 size;
U8 *text = "one\ntwo\nthree\n";

FileWrite(path, text, StrLen(text));
"exists: %d, size: %d\n", FileFind(path), FileSize(path);

U8 *buf = FileRead(path, &size);
"read %d bytes:\n%s", size, buf;
Free(buf);

SysUnlink(path);
"exists after delete: %d\n", FileFind(path);
