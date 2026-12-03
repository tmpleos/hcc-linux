// Run by scripts/imagerun.sh --test after the image's start-up: the RAM drive and God's word list.
CDirEntry de;
I64 size;
U8 *st;
"words=%d first=%s\n",god.num_words,god.words[0];
"OpCodes=%d Vocab=%d\n",FileFind("B:/OpCodes.DD"),FileFind("B:/Adam/God/Vocab.DD");
DirMk("B:/Test");
"dir=%d\n",FileFind("B:/Test",&de,FUF_JUST_DIRS);
FileWrite("B:/Test/A.TXT","hello",6);
st=FileRead("B:/Test/A.TXT",&size);
"read=%s size=%d\n",st,size;
