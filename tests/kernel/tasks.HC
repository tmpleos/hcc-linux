// Kernel/Sched.HC, KTask.HC: Spawn() starts tasks, Yield() switches round-robin between them and
// Adam, a task that returns ends through Exit(). TempleOS's own scheduler, its HLT, IRETQ and
// WRMSR emulated by LinuxBoot.HC.
U0 Worker(U8 *data)
{
  I64 i;
  for (i=0;i<3;i++) {
    "%s %d (task %s)\n",data,i,Fs->task_name;
    Yield;
  }
}
Spawn(&Worker,"a","Task A");
Spawn(&Worker,"b","Task B");
I64 i;
for (i=0;i<5;i++) {
  "adam %d\n",i;
  Yield;
}
"back in %s, Gs->num %d\n",Fs->task_name,Gs->num;

I64 TasksBesidesAdam()
{
  CTask *t=adam_task->next_task;
  I64 n=0;
  while (t!=adam_task) {
    n++;
    t=t->next_task;
  }
  return n;
}
"tasks besides Adam: %d\n",TasksBesidesAdam;

//Sleep() sets the wake jiffy; with every task asleep the scheduler idles (HLT) until it is due.
U0 Sleeper(U8 *data)
{
  Sleep(data(I64));
  "woke after %d ms\n",data;
}
I64 j0=cnts.jiffies;
Spawn(&Sleeper,40(U8 *));
Spawn(&Sleeper,10(U8 *));
Spawn(&Sleeper,25(U8 *));
"sleepers: %d\n",TasksBesidesAdam;
Sleep(80);
"Adam slept 80 ms: %d, tasks besides Adam: %d\n",cnts.jiffies-j0>=80,TasksBesidesAdam;
