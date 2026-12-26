// Ayarlar penceresi.   Ayarlar;   ya da üst çubuktaki düğme
// Sol/Sağ: sekme   Yukarı/Aşağı: satır   Enter: seç   Esc: kapat   Fare de olur
// Seçimler hemen uygulanır ve /Home/Ayarlar.txt dosyasında saklanır.

// Tema renkleri: 16 yazı, 17 zemin, 18 başlık, 19 vurgu, 21 çubuk yazısı, 22 çubuk
I64 AY_YAZI = 16, AY_ZEMIN = 17, AY_BASLIK = 18, AY_VURGU = 19, AY_CUBUK_YAZI = 21, AY_CUBUK = 22;
I64 AY_SEKME = 5, AY_SATIR_Y = 56, AY_SATIR_BOY = 20;

I64 AY_EKRAN = 1, AY_SES = 3;   // özel davranan sekmeler

U8 *ay_sekme_ad[5];
ay_sekme_ad[0] = "Görünüm"; ay_sekme_ad[1] = "Ekran"; ay_sekme_ad[2] = "Klavye";
ay_sekme_ad[3] = "Ses";     ay_sekme_ad[4] = "Sistem";
I64 ay_sekme_harf[5];
ay_sekme_harf[0] = 7; ay_sekme_harf[1] = 5; ay_sekme_harf[2] = 6;
ay_sekme_harf[3] = 3; ay_sekme_harf[4] = 6;

// Her sekmenin ayarı ve seçenekleri; Sistem sekmesinde ayar yok.
U8 *ay_ad[5];
ay_ad[0] = "tema"; ay_ad[1] = "cozunurluk"; ay_ad[2] = "klavye"; ay_ad[3] = "ses"; ay_ad[4] = NULL;
U8 *ay_baslik[5];
ay_baslik[0] = "Renk teması"; ay_baslik[1] = "Çözünürlük"; ay_baslik[2] = "Klavye düzeni";
ay_baslik[3] = "Sistem sesi"; ay_baslik[4] = "Bu bilgisayar";
I64 ay_sayi[5];
ay_sayi[0] = 3; ay_sayi[1] = 0; ay_sayi[2] = 2; ay_sayi[3] = 2; ay_sayi[4] = 0;
while (ScrOptVal(ay_sayi[1]) >= 0) ay_sayi[1]++;   // seçenekler bağlı ekrana göre değişir
U8 *ay_secenek[16];         // sekme * 4 + satır; Ekran'ınkiler sistemden gelir
ay_secenek[0] = "Bordo";     ay_secenek[1] = "Gece bordosu"; ay_secenek[2] = "TempleOS mavisi";
ay_secenek[8] = "Türkçe Q";  ay_secenek[9] = "ABD (US)";
ay_secenek[12] = "Kapalı";   ay_secenek[13] = "Açık";

I64 ay_sekme, ay_satir;
Bool ay_bitti;

I64 AySekmeX(I64 no)
{
  I64 i, x = 8;
  for (i = 0; i < no; i++) x += ay_sekme_harf[i] * 8 + 16;
  return x;
}

// Satırın ayar dosyasındaki değeri.
I64 AyDeger(I64 satir)
{
  if (ay_sekme == AY_EKRAN) return ScrOptVal(satir);
  return satir;
}

U0 AySekmeSec(I64 no)
{
  I64 i;
  ay_sekme = (no + AY_SEKME) % AY_SEKME;
  ay_satir = 0;
  for (i = 0; i < ay_sayi[ay_sekme]; i++)
    if (AyDeger(i) == CfgGet(ay_ad[ay_sekme])) ay_satir = i;
}

U0 AyUygula()
{
  if (!ay_ad[ay_sekme]) return;
  CfgSet(ay_ad[ay_sekme], AyDeger(ay_satir));
  if (ay_sekme == AY_SES && ay_satir) Coin;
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
  U8 *ad;
  for (i = 0; i < ay_sayi[ay_sekme]; i++) {
    y = AY_SATIR_Y + i * AY_SATIR_BOY;
    renk = AY_YAZI;
    if (i == ay_satir) {
      GrRect(8, y - 6, WinW - 16, AY_SATIR_BOY, AY_CUBUK);
      renk = AY_CUBUK_YAZI;
    }
    if (AyDeger(i) == secili)
      GrPrint(16, y, "(■)", renk);
    else
      GrPrint(16, y, "( )", renk);
    if (ay_sekme == AY_EKRAN)
      ad = ScrOptName(i);
    else
      ad = ay_secenek[ay_sekme * 4 + i];
    GrPrint(48, y, ad, renk);
  }
  y = AY_SATIR_Y + ay_sayi[ay_sekme] * AY_SATIR_BOY + 8;
  if (!HomeDsk) GrPrint(16, y, "Kalıcı disk yok: kapanınca unutulur", AY_VURGU);
}

U0 AyCiz()
{
  I64 i, x, en;
  GrRect(0, 0, WinW, WinH, AY_ZEMIN);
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
