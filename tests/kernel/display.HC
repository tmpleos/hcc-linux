// Kernel/Display.HC: RawPutChar into a RAM text-mode screen, window pixel values and WinInside.
// VGA mode needs port I/O and CLI, so only text mode is run.
U8 screen[8*3*2];
U0 Show()
{
  I64 r,c,ch;
  for (r=0;r<text.rows;r++) {
    "|";
    for (c=0;c<text.cols;c++) {
      ch=screen[(r*text.cols+c)*2];
      if (!ch) ch='.';
      "%c",ch;
    }
    "|\n";
  }
  "col %d\n",text.raw_col;
}
U0 Put(U8 *st)
{
  while (*st)
    RawPutChar(*st++);
}
U0 Reset(I64 flags)
{
  MemSet(screen,0,sizeof(screen));
  text.raw_col=0;
  text.raw_flags=flags;
}
Bool vga=LBtr(&sys_run_level,RLf_VGA);
text.cols=8;
text.rows=3;
text.vga_text_alias=screen;

Reset(0);
Put("ab\tc\nde");
RawPutChar(CH_BACKSPACE);
Put("f");
Show;
"attr %02X\n",screen[1];

Reset(0);		//DolDoc commands are skipped, a doubled dollar prints one
Put("x$FG,RED$y$$$$z");
Show;
Reset(RWF_SHOW_DOLLAR);
Put("x$FG$y");
Show;

Reset(RWF_SCROLL);
Put("one\ntwo\nthree\nfour");
Show;
Reset(0);		//without RWF_SCROLL it wraps to the top
Put("one\ntwo\nthree\nfour");
Show;
if (vga) LBts(&sys_run_level,RLf_VGA);

Fs->win_left=2;
Fs->win_right=11;
Fs->win_top=1;
Fs->win_bottom=4;
WinDerivedValsUpdate(Fs);
"win %d,%d pix %d..%d,%d..%d %dx%d\n",Fs->win_width,Fs->win_height,
	Fs->pix_left,Fs->pix_right,Fs->pix_top,Fs->pix_bottom,Fs->pix_width,Fs->pix_height;
LBts(&Fs->display_flags,DISPLAYf_SHOW);
LBtr(&Fs->display_flags,DISPLAYf_NO_BORDER);
"in %d %d %d %d\n",WinInside(16,8),WinInside(15,8),WinInside(95,39),WinInside(96,39);
"border %d %d\n",WinInside(15,8,,1),WinInside(14,8,,1);
LBts(&Fs->display_flags,DISPLAYf_NO_BORDER);
"no border %d\n",WinInside(15,8,,1);
LBtr(&Fs->display_flags,DISPLAYf_SHOW);
"hidden %d\n",WinInside(16,8);
VGAFlush;
"flush %d\n",Bt(&sys_semas[SEMA_FLUSH_VGA_IMAGE],0);
