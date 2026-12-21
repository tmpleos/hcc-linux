// A run-time compiler error must return through SysTry with its caller's registers intact.
LBts(&sys_run_level,RLf_ADAM_SERVER);
"[before error]\n";
ExePrint("2+;");
"[after error] %d\n",ExePrint("40+2;");
