// A postfix cast on a memory operand sets the width of the load or store.
class CT { I64 pad; U8 b[16]; };
CT g;
U8 a[16];
I64 i;
g.b[2](I64)=0x0908070605040302;
g.b[10](U32)=0x0D0C0B0A;
a[1](U16)=0x0201;
for (i=0;i<16;i++) "%d ",g.b[i];
"\n";
"%d %d %d\n",a[0],a[1],a[2];
"%X %X %X\n",g.b[2](I64),g.b[10](U32),a[1](U16);
U0 F()
{
  CT *p=&g;
  p->b[2](U16)=0x1112;
  p->b[4](U16)+=0x100;
  "%d %d %d %d\n",p->b[2],p->b[3],p->b[4],p->b[5];
}
F;
