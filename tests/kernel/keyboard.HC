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
