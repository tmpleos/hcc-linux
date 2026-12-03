/* sizeof of a class variable (local or global) is the packed class size (GodSong.HC sizeof(mss)) */
class CM
{
  I64 complexity;
  Bool rests;
  I64 octave;
};
CM g;
U0 F()
{
  CM mss;
  MemSet(&mss,0xFF,sizeof(mss));
  MemSet(&mss,0,sizeof(mss));
  "%d %d %d\n",sizeof(mss),sizeof(g),mss.octave;
}
F;
