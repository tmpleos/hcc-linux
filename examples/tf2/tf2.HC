// Loaded into TF2 with gdb (see load.sh): creates an engine interface and prints to the console.

// Call a C (System V) function with up to three arguments.
I64 CCall(I64 fn, I64 a=0, I64 b=0, I64 c=0)
{
  I64 res = 0;
  asm {
    PUSH RBX
    PUSH RSI
    PUSH RDI
    PUSH R10
    MOV RBX,RSP
    AND RSP,-16
    MOV RDI,&a[RBP]
    MOV RSI,&b[RBP]
    MOV RDX,&c[RBP]
    MOV R11,&fn[RBP]
    XOR RAX,RAX
    CALL R11
    MOV &res[RBP],RAX
    MOV RSP,RBX
    POP R10
    POP RDI
    POP RSI
    POP RBX
  }
  return res;
}

// create_interface: CreateInterface of a game library.  msg: tier0's printf-style Msg.
I64 TF2Init(I64 create_interface, I64 msg)
{
  I64 cvar = CCall(create_interface, "VEngineCvar004", 0);
  CCall(msg, "Hello from HolyC!\n");
  CCall(msg, "VEngineCvar004 at %p\n", cvar);
  return cvar != 0;
}
