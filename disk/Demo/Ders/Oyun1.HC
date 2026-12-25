// Yıldız Sepeti, 1. adım: sepeti oynat.  Oklar: yürü   Esc: çık
I64 sepet = 136;                      // sepetin sol kenarı

U0 Ciz()
{
  GrRect(0, 16, 320, 384, 0);         // oyun alanı
  GrRect(sepet, 376, 48, 10, 6);      // sepet
  GrFlip;
}

U0 Oyna()
{
  while (KeyScan) {}
  while (KeyScan != 27) {
    if (KeyDown(203) && sepet > 0) sepet -= 5;
    if (KeyDown(205) && sepet < 272) sepet += 5;
    Ciz;
    Sleep(16);
  }
  while (KeyScan) {}
  GrCls;
}

Oyna;
