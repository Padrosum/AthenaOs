// Ders 8: klavye ve hareket. Oklarla yürü, Esc ile çık.
I64 x = 150, y = 190;

U0 Gez()
{
  while (KeyScan) {}
  while (KeyScan != 27) {             // 27: Esc
    if (KeyDown(203)) x -= 3;         // sol ok
    if (KeyDown(205)) x += 3;         // sağ ok
    if (KeyDown(200)) y -= 3;         // yukarı ok
    if (KeyDown(208)) y += 3;         // aşağı ok
    if (x < 0) x = 0;
    if (x > 288) x = 288;
    if (y < 16) y = 16;
    if (y > 384) y = 384;
    GrRect(0, 16, 304, 384, 0);
    GrRect(x, y, 16, 16, 14);
    GrFlip;
    Sleep(16);
  }
  while (KeyScan) {}
  GrCls;
}

Gez;
