// Kernel/FunSeg.HC: from a code address back to the function holding it, as %P prints it.
U0 Alpha() { "alpha\n"; }
I64 off=0;
U8 *p=&Alpha;
CHash *h=FunSegFind(p+3,&off);
if (h) "%s %d\n",h->str,off;
else "not found\n";
"[%P]\n[%P]\n",p,p+3;
"[%,P]\n",p;
"[%P]\n",0x10;
"%d %d\n",SrcLineNum(p),SrcFileName(p)==NULL;
