// Yıldız Sepeti: yıldızları sepetle yakala.  Oklar: yürü   Esc: çık
I64 sepet, puan, can;
I64 yx[3], yy[3];                     // üç yıldız

U0 YeniYildiz(I64 i, I64 y)
{
  yx[i] = Rand % 296;
  yy[i] = y;
}

U0 Basla()
{
  I64 i;
  sepet = 136;
  puan = 0;
  can = 3;
  for (i = 0; i < 3; i++)
    YeniYildiz(i, 32 - i * 120);      // arka arkaya gelsinler
}

U0 Ciz()
{
  I64 i;
  GrRect(0, 16, 304, 384, 0);
  GrRect(sepet, 376, 48, 10, 6);
  for (i = 0; i < 3; i++)
    if (yy[i] >= 32)
      GrPrint(yx[i], yy[i], "*", 14);
  U8 *s = StrPrint("Puan %d   Can %d", puan, can);
  GrPrint(8, 20, s, 15);
  Free(s);                            // StrPrint'in ayırdığı yeri geri ver
  GrFlip;
}

U0 Ilerle()
{
  I64 i;
  for (i = 0; i < 3; i++) {
    yy[i] += 2 + puan / 5;            // puan arttıkça hızlanır
    if (yy[i] >= 368 && yy[i] <= 384 && yx[i] + 8 > sepet && yx[i] < sepet + 48) {
      puan++;                         // yakaladın
      Coin;
      YeniYildiz(i, 32);
    } else if (yy[i] > 390) {
      can--;                          // kaçırdın
      Error;
      YeniYildiz(i, 32);
    }
  }
}

U0 Oyna()
{
  I64 k = 0;
  Seed(Ticks);
  Basla;
  while (KeyScan) {}
  while (k != 27 && can > 0) {
    if (KeyDown(203) && sepet > 0) sepet -= 5;
    if (KeyDown(205) && sepet < 256) sepet += 5;
    Ilerle;
    Ciz;
    Sleep(16);
    k = KeyScan;
  }
  if (k != 27) {
    Boom;
    GrPrint(120, 190, "OYUN BİTTİ", 12);
    GrPrint(96, 210, "Çıkmak için Esc", 7);
    GrFlip;
    while (KeyGet != 27) {}
  }
  GrCls;
  "Puanın: %d\n", puan;
}

Oyna;
