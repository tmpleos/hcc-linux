/* A raw newline inside a string literal is part of the string (CtrlsSlider.HC) */
U8 *s="ab
cd";
"%s|\n",s;
"%d\n",StrLen(s);
"x=%d
y=%d\n",1,2;
