// Run by scripts/imagerun.sh --test: let the window manager task draw frames holding a task's
// window, without VGA. The globals SysGrInit() and KbdMsInit() would set are set here.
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
kbd.scan_code_fifo=FifoI64New(0x1000);
// The screen is in text mode, where GrUpdateScrn() leaves out the graphics layers: add them here.
I64 frames=0;
U0 Frame(CDC *)
{
  GrUpdateTextBG;
  GrUpdateTextFG;
  DCBlotColor8(gr.dc2,gr.dc);
  frames++;
}
gr.fp_final_scrn_update=&Frame;
U0 WaitFrames(I64 n)
{
  I64 end=frames+n;
  while (frames<end)
    Sleep(10);
}
sys_winmgr_task=Spawn(&WinMgrTask,NULL,"Window Mgr",,adam_task);
WaitFrames(2);
CTask *t=Spawn(&WinProbe,NULL,"Probe",,adam_task);
I64 i;
WaitFrames(2);
"doc=%d\n",DocPut(t)!=0;
WinHorz(10,60,t);
WinVert(5,20,t);
LBts(&t->display_flags,DISPLAYf_SHOW);
WinToTop(t);
WaitFrames(3);
// Pixels are one byte each. The cursor blinks, so check fixed points and count only red.
I64 Pix(I64 x,I64 y) { return gr.dc2->body[y*GR_WIDTH+x]&15; }
I64 red=0;
for (i=0;i<GR_WIDTH*GR_HEIGHT;i++)
  if (gr.dc2->body[i]&15==RED) red++;
// Left, right, top and bottom border, the window's inside, the screen outside it.
"border=%d %d %d %d\n",Pix(75,100),Pix(491,100),Pix(200,36),Pix(200,172);
"inside=%d outside=%d\n",Pix(200,100),Pix(200,300);
"red=%d\n",red;
// A move shows in a later frame.
WinHorz(20,70,t);
WaitFrames(3);
"moved=%d %d\n",Pix(155,100),Pix(75,100);
LinuxSyscall(60,0);
