// Kernel/EdLite.HC: the debugger's text editor, fed keys as messages, and its file:line helpers.
// There is no disk (FileRead returns NULL, FileWrite drops the data): the check is each redraw.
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
//Each run starts empty and redraws once per key; ESC ends it.
U0 Edit(U8 *title)
{
  Bool res;
  "== %s\n",title;
  Key(CH_ESC);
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

U8 *name;
I64 line;
ToFileLine("FL:C:/Dir/File.HC,123",&name,&line);
"%s %d\n",name,line;
FixSet("::/A.HC",7);
"%s\n",dbg.fix_file_line;
