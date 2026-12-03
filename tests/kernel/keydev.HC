// Kernel/KeyDev.HC: the StdOut device chain and CTRL-ALT callbacks.
U8 got[64];
I64 n=0;
Bool Cap(I64 ch,I64) { got[n++]=ch; got[n]=0; return TRUE; }
U0 Show(U8 *tag) { U8 buf[64]; StrCpy(buf,got); n=0; got[0]=0; "%s [%s]\n",tag,buf; }

//Without put_s, PutS() feeds put_key a char at a time, and stops the chain.
CKeyDevEntry *e=KeyDevAdd(&Cap,NULL,0x45000000);
PutS("abc"); PutKey('d'); PutChars('gfe'); PutKey(0,0);
KeyDevRem(e);
Show("captured");
//A device with the same priority replaces the old one.
Bool Cap2(I64 ch,I64) { got[n++]=ch-32; got[n]=0; return TRUE; }
KeyDevAdd(&Cap,NULL,0x45000000);
e=KeyDevAdd(&Cap2,NULL,0x45000000);
PutKey('x');
KeyDevRem(e);
Show("replaced");
//Key descriptions only reach devices that ask for them.
e=KeyDevAdd(&Cap,NULL,0x45000000);
PutKey('y',SCF_KEY_DESC);
KeyDevRem(e);
Show("desc to plain");
e=KeyDevAdd(&Cap,NULL,0x45000000,TRUE);
PutKey('y',SCF_KEY_DESC);
KeyDevRem(e);
Show("desc to desc dev");
//Nothing is output while silent.
e=KeyDevAdd(&Cap,NULL,0x45000000);
Silent(ON); PutS("no"); PutKey('n'); Silent(OFF);
KeyDevRem(e);
Show("silent");

KeyDescSet("Cmd /%s %d","Test",7);
"%s\n",keydev.desc;

U0 Hndlr(I64) {}
CtrlAltCBSet('q',&Hndlr,"plain","shifted",TRUE);
I64 q='Q'-'A';
"cb %d %s %s irq %d\n",keydev.fp_ctrl_alt_cbs[q]==&Hndlr,keydev.ctrl_alt_no_shift_descs[q],
	keydev.ctrl_alt_shift_descs[q],Bt(&keydev.ctrl_alt_in_irq_flags,q);
CtrlAltCBSet('Q',NULL);
"cleared %d %d %d irq %d\n",keydev.fp_ctrl_alt_cbs[q]==NULL,keydev.ctrl_alt_no_shift_descs[q]==NULL,
	keydev.ctrl_alt_shift_descs[q]==NULL,Bt(&keydev.ctrl_alt_in_irq_flags,q);

CtrlAltDel(0); CtrlAltC(0); CtrlAltN(0); CtrlAltX(0);
"flags %d %d %d %d\n",Bt(sys_ctrl_alt_flags,CTRL_ALT_DEL),Bt(sys_ctrl_alt_flags,CTRL_ALT_C),
	Bt(sys_ctrl_alt_flags,CTRL_ALT_TAB),Bt(sys_ctrl_alt_flags,CTRL_ALT_X);
