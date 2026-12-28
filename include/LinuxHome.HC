// For tests/live/window.HC. Not TempleOS source: keep B:/Home, which is on the RAM drive, in a
// Linux folder. tools/hccwin.c opens that folder as fd 6; without it nothing is kept.
// The folder holds plain files (a .Z file uncompressed, under its .Z name) and only those that
// differ from the ones start-up makes, so that TempleOS's own files stay up to date.
#define LINUX_HOME_FD	6
#define LINUX_O_WRONLY_CREAT_TRUNC	0x241
#define LINUX_O_NONBLOCK	0x800
#define LINUX_O_DIR	0x10000
#define LINUX_SYS_OPENAT	257
#define LINUX_SYS_MKDIRAT	258
#define LINUX_SYS_UNLINKAT	263
#define LINUX_SYS_RENAMEAT	264
#define LINUX_SYS_GETDENTS64	217
#define LINUX_HOME_MAX_FILE	0x1000000

CDirEntry *linux_home_files=NULL; //As of the last save.
Bool linux_home_on=FALSE,linux_home_busy=FALSE;

U8 *LinuxReadFd(I64 fd,I64 *_size)
{//The whole regular file, or NULL. Closes fd.
  I64 size=LinuxSyscall(8,fd,0,2),i,n=0;
  U8 *buf=NULL;
  if (0<=size<=LINUX_HOME_MAX_FILE && !LinuxSyscall(8,fd,0,0)) {
    buf=MAlloc(size+1);
    while (n<size && (i=LinuxSyscall(0,fd,buf+n,size-n))>0)
      n+=i;
    buf[n]=0;
    if (n!=size) {
      Free(buf);
      buf=NULL;
    }
  }
  LinuxSyscall(3,fd);
  *_size=n;
  return buf;
}

U0 LinuxHomeLoadDir(I64 dir_fd,U8 *drv_dir)
{//Copy a Linux folder over drv_dir. Closes dir_fd.
  U8 *buf=MAlloc(0x8000),*d,*name,*dst,*data;
  I64 n,size,fd;
  while ((n=LinuxSyscall(LINUX_SYS_GETDENTS64,dir_fd,buf,0x8000))>0)
    for (d=buf;d<buf+n;d+=(d+16)(U16 *)[0]) {//struct linux_dirent64
      name=d+19;
      if (*name=='.' || StrLen(name)>=CDIR_FILENAME_LEN || !FileNameChk(name))
	goto lh_next;
      dst=MStrPrint("%s/%s",drv_dir,name);
      //Opening as a folder fails for a file. O_NONBLOCK: never wait for a FIFO.
      if ((fd=LinuxSyscall(LINUX_SYS_OPENAT,dir_fd,name,LINUX_O_DIR,0))>=0) {
	DirMk(dst);
	LinuxHomeLoadDir(fd,dst);
      } else if ((fd=LinuxSyscall(LINUX_SYS_OPENAT,dir_fd,name,LINUX_O_NONBLOCK,0))>=0 &&
	    (data=LinuxReadFd(fd,&size))) {
	FileWrite(dst,data,size);
	Free(data);
      }
      Free(dst);
lh_next:
    }
  LinuxSyscall(3,dir_fd);
  Free(buf);
}

CDirEntry *LinuxHomeList()
{
  return FilesFind("B:/Home/*",FUF_RECURSE|FUF_JUST_FILES|FUF_FLATTEN_TREE);
}

U0 LinuxHomeLoad()
{
  I64 fd=LinuxSyscall(LINUX_SYS_OPENAT,LINUX_HOME_FD,".",LINUX_O_DIR,0);
  if (fd>=0) {
    linux_home_on=TRUE;
    LinuxHomeLoadDir(fd,"B:/Home");
  }
}

CDirEntry *LinuxHomeFind(CDirEntry *list,U8 *full_name)
{
  for (;list;list=list->next)
    if (!StrCmp(list->full_name,full_name))
      return list;
  return NULL;
}

Bool LinuxHomeWrite(U8 *full_name)
{//Write a new file and rename it, so that the old one is never half overwritten.
  U8 *rel=full_name+StrLen("B:/Home/"),*data,*p,*tmp;
  I64 size,fd,i,n=0;
  Bool res=FALSE;
  if (!(data=FileRead(full_name,&size)))
    return FALSE;
  for (p=rel;*p;p++)
    if (*p=='/') {
      *p=0;
      LinuxSyscall(LINUX_SYS_MKDIRAT,LINUX_HOME_FD,rel,0x1ED); //0755
      *p='/';
    }
  tmp=".hcc-save";
  if ((fd=LinuxSyscall(LINUX_SYS_OPENAT,LINUX_HOME_FD,tmp,LINUX_O_WRONLY_CREAT_TRUNC,0x1A4))>=0) {//0644
    while (n<size && (i=LinuxSyscall(1,fd,data+n,size-n))>0)
      n+=i;
    LinuxSyscall(3,fd);
    if (n==size)
      res=!LinuxSyscall(LINUX_SYS_RENAMEAT,LINUX_HOME_FD,tmp,LINUX_HOME_FD,rel);
  }
  Free(data);
  return res;
}

U0 LinuxHomeSave()
{//Bring the Linux folder up to date with what changed in B:/Home since the last call.
  CDirEntry *now,*d,*old;
  if (!linux_home_on) return;
  while (LBts(&linux_home_busy,0))
    Yield;
  try {
    //An empty list is a drive that cannot be read, or was formatted: delete nothing.
    if (now=LinuxHomeList) {
      for (d=now;d;d=d->next) {
	old=LinuxHomeFind(linux_home_files,d->full_name);
	if ((!old || old->clus!=d->clus || old->size!=d->size || old->datetime!=d->datetime) &&
	      !LinuxHomeWrite(d->full_name))
	  d->datetime=0; //Try again next time.
      }
      for (old=linux_home_files;old;old=old->next)
	if (!LinuxHomeFind(now,old->full_name))
	  LinuxSyscall(LINUX_SYS_UNLINKAT,LINUX_HOME_FD,old->full_name+StrLen("B:/Home/"),0);
      DirTreeDel(linux_home_files);
      linux_home_files=now;
    }
  } catch
    Fs->catch_except=TRUE;
  LBtr(&linux_home_busy,0);
}

U0 LinuxHomeTask(I64)
{
  while (TRUE) {
    Sleep(2000);
    LinuxHomeSave;
  }
}

U0 LinuxHomeStart()
{//What is on the drive now needs no saving.
  if (linux_home_on) {
    linux_home_files=LinuxHomeList;
    Spawn(&LinuxHomeTask,NULL,"Linux Home",,adam_task);
  }
}
