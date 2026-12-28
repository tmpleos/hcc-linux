// Checked against TempleOS's own StrPrint, StrUtil, KHash, QSort and KDate code, run with scripts/kernelrun.sh.
I64 CmpI(I64 a,I64 b){return a-b;}
I64 CmpM(U8 *a,U8 *b){return *a%10-*b%10;}
U0 TestLib()
{
  U8 *e,b[256],m[40],*l="apple\0@apfel\0apricot\0banana\0";
  I64 i,j,a[50],n;
  CDateStruct ds; CDate c;
  U8 *nums="42\0 -17x\0--3\0+0x1F\0" "0b101\0" "0d99z\0" "0755\0" "zz\0";
  for(i=0;i<8;i++) { e=LstSub(i,nums); "%d,",Str2I64(e,10,&e); "%s ",e; "%d,",Str2I64(LstSub(i,nums),16,&e); "%s\n",e; }
  for(i=-1;i<4;i++) "%s ",LstSub(i,l); "\n";
  "%d %d %d %d %d %d\n",LstMatch("apple",l),LstMatch("apfel",l),LstMatch("ap",l),LstMatch("BAN",l,1),LstMatch("ban",l,2),LstMatch("x",l);
  "%d %d\n",DefineMatch("Mar","ST_MONTHS"),DefineCnt("ST_MONTHS");
  for(i=1;i<128;i<<=1) { StrCpy(b,"  Ab \t\t cD\x01 e  "); StrUtil(b,i); "%d:%Q|\n",i,b; }
  StrCpy(b,"one,two;three"); "%s|",StrFirstRem(b,",;",m); "%s|",b; "%s|",StrLastRem(b,",;",m); "%s|\n",b;
  "%s|%s|%d\n",StrFirstOcc("a.b.c","."),StrLastOcc("a.b.c","."),StrOcc("a.b.c",'.');
  "%s|%s|%s\n",StrFind("cat","concat cat cats",0),StrFind("cat","concat cat cats",6),StrFind("CAT","concat cat cats",1);
  "%X %X %X\n",HashStr(""),HashStr("hello"),HashStr("a much longer string to shift out of the top of the word");
  Seed(12345); for(i=0;i<5;i++) "%X ",RandI64; "%d %d %d %d %.6f\n",RandU16,RandI16,RandI32,RandU32,Rand;
  for(i=0;i<50;i++) a[i]=RandU16; QSortI64(a,50,&CmpI); for(i=0;i<50;i++) "%d ",a[i]; "\n";
  for(i=0;i<40;i++) m[i]=RandU16&127; QSort(m,40,1,&CmpM); for(i=0;i<40;i++) "%d ",m[i]; "\n";
  for(i=0;i<8;i++) { n=i*100007+719527; c=0; c.date=n; c.time=i*600000000; Date2Struct(&ds,c);
    "%d %d %d %d %d:%d:%d.%d.%d ",ds.year,ds.mon,ds.day_of_mon,ds.day_of_week,ds.hour,ds.min,ds.sec,ds.sec100,ds.sec10000;
    c=Struct2Date(&ds); "%X %D %T %d %d %d %d\n",c,c,c,FirstDayOfMon(n),LastDayOfMon(n),FirstDayOfYear(n),LastDayOfYear(n); }
  "%X %X %X %d\n",EndianU16(0x1234),EndianU32(0x12345678),EndianI64(0x123456789ABCDEF0),BCnt(0xFF0F);
  for(i=-12;i<13;i+=6) "%d %d %d ",FloorI64(i,5),RoundI64(i,5),i>=0&&CeilI64(i,5)==i; "\n";
  "%.6f %.6f %.6f %.6f\n",Arg(-1.0,1.0),Arg(-1.0,-1.0),Str2F64("-12.5e3",&e),Str2F64("  3.25rest",&e); "%s\n",e;
}
TestLib;
