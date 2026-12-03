// Kernel/KDate.HC: calendar arithmetic and %D/%T formats.
CDateStruct ds;
MemSet(&ds, 0, sizeof(CDateStruct));
ds.year = 2005; ds.mon = 8; ds.day_of_mon = 31;
ds.hour = 13; ds.min = 4; ds.sec = 5;
CDate d = Struct2Date(&ds);
"%D %T\n", d, d;
CDateStruct back;
Date2Struct(&back, d);
"%d-%d-%d %d:%d:%d dow=%d\n", back.year, back.mon, back.day_of_mon, back.hour, back.min, back.sec, back.day_of_week;
d += 1 << 32;
Date2Struct(&back, d);
"next day: %d-%d-%d dow=%d\n", back.year, back.mon, back.day_of_mon, back.day_of_week;
ds.year = 2000; ds.mon = 2; ds.day_of_mon = 29;
Date2Struct(&back, Struct2Date(&ds) + 1 << 32);
"after 2000-02-29: %d-%d\n", back.mon, back.day_of_mon;
