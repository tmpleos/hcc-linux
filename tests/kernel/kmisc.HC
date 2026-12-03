// Kernel/KMisc.HC: byte order, note numbers, mode flags and progress bars.
"EndianI64: %X\n",EndianI64(0x1122334455667788);
"Endian twice: %X %X\n",EndianU32(EndianU32(0xDEADBEEF)),EndianU16(EndianU16(0x1234));

//Ona 60 is A 440; an octave is 12.
"Ona2Freq: %.2f %.2f %.2f %.2f\n",Ona2Freq(60),Ona2Freq(72),Ona2Freq(48),Ona2Freq(0);
"Freq2Ona: %d %d %d %d %d\n",Freq2Ona(440.5),Freq2Ona(880.5),Freq2Ona(1.0),Freq2Ona(0),Freq2Ona(-5.0);

//The setters return the previous value.
Bool a,b,c;
a=Silent; b=IsSilent; c=Silent(OFF);
"Silent: %d %d %d %d\n",a,b,c,IsSilent;
a=SysDbg(ON); b=IsSysDbg; c=SysDbg(OFF);
"SysDbg: %d %d %d %d\n",a,b,c,IsSysDbg;
a=SingleUser(ON); b=IsSingleUser; c=SingleUser(OFF);
"SingleUser: %d %d %d %d\n",a,b,c,IsSingleUser;
a=DbgMode(ON); b=IsDbgMode; c=DbgMode(OFF);
"DbgMode: %d %d %d %d\n",a,b,c,IsDbgMode;
a=IsRaw; Raw(ON); b=IsRaw;
"Raw: %d %d\n",a,b;
"Mute: %d %d\n",Mute(OFF),IsMute;

"Blink(0): %d\n",Blink(0);

sys_progresses[0].val=5;
sys_progresses[0].max=9;
ProgressBarsRst;
"progress: %d %d\n",sys_progresses[0].val,sys_progresses[0].max;
