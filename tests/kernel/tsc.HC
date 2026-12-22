// The Linux adapter must supply a real timestamp counter to TempleOS's
// input handlers and original GodPick/GodBits timing path.
I64 first=GetTSC,second=GetTSC;
"tsc advances %d\n",first>0 && second>first;
MsInit;
MsSet(10,20,0,FALSE,FALSE);
"mouse event clock %d\n",ms_hard.timestamp>=second && KbdMsEvtTime==ms_hard.timestamp;
kbd.fifo2=FifoU8New(64);
kbd.scan_code_fifo=FifoI64New(64);
kbd.timestamp=GetTSC; // Same event boundary as LiveEvents and KbdPktRead.
FifoU8Ins(kbd.fifo2,0x1E);
KbdHndlr;
"keyboard event clock %d\n",kbd.new_key_timestamp==kbd.timestamp && kbd.timestamp>ms_hard.timestamp && KbdMsEvtTime==kbd.new_key_timestamp;
