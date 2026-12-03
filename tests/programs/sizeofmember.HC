class CIn { I64 a; U8 name[12]; };
class COut { I32 x; U8 text[40]; CIn in; F64 f; };
U8 buf[sizeof(COut.text)];
"%d %d %d %d\n",sizeof(COut.x),sizeof(COut.text),sizeof(COut.in),sizeof(COut.in.name);
"%d %d\n",sizeof(buf),sizeof(COut.f);
COut co;
"%d %d %d\n",sizeof(co.text),sizeof(co.in.name),sizeof(co.f);
