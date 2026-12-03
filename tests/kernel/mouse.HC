// Kernel/SerialDev/Mouse.HC: PS/2 packets to a screen position (no mouse port).
text.cols=GR_WIDTH/FONT_WIDTH;
text.rows=GR_HEIGHT/FONT_HEIGHT;
KbdMsInit;
MsInit;
ms_hard.installed=TRUE;
ms_hard.pkt_size=4;
U0 Pkt(U8 b0,U8 b1,U8 b2,U8 b3=0)
{
  FifoU8Ins(ms_hard.fifo2,b0);
  FifoU8Ins(ms_hard.fifo2,b1);
  FifoU8Ins(ms_hard.fifo2,b2);
  FifoU8Ins(ms_hard.fifo2,b3);
  KbdMsHndlr(FALSE,FALSE);
  "pos %d,%d,%d bttns %d%d evt %d\n",ms_hard.pos.x,ms_hard.pos.y,ms_hard.pos.z,
	ms_hard.bttns[0],ms_hard.bttns[1],ms_hard.evt;
}
Pkt(0x08,20,10);	//right 20, up 10
Pkt(0x39,0xF6,0xFC);	//left 10, down 4, left button
Pkt(0x0A,0,0,0x01);	//right button, wheel +1
Pkt(0x08,0,0,0x0F);	//wheel -1
MsUpdate(100,50,0,TRUE,FALSE);
"%d,%d text %d,%d l %d\n",ms.pos.x,ms.pos.y,ms.pos_text.x,ms.pos_text.y,
	Bt(&kbd.scan_code,SCf_MS_L_DOWN);
ms_grid.snap=TRUE;
MsUpdate(101,53,0,FALSE,FALSE);
"snap %d,%d\n",ms.pos.x,ms.pos.y;
ms_grid.snap=FALSE;
MsUpdate(-5,100000,0,FALSE,FALSE);
"clamp %d,%d\n",ms.pos.x,ms.pos.y;
//MsSet() moves both the screen and the hardware position; omitted values are kept.
MsSet(200,120);
"set %d,%d hard %d,%d\n",ms.pos.x,ms.pos.y,ms_hard.pos.x,ms_hard.pos.y;
MsSet(,,,TRUE);
"kept %d,%d l %d r %d\n",ms.pos.x,ms.pos.y,ms.lb,ms.rb;
ms_hard.timestamp=5; kbd.new_key_timestamp=9;
I64 t1=KbdMsEvtTime;
ms_hard.timestamp=12;
"evt time %d %d\n",t1,KbdMsEvtTime;
