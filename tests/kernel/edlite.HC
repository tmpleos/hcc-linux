// Kernel/EdLite.HC: the debugger's text editor, fed keys as messages, and its file:line helpers.
// Files live in memory (include/KernelFns.HH): the checks are each redraw and the saved bytes.
U8 screen[12*4*2];
text.cols=12;
text.rows=4;
text.vga_text_alias=screen;
LBtr(&sys_run_level,RLf_VGA);

U0 Key(I64 ch,I64 sc=0)
{
  Msg(MSG_KEY_DOWN,ch,sc);
}
U0 Keys(U8 *st)
{
  while (*st)
    Key(*st++);
}
//Each run starts empty and redraws once per key; Shift-ESC ends it without saving.
U0 Edit(U8 *title)
{
  Bool res;
  "== %s\n",title;
  Key(CH_SHIFT_ESC);
  res=EdLite("none");
  "res %d cursor %d msgs %d\n",res,text.raw_col,FlushMsgs;
}
Keys("ab\n");
Keys("cd");
Edit("type two lines");

Keys("abcd");
Key(0,SC_CURSOR_LEFT);
Key(0,SC_CURSOR_LEFT);
Key('\n');			//split
Key(CH_BACKSPACE);		//join again
Key(CH_BACKSPACE);		//delete 'b'
Key(0,SC_DELETE);		//delete 'c'
Edit("split, join, delete");

Keys("one\ntwo");
Key(0,SC_CURSOR_UP);
Key(CH_CTRLY);			//delete the line
Edit("delete line");

Keys("0123456789ABCD");		//wider than the window: scrolls sideways
Edit("long line");

//Print a file's bytes, with control and non-ASCII bytes as <n>.
U0 Dump(U8 *filename)
{
  I64 i,size;
  U8 *buf=FileRead(filename,&size);
  if (!buf) {
    "%s: no file\n",filename;
    return;
  }
  "%s: %d bytes [",filename,size;
  for (i=0;i<size;i++)
    if (31<buf[i]<127)
      '' buf[i];
    else
      "<%d>",buf[i];
  "]\n";
  Free(buf);
}
//Preload a file, send the queued keys, then show the result and what is on disk.
U0 EditFile(U8 *title,U8 *filename,I64 num=1,I64 flags=0,I64 end=CH_ESC)
{
  Bool res;
  "== %s\n",title;
  Key(end);
  res=EdLite(filename,num,flags);
  "res %d msgs %d\n",res,FlushMsgs;
  Dump(filename);
}

"== disk after the discarded runs above\n";
Dump("none");

//CR-LF and CR endings and the cursor byte are normalised; the NUL starts binary data, kept as is.
U8 src[18];
MemCpy(src,"ab\r\ncd\ref\n",11);
src[1]=CH_CURSOR;
MemCpy(src+11,"\0BIN?\0Z",7);
src[15]=1;
FileWrite("A",src,18);
Key(0,SC_CURSOR_DOWN);
Key('X');
EditFile("load, edit, save","A");

FileWrite("B","1\n2\n3",5);	//no final newline
Key('>');
EditFile("open at line 2","B",2);

Key('+');
EditFile("line past the end","B",9);

Key('!');
EditFile("shift-esc discards","B",1,0,CH_SHIFT_ESC);

EditFile("was-write, saved","B",1,EDF_WAS_WRITE);
EditFile("was-write, discarded","B",1,EDF_WAS_WRITE,CH_SHIFT_ESC);

Key('n');
EditFile("new file","C");

"== file:line\n";
Key(CH_ESC);
"res %d\n",EdLiteFileLine("FL:C,1");
Dump("C");

U8 *name;
I64 line;
ToFileLine("FL:C:/Dir/File.HC,123",&name,&line);
"%s %d\n",name,line;
FixSet("::/A.HC",7);
"%s\n",dbg.fix_file_line;
