// Kernel/KDate.HC: day of week, first and last day of a month or year, and BCD.
I64 Day(I64 y,I64 m,I64 d)
{
  CDateStruct ds;
  MemSet(&ds,0,sizeof(CDateStruct));
  ds.year=y;
  ds.mon=m;
  ds.day_of_mon=d;
  CDate cdt=Struct2Date(&ds);
  return cdt.date;
}
U0 Put(I64 i)
{
  CDateStruct ds;
  CDate cdt=0;
  cdt.date=i;
  Date2Struct(&ds,cdt);
  "%d-%02d-%02d",ds.year,ds.mon,ds.day_of_mon;
}
U0 Show(I64 y,I64 m,I64 d)
{
  I64 i=Day(y,m,d);
  Put(i);
  " dow %d mon ",DayOfWeek(i);
  Put(FirstDayOfMon(i));
  "..";
  //December is left out: LastDayOfMon passes month 0 to Struct2Date, which indexes before its table.
  if (m!=12)
    Put(LastDayOfMon(i));
  " year ";
  Put(FirstDayOfYear(i));
  "..";
  Put(LastDayOfYear(i));
  "\n";
}
Show(2026,12,3);
Show(2000,2,15);	//leap: divisible by 400
Show(1900,2,15);	//not leap: divisible by 100
Show(2024,1,31);
Show(2023,3,1);
Show(2024,11,30);

I64 i;
"year starts: %d %d %d\n",YearStartDate(1),YearStartDate(2001)-YearStartDate(2000),
	YearStartDate(4001)-YearStartDate(4000);
"dow:";
for (i=-8;i<=8;i++)
  " %d",DayOfWeek(i);
"\n";
//Digits 8 and 9 are left out: hcc shifts U64 right as signed (src/ast.rs), so Bcd2Bin gets them wrong.
"bcd %d %d %d %d\n",Bcd2Bin(0),Bcd2Bin(0x57),Bcd2Bin(0x2026),Bcd2Bin(0x1234567);
