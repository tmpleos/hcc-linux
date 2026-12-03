// Kernel/KLoad.HC: the loader's two passes over a hand-built patch table
// (no .BIN file: Load() needs a file system).
U8 *Rec(U8 *p,I64 type,I64 i,U8 *name="")
{//One patch table entry: type, U32 value, name
  *p++=type;
  *p(U32 *)++=i;
  StrCpy(p,name);
  return p+StrLen(name)+1;
}

I64 ran=0;
U0 ModMain() {ran++;}

U8 *mod=CAlloc(256),*tab=CAlloc(256),*p=tab;
CHashExport *ex;

//An import seen before its export waits in the hash table.
p=Rec(p,IET_IMM_I64,0,"LdSym");
p=Rec(p,IET_REL_I32,8); //Same symbol: no name
p=Rec(p,IET_REL64_EXPORT,64,"LdSym");
//An import of a known symbol is patched at once.
p=Rec(p,IET_IMM_U32,16,"LdVal");
p=Rec(p,IET_IMM32_EXPORT,1234,"LdLate");
p=Rec(p,IET_IMM_U16,24,"LdLate");
//Absolute address: add module_base. The name ends the run of imports,
//which otherwise takes in every unnamed entry that follows.
*(mod+32)(U32 *)=5;
p=Rec(p,IET_ABS_ADDR,1,"abs");
*p(U32 *)++=32;
//Zeroed data heap block, its address added at offset 40.
p=Rec(p,IET_ZEROED_DATA_HEAP,1,"LdData");
*p(I64 *)++=100;
*p(U32 *)++=40;
*p=0;

ex=CAlloc(sizeof(CHashExport));
ex->str=StrNew("LdVal");
ex->type=HTT_EXPORT_SYS_SYM|HTF_IMM;
ex->val=0x12345678;
HashAdd(ex,Fs->hash_table);

LoadPass1(tab,mod,0);

"import: %d %d\n",*mod(I64 *)==mod+64,
      *(mod+8)(I32 *)==64-8-4;
"imm: %X %d\n",*(mod+16)(U32 *),*(mod+24)(U16 *);
"abs: %d\n",*(mod+32)(U32 *)==(mod(I64)+5)&0xFFFFFFFF;
ex=HashFind("LdData",Fs->hash_table,HTT_EXPORT_SYS_SYM);
"heap: %d %d %d\n",MSize(ex->val)>=100,*ex->val(I64 *),
      *(mod+40)(I64 *)==ex->val;

p=Rec(tab,IET_IMM_U8,48,"LdMissing");
*p=0;
LoadPass1(tab,mod,0);

//Pass 2 skips the other entries and runs main.
p=Rec(tab,IET_ABS_ADDR,1);
*p(U32 *)++=32;
p=Rec(p,IET_MAIN,&ModMain);
*p=0;
LoadPass2(tab,0,0);
"main: %d\n",ran;
