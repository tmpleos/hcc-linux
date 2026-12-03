#define LONG_SUM (1 + \
  2 + \
  3)
#define FLAG 1
#ifdef FLAG
Print("flag on\n");
#else
Print("flag off\n");
#endif
#ifndef FLAG
Print("bad\n");
#else
Print("ndef else\n");
#endif
#if 0
this is skipped garbage ((
#else
Print("sum %d\n", LONG_SUM);
#endif
#ifdef NOPE
#ifdef FLAG
Print("nested bad\n");
#endif
#endif
Print("done\n");
