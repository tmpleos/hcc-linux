/* nested start:/end: regions (patterns from Compiler/PrsExp.HC and PrsStmt.HC): every enclosing
   region's start code runs, outermost first; break leaves only the innermost region */
U0 Op(I64 c)
{
  "%c:", c;
  switch (c) {
    start:
      "[unary] ";
      start:
        case '~': "com ";   break;
        case '!': "not ";   break;
      end:
        "lex ";
        break;
      case '&':
        "addr ";
        break;
    end:
      "[done] ";
      break;
    case 'x':
      "ident ";
    default:
      "other ";
  }
  "\n";
}
Op('~'); Op('!'); Op('&'); Op('x'); Op('?');

U0 Kw(I64 k)
{
  "%d:", k;
  switch (k) {
    case 0: "zero "; break;
    start:
      case 1: "asm "; break;
      start:
        "[lex] ";
        case 2: "lock "; break;
        case 3: "try ";  break;
      end:
    end:
      "[comma] ";
      break;
    start:
      "[extern-pre] ";
      case 4: "extern ";
        break;
      default: "dft ";
    end:
      "[post4] ";
  }
  "\n";
}
I64 i;
for (i = 0; i < 6; i++) Kw(i);

/* falling into nested regions from above runs each start code once */
switch (1) {
  case 1: "a ";
  start:
    "[s1] ";
    start:
      "[s2] ";
      case 2: "b ";
    end:
    "c ";
  end:
  "d\n";
}
