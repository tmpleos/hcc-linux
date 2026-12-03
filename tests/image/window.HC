// Run by scripts/imagerun.sh --test: draw one frame holding a task's window, without VGA or the
// window manager task. Adam stands in for it, and the globals SysGrInit() would set are set here.
text.font=sys_font_std;text.aux_font=sys_font_cyrillic;
text.vga_text_alias=CAlloc(TEXT_ROWS*TEXT_COLS*sizeof(U16));
GrSetUpTables;
text.cols=TEXT_COLS;text.rows=TEXT_ROWS;
text.border_chars[2](I64)=0x0908070605040302;
text.border_chars[10](U32)=0x0D0C0B0A;
U0 WinProbe(I64)
{
  Fs->text_attr=WHITE<<4+BLUE;
  Fs->border_attr=WHITE<<4+LTBLUE;
  CDoc *doc=DocNew;
  Fs->put_doc=Fs->display_doc=doc;
  DocPrint(doc,"Hello from a window\n");
  DocPrint(doc,"$$FG,4$$red text$$FG$$ and 6*7=%d\n",6*7);
  while (TRUE)
    Sleep(10);
}
sys_winmgr_task=adam_task;
gr.dc->win_task=adam_task;
WinHorz(0,TEXT_COLS-1,adam_task);
WinVert(0,TEXT_ROWS-1,adam_task);
LBts(&adam_task->display_flags,DISPLAYf_NO_BORDER);
LBts(&adam_task->display_flags,DISPLAYf_SHOW);
adam_task->text_attr=WHITE<<4+BLUE;
CTask *t=Spawn(&WinProbe,NULL,"Probe",,adam_task);
I64 i;
for (i=0;i<10;i++) Sleep(10);
"doc=%d\n",DocPut(t)!=0;
WinHorz(10,60,t);
WinVert(5,20,t);
LBts(&t->display_flags,DISPLAYf_SHOW);
WinZBufUpdate;
GrUpdateTextBG;
GrUpdateTextFG;
GrUpdateTasks;
GrUpdateTextBG;
GrUpdateTextFG;
DCBlotColor8(gr.dc2,gr.dc);
// Pixels are one byte each. The cursor blinks, so check fixed points and count only red.
I64 Pix(I64 x,I64 y) { return gr.dc2->body[y*GR_WIDTH+x]&15; }
I64 red=0;
for (i=0;i<GR_WIDTH*GR_HEIGHT;i++)
  if (gr.dc2->body[i]&15==RED) red++;
// Left, right, top and bottom border, the window's inside, the screen outside it.
"border=%d %d %d %d\n",Pix(75,100),Pix(491,100),Pix(200,36),Pix(200,172);
"inside=%d outside=%d\n",Pix(200,100),Pix(200,300);
"red=%d\n",red;
LinuxSyscall(60,0);
