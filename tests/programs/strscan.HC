// StrScan(), the opposite of StrPrint(), Str2Date(), and "%F", which prints a file.
I64 a,b,c;
F64 f;
U8 name[32],ch,*np=name,*rest;
rest=StrScan("12,-7,0x1F;tail","%d,%d,%d;",&a,&b,&c);
"%d %d %d '%s'\n",a,b,c,rest;
StrScan("ff 101 2.5e2","%X %b %f",&a,&b,&f);
"%d %d %.1f\n",a,b,f;
StrScan("Terry x 1234567","%s %C %3d%d",&np,&ch,&a,&b);
"%s %c %d %d\n",name,ch,a,b;
StrScan("Tuesday=on 100%!","%Z=%z %d%%",&a,"ST_DAYS_OF_WEEK",&b,"off\0on\0",&c);
"%d %d %d\n",a,b,c;
StrScan("abcdef","%*s%c",4,&np,&ch);
"%s %c\n",name,ch;
try StrScan("1 2","%d %d",&a);
catch { "caught %c\n",Fs->except_ch; Fs->catch_except=TRUE; }

local_time_offset=0;
"%D %D %D\n",Str2Date("8/1/2003"),Str2Date("12/31/99"),Str2Date(" 2 / 5 / 24 ");
"%D %D %D %D\n",Str2Date("sm(2/5/24)"),Str2Date("EM(2/5/24)"),Str2Date("SY(2/5/24)+3"),Str2Date("EY(2/5/24)-1");
CDate d;
StrScan("on 3/4/2020.","on %D.",&d);
"%D %d\n",d,(Str2Date("*+7")-Now+(1<<20))>>32;

FileWrite("/tmp/hcc_strscan_test.txt","two\nlines",9);
"[%F]\n","/tmp/hcc_strscan_test.txt";
SysUnlink("/tmp/hcc_strscan_test.txt");
"[%F]\n","/tmp/hcc_strscan_test.txt";
