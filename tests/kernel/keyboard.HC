// Kernel/SerialDev/Keyboard.HC: scan code tables and the scan code state machine (no PS/2 port).
"%02X %02X %02X\n",Char2ScanCode('a'),Char2ScanCode('A'),Char2ScanCode('7');
"%c%c%c\n",ScanCode2Char(0x1E),ScanCode2Char(0x1E|SCF_SHIFT),ScanCode2Char(0x1E|SCF_CAPS);
U0 Name(U8 *st) { "[%s]",st; Free(st); }
Name(Char2KeyName('\n')); Name(Char2KeyName(3)); Name(Char2KeyName('x'));
Name(ScanCode2KeyName(SC_F5|SCF_CTRL|SCF_ALT)); Name(ScanCode2KeyName(0x1E|SCF_SHIFT));
"\n";
U8 last=0;
I64 sc=0;
U0 Key(U8 raw)
{
  KbdBuildSC(raw,TRUE,&last,&sc);
  if (raw!=0xE0)
    "%02X->%02X '%c' shift:%d up:%d new:%d\n",raw,sc&0xFF,ScanCode2Char(sc),
	  Bt(&sc,SCf_SHIFT),Bt(&sc,SCf_KEY_UP),Bt(&sc,SCf_NEW_KEY);
}
Key(0x2A); Key(0x2A); Key(0x23); Key(0xA3); Key(0xAA); Key(0x17);
Key(0xE0); Key(0x48); //Cursor up
// KbdHndlr() takes bytes from the FIFO the IRQ fills, and queues scan codes.
kbd.fifo2=FifoU8New(64);
kbd.scan_code_fifo=FifoI64New(64);
kbd.scan_code=0;
FifoU8Ins(kbd.fifo2,0x1E);
KbdHndlr;
I64 got=0;
FifoI64Rem(kbd.scan_code_fifo,&got);
"%d %c %d\n",kbd.cnt,ScanCode2Char(got),Bt(kbd.down_bitmap,0x1E);
//With modifier flags the table follows CTRL, SHIFT and CAPS.
"%X %X\n",Char2ScanCode(CH_CTRLA,SCF_CTRL),Char2ScanCode('A',SCF_SHIFT);
Name(ScanCode2KeyName(SC_PAGE_UP|SCF_SHIFT)); Name(ScanCode2KeyName(SC_DELETE|SCF_ALT));
Name(Char2KeyName(CH_SPACE)); Name(Char2KeyName(CH_ESC)); Name(Char2KeyName(3,FALSE));
"\n";
//KbdMsgsQue() turns queued scan codes into messages for the focus task.
sys_focus_task=Fs;
FifoI64Flush(kbd.scan_code_fifo);
FifoI64Ins(kbd.scan_code_fifo,0x1E);
FifoI64Ins(kbd.scan_code_fifo,0x1E|SCF_KEY_UP);
"last msg is key up: %d\n",KbdMsgsQue==MSG_KEY_UP;
I64 a1,a2;
I64 m=ScanMsg(&a1,&a2);
"down %d %c %X\n",m==MSG_KEY_DOWN,a1,a2;
"flushed %d, then %d\n",FlushMsgs,ScanMsg(&a1,&a2);
TaskMsg(Fs,0,MSG_KEY_DOWN,'q',0x10,0);
Bool k=ScanKey(&a1,&a2);
"key %d %c %X, again %d\n",k,a1,a2,ScanKey;
TaskMsg(Fs,0,MSG_KEY_DOWN,'w',0x11,0);
TaskMsg(Fs,0,MSG_KEY_UP,'w',0x11|SCF_KEY_UP,0);
"ScanChar %c %d\n",ScanChar,ScanChar;
TaskMsg(Fs,0,MSG_KEY_DOWN,'e',0x12,0);
a1=GetKey(&a2);
"GetKey %c %X\n",a1,a2;
//GetMsg() drops messages outside its mask.
TaskMsg(Fs,0,MSG_CMD,1,2,0);
TaskMsg(Fs,0,MSG_KEY_UP,'r',0x13,0);
m=GetMsg(&a1,&a2,1<<MSG_KEY_UP);
"GetMsg %d %c, left %d\n",m==MSG_KEY_UP,a1,FlushMsgs;
//GetS() without the editor reads keys, honouring backspace.
U0 Type(I64 ch) { TaskMsg(Fs,0,MSG_KEY_DOWN,ch,0,0); }
Type('h'); Type('x'); Type(CH_BACKSPACE); Type('i'); Type('\n');
U8 buf[8];
a1=GetS(buf,8,FALSE);
"\nGetS %d [%s]\n",a1,buf;
