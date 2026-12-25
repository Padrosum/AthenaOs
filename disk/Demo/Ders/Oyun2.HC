// Yıldız Sepeti, 2. adım: bir yıldız düşsün.  Oklar: yürü   Esc: çık
I64 sepet = 136;
I64 yx = 100, yy = 32;                // yıldızın yeri

U0 Ciz()
{
  GrRect(0, 16, 304, 384, 0);
  GrRect(sepet, 376, 48, 10, 6);
  GrPrint(yx, yy, "*", 14);
  GrFlip;
}

U0 Oyna()
{
  while (KeyScan) {}
  while (KeyScan != 27) {
    if (KeyDown(203) && sepet > 0) sepet -= 5;
    if (KeyDown(205) && sepet < 256) sepet += 5;
    yy += 3;                          // yıldız aşağı iner
    if (yy > 390) {                   // dibe vardı: yukarıdan yeniden
      yy = 32;
      yx = Rand % 296;
    }
    Ciz;
    Sleep(16);
  }
  while (KeyScan) {}
  GrCls;
}

Oyna;
