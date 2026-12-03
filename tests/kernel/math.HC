// KMathA: TempleOS's x87 asm for D3 vectors, Pow/Exp/Ln/Log, rounding, Sign, Arg and the FPU
// control word.
CD3 a,b,c;
a.x=1.0;a.y=2.0;a.z=2.0;
b.x=4.0;b.y=6.0;b.z=2.0;
"norm=%.6f normsqr=%.6f\n",D3Norm(&a),D3NormSqr(&a);
"dist=%.6f distsqr=%.6f dot=%.6f\n",D3Dist(&a,&b),D3DistSqr(&a,&b),D3Dot(&a,&b);
D3Cross(&c,&a,&b); "cross=%.3f %.3f %.3f\n",c.x,c.y,c.z;
D3Add(&c,&a,&b); "add=%.3f %.3f %.3f\n",c.x,c.y,c.z;
D3Sub(&c,&a,&b); "sub=%.3f %.3f %.3f\n",c.x,c.y,c.z;
D3Mul(&c,2.5,&a); "mul=%.3f %.3f %.3f\n",c.x,c.y,c.z;
D3Div(&c,&b,4.0); "div=%.3f %.3f %.3f\n",c.x,c.y,c.z;
D3Copy(&c,&b); D3AddEqu(&c,&a); D3MulEqu(&c,0.5); "equ=%.3f %.3f %.3f\n",c.x,c.y,c.z;
D3Equ(&c,7.0,-1.5); "equset=%.3f %.3f %.3f same=%d\n",c.x,c.y,c.z,D3Equ(&c,1.0)==&c;
D3Unit(&a); "unit=%.6f %.6f %.6f\n",a.x,a.y,a.z;
D3Zero(&c); "zero=%.1f %.1f %.1f unit0=%.1f\n",c.x,c.y,c.z,D3Unit(&c)->x;
"pow=%.10f %.10f %.6f\n",Pow(2.0,0.5),Pow(-2.0,3.0),Pow(10.0,-2.0);
"backtick=%.1f\n",2`10;
"exp=%.10f %.10f\n",Exp(1.0),Exp(-2.0);
"ln=%.10f log2=%.10f log10=%.10f\n",Ln(10.0),Log2(10.0),Log10(2.0);
"pow10=%.6f\n",Pow10(3.5);
"floor=%.1f %.1f ceil=%.1f %.1f trunc=%.1f %.1f\n",Floor(-2.5),Floor(2.5),Ceil(-2.5),Ceil(2.5),Trunc(-2.7),Trunc(2.7);
"round=%.1f %.1f %.1f %.1f\n",Round(2.5),Round(3.5),Round(-2.5),Round(2.6);
"sign=%.1f %.1f %.1f\n",Sign(-3.0),Sign(0.0),Sign(5.0);
"arg=%.10f %.10f %.10f\n",Arg(-1.0,0.0),Arg(0.0,1.0),Arg(-1.0,-1.0);
"fstcw=%X\n",Fstcw;
