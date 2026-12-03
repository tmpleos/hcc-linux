// hcc and TempleOS share a calling convention: TempleOS assembly calls HolyC functions through
// pointers with their arguments on the stack (Kernel/KUtils.HC: _CALL_IND, _CALLEXTNUM).
I64 Add3(I64 a,I64 b,I64 c) { return a*100+b*10+c; }
I64 Sum(I64 first,...)
{
  I64 i,s=first;
  for (i=0;i<argc;i++) s+=argv[i];
  return s;
}
"CallInd 3 args: %d\n",CallInd(&Add3,1,2,3);
I64 (*fp)(I64 a,I64 b,I64 c)=&Add3;
"pointer call: %d\n",(*fp)(4,5,6);
I64 (*vp)(I64 first,...)=&Sum;
"variadic pointer call: %d\n",(*vp)(10,20,30);
"direct variadic: %d\n",Sum(1,1,1,1,1,1,1,1);
ext[EXT_EXTS_NUM-1]=&Add3;
"CallExtNum: %d\n",CallExtNum(EXT_EXTS_NUM-1,7,8,9);
