// Kernel/Job.HC, SerialDev/Message.HC, MultiProc.HC, KTask.HC: messages between tasks, jobs
// queued to CPU 0's Seth task (Adam), and waiting for a task's birth and death.

//PostMsg() queues a message; GetMsg() waits for one whose code is in the mask and throws away
//the others. A negative code posts a down and an up.
U0 Receiver(U8 *)
{
  I64 code,a1,a2;
  do {
    code=GetMsg(&a1,&a2,1<<MSG_CMD|1<<MSG_KEY_DOWN|1<<MSG_KEY_UP);
    "%s got %d (%d,%d)\n",Fs->task_name,code,a1,a2;
  } while (code!=MSG_CMD);
}
CTask *rcv=Spawn(&Receiver,NULL,"Receiver");
PostMsg(rcv,MSG_KEY_DOWN,'a',1);
PostMsg(rcv,MSG_MS_MOVE,10,20); //not in the mask
PostMsg(rcv,MSG_KEY_DOWN_UP,'b',2);
PostMsgWait(rcv,MSG_KEY_UP,'a',3);
"Receiver idle: %d\n",Bt(&rcv->task_flags,TASKf_IDLE);
PostMsg(rcv,MSG_CMD,0,0);
DeathWait(&rcv);
"Receiver gone: %d\n",!TaskValidate(rcv);

//Msg() posts to the current task; ScanMsg() does not wait.
I64 a1,a2;
"ScanMsg on empty: %d\n",ScanMsg(&a1,&a2);
Msg(MSG_MS_L_DOWN,5,6);
Msg(MSG_MS_L_UP,7,8);
"ScanMsg: %d (%d,%d)\n",ScanMsg(&a1,&a2),a1,a2;
Msg(MSG_KEY_DOWN,'x',0);
"FlushMsgs: %d\n",FlushMsgs;

//BirthWait() waits until a task pointer becomes valid.
CTask *child=NULL;
U0 Child(U8 *)
{
  "child running\n";
}
U0 Parent(U8 *)
{
  Sleep(10);
  child=Spawn(&Child,NULL,"Child");
}
Spawn(&Parent);
BirthWait(&child);
"born: %s\n",child->task_name;
DeathWait(&child);
"child gone: %d\n",!TaskValidate(child);

//JobQue() queues a call to a CPU's Seth task; on CPU 0 that is Adam, which runs its jobs in
//JobsHndlr() as SrvTaskCont() does. JobResGet() waits for the result.
I64 Square(U8 *data)
{
  "Square(%d) in %s\n",data,Fs->task_name;
  return data(I64)*data(I64);
}
U0 SpawnedByAdam(U8 *data)
{
  "%s, parent %s, data %d\n",Fs->task_name,Fs->parent_task->task_name,data;
}
U0 UserTask(U8 *)
{
  CJob *j1=JobQue(&Square,7,0,0),*j2=JobQue(&Square,9,0,0);
  CTask *t;
  JobQue(&Square,3,0); //freed on completion, no result
  "results: %d %d\n",JobResGet(j2),JobResGet(j1);
  t=SpawnQue(&SpawnedByAdam,42,"Queued Task",0,Fs);
  DeathWait(&t);
  try
    JobQue(&Square,1,1);
  catch {
    "JobQue on CPU 1 throws: only %d core\n",mp_cnt;
    Fs->catch_except=TRUE;
  }
}
CTask *user=Spawn(&UserTask,NULL,"User");
while (TaskValidate(user)) {
  JobsHndlr(GetRFlags);
  Yield;
}

//Kill() ends another task; Adam, CPU 0's Seth task, cannot be killed.
U0 Spinner(U8 *)
{
  while (TRUE)
    Yield;
}
CTask *spin=Spawn(&Spinner,NULL,"Spinner");
Yield;
"Kill Spinner: %d, gone: %d\n",Kill(spin),!TaskValidate(spin);
"Kill Adam: %d\n",Kill(adam_task);
Suspend(spin=Spawn(&Spinner,NULL,"Spinner"));
"suspended: %d\n",IsSuspended(spin);
Kill(spin);
