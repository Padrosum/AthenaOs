// Seken çizgi. Bir tuşa basınca biter.
U0 Cizgi()
{
  I64 x1 = 40, y1 = 60, x2 = 300, y2 = 200;
  I64 a1 = 5, b1 = 3, a2 = -4, b2 = 6;
  I64 c = 0, i = 0;

  WinArea(640, 480);
  GrRect(0, 16, 640, 464, 0);
  while (!KeyScan) {
    x1 += a1; y1 += b1; x2 += a2; y2 += b2;
    if (x1 < 0 || x1 > 639) a1 = -a1;
    if (x2 < 0 || x2 > 639) a2 = -a2;
    if (y1 < 16 || y1 > 479) b1 = -b1;
    if (y2 < 16 || y2 > 479) b2 = -b2;
    if (++i % 24 == 0) c++;
    GrLine(x1, y1, x2, y2, 9 + c % 7);
    if (i % 600 == 0) GrRect(0, 16, 640, 464, 0);
    GrCircle(320, 248, 60, 15);
    GrPrint(276, 244, "KatharsisOS", 14);
    GrFlip;
    Sleep(16);
  }
  GrCls;
}

Cizgi;
