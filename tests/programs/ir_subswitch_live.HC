I64 SubLive(I64 n)
{
  I64 x = 100, i, acc = 0;
  for (i = 0; i < 3; i++) {
    switch (n) {
      case 0:
        acc += 1;
        break;
      start:
        acc += x;
        case 1:
          acc += 10;
          break;
        case 2:
          acc += 20;
          break;
      end:
        acc += i * 7 + 3;
        break;
      default:
        acc += 1000;
    }
  }
  return acc;
}
"%d %d %d %d\n", SubLive(0), SubLive(1), SubLive(2), SubLive(9);
