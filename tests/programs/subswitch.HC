/* start: / end: sub-switch: the code after start: runs before the matching inner case,
   the code after end: runs after it; break leaves only the sub-switch */
U0 Try1(I64 n)
{
  "n=%d:", n;
  switch (n) {
    case 0:
      "zero ";
      break;
    start:
      "[pre] ";
      case 1:
        "one ";
        break;
      case 2...3:
        "two-three ";
      case 4:
        "four ";
        break;
    end:
      "[post] ";
      break;
    default:
      "other ";
  }
  "\n";
}

U0 Main()
{
  I64 i;
  for (i = 0; i < 7; i++)
    Try1(i);
}
Main();

/* falling into the region from an earlier case runs the start: code and enters its first case */
U0 Fall()
{
  switch (0) {
    case 0:
      "a ";
    start:
      "[pre] ";
      case 7:
        "seven ";
    end:
      "[post]\n";
  }
}
Fall();
