// Kernel/KDefine.HC: DEFINE strings and lists, and the colour strings built on them.
SysDefinesLoad;
"%s %s %d\n",DefineSub(2,"ST_DAYS_OF_WEEK"),DefineSub(11,"ST_MONTHS"),DefineCnt("ST_COLORS");
"%d %d\n",DefineMatch("Friday","ST_DAYS_OF_WEEK"),DefineMatch("Frogday","ST_DAYS_OF_WEEK");
"%d\n",DefineSub(7,"ST_DAYS_OF_WEEK")==NULL;
DefineLoad("MY_STR","plain");
DefinePrint("MY_FMT","%d-%s",42,"x");
"%s %s\n",Define("MY_STR"),Define("MY_FMT");
DefineLstLoad("MY_LST","a\0@b\0c\0");
"%d %s %s\n",DefineCnt("MY_LST"),DefineSub(0,"MY_LST"),DefineSub(1,"MY_LST");
U8 buf[128];
"%s\n",Color2Str(buf,Str2ColorU32("red"));
"%s\n",Color2Str(buf,Str2ColorU32("HALF|BLUE"));
"%X %d\n",Str2ColorU16("12"),Str2ColorU16("nocolour")==COLOR_INVALID;
try
  Define("MISSING");
catch {
  Fs->catch_except=TRUE;
  "caught %d\n",Fs->except_ch=='UndefDef';
}
