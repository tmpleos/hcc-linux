//@CDate
I64 class CDate { U32 time; I32 date; };
//@CDateStruct
class CDateStruct { U8 sec10000, sec100, sec, min, hour, day_of_week, day_of_mon, mon; I32 year; };
//@local_time_offset
// What %D and %T add to a date, in units of 1/CDATE_FREQ s.
I64 local_time_offset;
//@YearStartDate
I64 YearStartDate(I64 year)
{// Days since the start of the year 0.
  I64 y = year - 1;
  return year * 365 + y / 4 - y / 100 + y / 400 - y / 4000;
}
//@mon_start_days1
U16 mon_start_days1[12] = {0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334};
//@mon_start_days2
U16 mon_start_days2[12] = {0, 31, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335};
//@Date2Struct
U0 Date2Struct(CDateStruct *ds, CDate cdt)
{
  I64 v = cdt, date = v >> 32, i, k = 11;
  U16 *mon = mon_start_days1;
  ds->day_of_week = date % 7;
  if (date < 0) ds->day_of_week = 6 - (6 - date) % 7;
  ds->year = (date + 1) * 100000 / 36524225;
  i = YearStartDate(ds->year);
  while (i > date) { ds->year--; i = YearStartDate(ds->year); }
  date -= i;
  if (YearStartDate(ds->year + 1) - i != 365) mon = mon_start_days2;
  while (k && date < mon[k]) k--;
  ds->mon = k + 1;
  ds->day_of_mon = date - mon[k] + 1;
  k = (((v & 0xFFFFFFFF) * 421875) >> 21) + 1;
  ds->sec10000 = k % 100; k /= 100;
  ds->sec100 = k % 100; k /= 100;
  ds->sec = k % 60; k /= 60;
  ds->min = k % 60;
  ds->hour = k / 60;
}
//@Struct2Date
CDate Struct2Date(CDateStruct *ds)
{
  CDate cdt;
  I64 i = YearStartDate(ds->year);
  if (YearStartDate(ds->year + 1) - i == 365) i += mon_start_days1[ds->mon - 1];
  else i += mon_start_days2[ds->mon - 1];
  cdt.date = i + ds->day_of_mon - 1;
  cdt.time = ((ds->sec10000 + 100 * (ds->sec100 + 100 * (ds->sec + 60 * (ds->min + 60 * ds->hour)))) << 21) / 421875;
  return cdt;
}
//@LstSub
U8 *LstSub(I64 sub, U8 *lst)
{// An entry that starts with '@' is another name of the one before it, and has no number.
  if (!lst) return NULL;
  while (*lst && sub > 0) {
    while (*lst) lst++;
    lst++;
    if (*lst == '@') lst++; else sub--;
  }
  if (sub || !*lst) return NULL;
  return lst;
}
//@_defines
// Named strings and lists, for Define(), DefineSub(), %S and %Z. A list ends in an empty string.
class _CDefine { _CDefine *next; U8 *name, *val; I64 cnt; };
_CDefine *_defines;
//@DefineLstLoad
U0 DefineLstLoad(U8 *name, U8 *lst)
{// The newest definition of a name counts.
  I64 n = 0, cnt = 0;
  _CDefine *d = MAlloc(sizeof(_CDefine));
  while (lst[n]) { if (lst[n] != '@') cnt++; while (lst[n]) n++; n++; }
  d->name = MAlloc(StrLen(name) + 1); StrCpy(d->name, name);
  d->val = MAlloc(n + 1); MemCpy(d->val, lst, n + 1);
  d->cnt = cnt;
  d->next = _defines; _defines = d;
}
//@DefineLoad
U0 DefineLoad(U8 *name, U8 *st)
{
  _CDefine *d = MAlloc(sizeof(_CDefine));
  d->name = MAlloc(StrLen(name) + 1); StrCpy(d->name, name);
  d->val = MAlloc(StrLen(st) + 1); StrCpy(d->val, st);
  d->cnt = -1;
  d->next = _defines; _defines = d;
}
//@_Define
_CDefine *_Define(U8 *name)
{
  _CDefine *d;
  I64 i;
  if (!name) return NULL;
  for (i = 0; i < 2; i++) {
    for (d = _defines; d; d = d->next) if (!StrCmp(d->name, name)) return d;
    // The lists that TempleOS has from the start.
    if (!StrCmp(name, "ST_OFF_ON")) DefineLstLoad(name, "Off\0On\0");
    else if (!StrCmp(name, "ST_DAYS_OF_WEEK"))
      DefineLstLoad(name, "Sunday\0Monday\0Tuesday\0Wednesday\0Thursday\0Friday\0Saturday\0");
    else if (!StrCmp(name, "ST_MONTHS"))
      DefineLstLoad(name, "January\0February\0March\0April\0May\0June\0July\0August\0September\0October\0November\0December\0");
    else break;
  }
  "Undefined Define: '%s'.\n", name;
  throw('UndefDef');
  return NULL;
}
//@Define
U8 *Define(U8 *name) { _CDefine *d = _Define(name); if (d) return d->val; return NULL; }
//@DefineSub
U8 *DefineSub(I64 sub, U8 *name) { _CDefine *d = _Define(name); if (d && sub < d->cnt) return LstSub(sub, d->val); return NULL; }
//@DefineCnt
I64 DefineCnt(U8 *name) { _CDefine *d = _Define(name); if (d) return d->cnt; return -1; }
