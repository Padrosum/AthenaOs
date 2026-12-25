// Ayarlar penceresi.   Ayarlar;   ya da üst çubuktaki düğme
// Sol/Sağ: sekme   Yukarı/Aşağı: satır   Enter: seç   Esc: kapat   Fare de olur
// Seçimler hemen uygulanır ve /Home/Ayarlar.txt dosyasında saklanır.

// Tema renkleri: 16 yazı, 17 zemin, 18 başlık, 19 vurgu, 21 çubuk yazısı, 22 çubuk
I64 AY_YAZI = 16, AY_ZEMIN = 17, AY_BASLIK = 18, AY_VURGU = 19, AY_CUBUK_YAZI = 21, AY_CUBUK = 22;
I64 AY_SEKME = 4, AY_SATIR_Y = 56, AY_SATIR_BOY = 20;

U8 *ay_sekme_ad[4];
ay_sekme_ad[0] = "Görünüm"; ay_sekme_ad[1] = "Klavye";
ay_sekme_ad[2] = "Ses";     ay_sekme_ad[3] = "Sistem";
I64 ay_sekme_harf[4];
ay_sekme_harf[0] = 7; ay_sekme_harf[1] = 6; ay_sekme_harf[2] = 3; ay_sekme_harf[3] = 6;

// Her sekmenin ayarı ve seçenekleri; Sistem sekmesinde ayar yok.
U8 *ay_ad[4];
ay_ad[0] = "tema"; ay_ad[1] = "klavye"; ay_ad[2] = "ses"; ay_ad[3] = NULL;
U8 *ay_baslik[4];
ay_baslik[0] = "Renk teması"; ay_baslik[1] = "Klavye düzeni";
ay_baslik[2] = "Sistem sesi"; ay_baslik[3] = "Bu bilgisayar";
I64 ay_sayi[4];
ay_sayi[0] = 3; ay_sayi[1] = 2; ay_sayi[2] = 2; ay_sayi[3] = 0;
U8 *ay_secenek[12];         // sekme * 4 + satır
ay_secenek[0] = "Bordo";     ay_secenek[1] = "Gece bordosu"; ay_secenek[2] = "TempleOS mavisi";
ay_secenek[4] = "Türkçe Q";  ay_secenek[5] = "ABD (US)";
ay_secenek[8] = "Kapalı";    ay_secenek[9] = "Açık";

I64 ay_sekme, ay_satir;
Bool ay_bitti;

I64 AySekmeX(I64 no)
{
  I64 i, x = 8;
  for (i = 0; i < no; i++) x += ay_sekme_harf[i] * 8 + 16;
  return x;
}

U0 AySekmeSec(I64 no)
{
  ay_sekme = (no + AY_SEKME) % AY_SEKME;
  ay_satir = 0;
  if (ay_ad[ay_sekme]) ay_satir = CfgGet(ay_ad[ay_sekme]);
}

U0 AyUygula()
{
  if (!ay_ad[ay_sekme]) return;
  CfgSet(ay_ad[ay_sekme], ay_satir);
  if (ay_sekme == 2 && ay_satir) Coin;
}

U0 AySistemCiz()
{
  U8 *s = StrPrint("Bellek    %d / %d MB", MemUsed >> 20, MemTotal >> 20);
  GrPrint(16, AY_SATIR_Y, s, AY_YAZI);
  Free(s);
  s = StrPrint("Açık süre %d dk", Ticks / 60000);
  GrPrint(16, AY_SATIR_Y + 16, s, AY_YAZI);
  Free(s);
  if (HomeDsk)
    GrPrint(16, AY_SATIR_Y + 32, "Tüm değişiklikler diskte kalır", AY_YAZI);
  else
    GrPrint(16, AY_SATIR_Y + 32, "Disk yok: değişiklikler geçici", AY_VURGU);
  s = StrPrint("Değişen sistem dosyası: %d", SysDiff);
  GrPrint(16, AY_SATIR_Y + 48, s, AY_YAZI);
  Free(s);
  GrPrint(16, AY_SATIR_Y + 72, "AthenaOs - Alihan (Padros)", AY_BASLIK);
}

U0 AySecenekCiz()
{
  I64 i, y, renk, secili = CfgGet(ay_ad[ay_sekme]);
  for (i = 0; i < ay_sayi[ay_sekme]; i++) {
    y = AY_SATIR_Y + i * AY_SATIR_BOY;
    renk = AY_YAZI;
    if (i == ay_satir) {
      GrRect(8, y - 6, WinW - 16, AY_SATIR_BOY, AY_CUBUK);
      renk = AY_CUBUK_YAZI;
    }
    if (i == secili)
      GrPrint(16, y, "(■)", renk);
    else
      GrPrint(16, y, "( )", renk);
    GrPrint(48, y, ay_secenek[ay_sekme * 4 + i], renk);
  }
  y = AY_SATIR_Y + ay_sayi[ay_sekme] * AY_SATIR_BOY + 8;
  if (!HomeDsk) GrPrint(16, y, "Kalıcı disk yok: kapanınca unutulur", AY_VURGU);
}

U0 AyCiz()
{
  I64 i, x, en;
  GrRect(0, 0, 640, 480, AY_ZEMIN);
  for (i = 0; i < AY_SEKME; i++) {
    x = AySekmeX(i);
    en = ay_sekme_harf[i] * 8 + 12;
    if (i == ay_sekme) {
      GrRect(x, 6, en, 18, AY_CUBUK);
      GrPrint(x + 6, 11, ay_sekme_ad[i], AY_CUBUK_YAZI);
    } else
      GrPrint(x + 6, 11, ay_sekme_ad[i], AY_YAZI);
  }
  GrRect(0, 24, WinW, 2, AY_CUBUK);
  GrPrint(16, 36, ay_baslik[ay_sekme], AY_BASLIK);
  if (ay_ad[ay_sekme])
    AySecenekCiz;
  else
    AySistemCiz;
  GrPrint(8, WinH - 24, "Oklar gezinir, Enter seçer,", AY_YAZI);
  GrPrint(8, WinH - 12, "Esc kapatır", AY_YAZI);
  GrFlip;
}

U0 AyTus(I64 tus)
{
  I64 kod = tus & 0x1FFFFF, n = ay_sayi[ay_sekme];
  switch (kod) {
    case 27:       ay_bitti = TRUE; break;
    case 9:
    case 0x1F004D: AySekmeSec(ay_sekme + 1); break;
    case 0x1F004B: AySekmeSec(ay_sekme - 1); break;
    case 0x1F0048: if (n) ay_satir = (ay_satir + n - 1) % n; break;
    case 0x1F0050: if (n) ay_satir = (ay_satir + 1) % n; break;
    case 10:
    case 32:       AyUygula; break;
  }
}

U0 AyTikla(I64 x, I64 y)
{
  I64 i;
  if (y < 26) {
    for (i = 0; i < AY_SEKME; i++)
      if (x >= AySekmeX(i) && x < AySekmeX(i + 1)) AySekmeSec(i);
    return;
  }
  i = (y - AY_SATIR_Y + 6) / AY_SATIR_BOY;
  if (y >= AY_SATIR_Y - 6 && i < ay_sayi[ay_sekme]) {
    ay_satir = i;
    AyUygula;
  }
}

U0 AyCalis()
{
  I64 tus, basili = MsBtn, onceki;
  AySekmeSec(0);
  while (!ay_bitti) {
    while (tus = KeyScan) AyTus(tus);
    onceki = basili;
    basili = MsBtn;
    if (basili & 1 && !(onceki & 1)) AyTikla(MsX, MsY);
    AyCiz;
    Sleep(30);
  }
}

AyCalis;
