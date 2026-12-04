// Usage: ./wordfreq < file.txt
// Line, word and byte counts, then the 10 most common words.
class CWord
{
  CWord *next;
  I64 count;
  U8 text[48];	// longer words are cut
};

CWord *table[4096];
I64 distinct = 0;

I64 Read(U8 *buf, I64 size)
{
  I64 got = 0;
  asm {
    XOR RAX,RAX
    XOR RDI,RDI
    MOV RSI,&buf[RBP]
    MOV RDX,&size[RBP]
    SYSCALL
    MOV &got[RBP],RAX
  }
  return got;
}

U0 Add(U8 *s)
{
  I64 h = 0, i;
  CWord *w;
  for (i = 0; s[i]; i++)
    h = (h * 31 + s[i]) & 4095;
  for (w = table[h]; w; w = w->next)
    if (!StrCmp(w->text, s)) {
      w->count++;
      return;
    }
  w = MAlloc(sizeof(CWord));
  if (!w) throw('NoMem');
  StrCpy(w->text, s);
  w->count = 1;
  w->next = table[h];
  table[h] = w;
  distinct++;
}

U0 Top(I64 limit)
{
  CWord *w, *best;
  I64 i, k;
  for (k = 0; k < limit; k++) {
    best = 0;
    for (i = 0; i < 4096; i++)
      for (w = table[i]; w; w = w->next)
	if (w->count > 0 && (!best || w->count > best->count ||
	      w->count == best->count && StrCmp(w->text, best->text) < 0))
	  best = w;
    if (!best) return;
    "%7d  %s\n", best->count, best->text;
    best->count = -best->count;	// printed
  }
}

U0 Main()
{
  U8 buf[4096], word[48];
  I64 got, i, c, n = 0, lines = 0, words = 0, bytes = 0;
  while ((got = Read(buf, 4096)) > 0) {
    bytes += got;
    for (i = 0; i < got; i++) {
      c = buf[i];
      if (c == '\n') lines++;
      if (c >= 'A' && c <= 'Z') c += 'a' - 'A';
      // Bytes above 127 keep UTF-8 words whole.
      if (c >= 'a' && c <= 'z' || c >= '0' && c <= '9' || c == '\'' || c >= 128) {
	if (n < 47) word[n++] = c;
      } else if (n) {
	word[n] = 0;
	Add(word);
	words++;
	n = 0;
      }
    }
  }
  if (n) {
    word[n] = 0;
    Add(word);
    words++;
  }
  "lines %d  words %d  bytes %d  distinct %d\n\n", lines, words, bytes, distinct;
  Top(10);
}

Main;
