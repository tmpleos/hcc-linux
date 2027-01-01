// What the optimizer rewrites has to keep its meaning: division by constants, float
// comparisons with NaN, shared registers, addressing modes and loops outside functions.
I64 bad=0;
U0 Same(U8 *what,I64 a,I64 b) { if (a!=b) { bad++; "%s: %d, not %d\n",what,a,b; } }

I64 vals[16]={0,1,-1,2,-2,6,-7,99,-100,1000003,-1000003,0x7FFFFFFFFFFFFFFF,-0x7FFFFFFFFFFFFFFF,
  -0x7FFFFFFFFFFFFFFF-1,0x123456789ABCDEF,-0x123456789ABCDEF};
U0 Div(I64 v,I64 z)
{
  U64 u=v;
#exe {
  I64 ns[26]={1,2,3,5,6,7,8,9,10,11,12,25,64,100,125,625,641,1000,1024,3600,86400,1000000,1000003,0x40000000,0x7FFFFFFE,0x7FFFFFFF},k,n;
  for (k=0;k<26;k++) {
    n=ns[k];
    StreamPrint("Same(\"/\",v/%d,v/(z+%d)); Same(\"%%\",v%%%d,v%%(z+%d));",n,n,n,n);
    StreamPrint("Same(\"U/\",u/%d,u/(z+%d)); Same(\"U%%\",u%%%d,u%%(z+%d));\n",n,n,n,n);
  }
}
  Same("/-7",v/-7,v/(z-7)); Same("%-7",v%-7,v%(z-7));
  Same("/-2",v/-2,v/(z-2)); Same("%-2",v%-2,v%(z-2));
  Same("/-min32",v/-2147483648,v/(z-2147483648)); Same("%-min32",v%-2147483648,v%(z-2147483648));
}
I64 i;
for (i=0;i<16;i++) Div(vals[i],0);
"division: %d wrong\n",bad;

// Each comparison as a branch, a negated branch and a value.
U0 Cmp(F64 a,F64 b)
{
  I64 r=0;
  if (a<b) r|=1; if (a<=b) r|=2; if (a>b) r|=4; if (a>=b) r|=8; if (a==b) r|=16; if (a!=b) r|=32;
  if (!(a<b)) r|=64; if (!(a==b)) r|=128; if (!(a!=b)) r|=256;
  r|=(a<b)<<9|(a==b)<<10|(a!=b)<<11;
  while (a==b && !(r&4096)) r|=4096;
  "%d ",r;
}
F64 zero=0,nan=zero/zero;
Cmp(1.5,2.5); Cmp(2.5,1.5); Cmp(2.5,2.5); Cmp(nan,1.0); Cmp(1.0,nan); Cmp(nan,nan); Cmp(0.0,-0.0); "\n";

// More floats at once than there are registers, kept across a call and printed in the loop.
F64 Half(F64 x) { return x/2; }
F64 Many(I64 n)
{
  F64 a=1,b=2,c=3,d=4,e=5,f=6,g=7,h=8,k=9,l=10,m=11,o=12,p=13,q=14,r=15,s=16,t=0;
  I64 j;
  for (j=0;j<n;j++) {
    a+=b*c-d; b=c-a*0.5; c=d+e/f; d=e-f; e=-f+g; f=g*h/k; g=h-k; h=k+l; k=l-m; l=m*0.25+o; m=o-p;
    o=p+q; p=q-r; q=r*0.125; r=s-t; s=t+a; t=a-b;
    if (j==2) "%.3f %.3f\n",t,a+b;
    if (j&1) a=Half(a);
  }
  return a+b+c+d+e+f+g+h+k+l+m+o+p+q+r+s+t;
}
"%.6f\n",Many(5);

// The operand order matters when the result takes an operand's register.
I64 Sub(I64 a,I64 b) { b=a-b; a=b-a; return a*10-b; }
F64 FSub(F64 a,F64 b) { b=a-b; a=b/a; return a-b*3; }
"%d %.4f\n",Sub(17,5),FSub(8,3);

class CNode { I32 n; U8 tag[3]; CNode *next; F64 w; };
CNode nodes[10];
I16 shorts[20];
I64 Walk(I64 k)
{
  CNode *p;
  I64 j,sum=0;
  F64 w=0;
  for (j=0;j<10;j++) {
    nodes[j].n=j*k-20; nodes[j].tag[j%3]=200+j; nodes[j].w=j/4.0;
    nodes[j].next=&nodes[(j+3)%10];
    shorts[2*j+1]=-j*k; shorts[19-j]-=j;
  }
  p=nodes+k;
  for (j=0;j<25;j++) { sum+=p->n*p->tag[j%3]; w+=p->w; p->n--; p=p->next; }
  for (j=0;j<20;j++) sum=sum*3+shorts[j];
  "%d %.2f\n",sum,w;
  return sum;
}
Walk(3); Walk(7);

// Outside functions: loops, a jump out of one, and a target that is evaluated once.
I64 Next() { static I64 n=0; return n++; }
I64 cnt[8],x,y;
F64 sum=0;
for (x=0;x<8;x++) cnt[Next()]+=x*x;
cnt[Next()-8]-=5; cnt[Next()-8]++;
for (x=0;x<8;x++) { "%d ",cnt[x]; if (cnt[x]>30) break; sum+=cnt[x]*0.1; }
"%.1f\n",sum;
x=0;
while (TRUE) { for (y=0;y<5;y++) if (x*y==12) goto found; x++; }
found:
"%d %d\n",x,y;

// Loops with nothing in them.
I64 Skip(U8 *s) { U8 *p=s; while (*p++); return p-s; }
I64 Count(I64 n) { I64 k=0,j; while (k++<n); for (j=0;j<n;j++); do; while (--k>5); return k*100+j; }
"%d %d\n",Skip("nothing"),Count(20);
x=9; while (x-->3); "%d\n",x;
