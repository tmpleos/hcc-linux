// Kernel/StrA.HC and StrB.HC: hex, tabs, marker searches and indent scaling.
U8 buf[64],tail[64];
"PutHex: ";PutHex(0x1234ABCD,8);" ";PutHex(0xF,4);"\n";

StrCpy(buf,"a/b.c/d");
"First: %s\n",StrFirstOcc(buf,"./");
"Last: %s\n",StrLastOcc(buf,"./");
"None: %d\n",StrFirstOcc(buf,"!")==NULL && StrLastOcc(buf,"!")==NULL;
StrLastRem(buf,"/",tail);
"Rem: %s | %s\n",buf,tail;
StrLastRem(buf,"!",tail);
"Rem without marker: '%s' | %s\n",buf,tail;

I64 n=Spaces2Tabs(buf,"        a       b  c");
"Spaces2Tabs: %d %Q\n",n,buf;

U8 *s=ScaleIndent("        x",0.25);
"Scale down: %Q\n",s;
Free(s);
s=ScaleIndent("\t  x",2.0);
"Scale up: %Q\n",s;
Free(s);
s=MStrUtil("  Hi There  ",SUF_REM_LEADING|SUF_REM_TRAILING|SUF_TO_UPPER);
"MStrUtil: '%s'\n",s;
Free(s);
