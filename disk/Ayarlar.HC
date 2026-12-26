// Ayarlar penceresi.   Ayarlar;   ya da üst çubuktaki düğme
// Sol/Sağ: sekme   Yukarı/Aşağı: satır   Enter: seç   Esc: kapat   Fare de olur
// Seçimler hemen uygulanır ve /Home/Ayarlar.txt dosyasında saklanır.

// Tema renkleri: 16 yazı, 17 zemin, 18 başlık, 19 vurgu, 21 çubuk yazısı, 22 çubuk
I64 AY_YAZI = 16, AY_ZEMIN = 17, AY_BASLIK = 18, AY_VURGU = 19, AY_CUBUK_YAZI = 21, AY_CUBUK = 22;
I64 AY_SEKME = 6, AY_SATIR_Y = 56, AY_SATIR_BOY = 20;

I64 AY_EKRAN = 1, AY_SES = 3, AY_WIFI = 4;   // özel davranan sekmeler

U8 *ay_sekme_ad[6];
ay_sekme_ad[0] = "Tema";    ay_sekme_ad[1] = "Ekran"; ay_sekme_ad[2] = "Klavye";
ay_sekme_ad[3] = "Ses";     ay_sekme_ad[4] = "Wi-Fi"; ay_sekme_ad[5] = "Sistem";
I64 ay_sekme_harf[6];
ay_sekme_harf[0] = 4; ay_sekme_harf[1] = 5; ay_sekme_harf[2] = 6;
ay_sekme_harf[3] = 3; ay_sekme_harf[4] = 5; ay_sekme_harf[5] = 6;

// Her sekmenin ayarı ve seçenekleri; Wi-Fi ve Sistem sekmelerinde ayar yok.
U8 *ay_ad[6];
ay_ad[0] = "tema"; ay_ad[1] = "cozunurluk"; ay_ad[2] = "klavye"; ay_ad[3] = "ses"; ay_ad[4] = NULL;
ay_ad[5] = NULL;
U8 *ay_baslik[6];
ay_baslik[0] = "Renk teması"; ay_baslik[1] = "Çözünürlük"; ay_baslik[2] = "Klavye düzeni";
ay_baslik[3] = "Sistem sesi"; ay_baslik[4] = "Kablosuz ağ"; ay_baslik[5] = "Bu bilgisayar";
I64 ay_sayi[6];
ay_sayi[0] = 3; ay_sayi[1] = 0; ay_sayi[2] = 2; ay_sayi[3] = 2; ay_sayi[4] = 0; ay_sayi[5] = 0;
while (ScrOptVal(ay_sayi[1]) >= 0) ay_sayi[1]++;   // seçenekler bağlı ekrana göre değişir
U8 *ay_secenek[16];         // sekme * 4 + satır; Ekran'ınkiler sistemden gelir
ay_secenek[0] = "Bordo";     ay_secenek[1] = "Gece bordosu"; ay_secenek[2] = "TempleOS mavisi";
ay_secenek[8] = "Türkçe Q";  ay_secenek[9] = "ABD (US)";
ay_secenek[12] = "Kapalı";   ay_secenek[13] = "Açık";

I64 ay_sekme, ay_satir;
Bool ay_bitti;

// Wi-Fi: ilk satır aç/kapa düğmesi, altındakiler ağlar.
I64 ay_wf_ilk;              // kaydırılmış listenin ilk ağı
Bool ay_wf_yaz, ay_wf_goster;
U8 ay_wf_ad[128];           // parolası yazılan ağ
U8 ay_wf_parola[132];
U8 *ay_wf_hata = "";

I64 AySekmeX(I64 no)
{
  I64 i, x = 8;
  for (i = 0; i < no; i++) x += ay_sekme_harf[i] * 8 + 10;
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
  ay_wf_yaz = FALSE;
  ay_wf_hata = "";
  if (ay_sekme == AY_WIFI && WifiState == 2 && !WifiCnt) WifiScan;
  if (!ay_ad[ay_sekme]) return;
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

// ---- Wi-Fi sekmesi

I64 AyWfSigan() { return (WinH - AY_SATIR_Y - 76) / AY_SATIR_BOY; }

// Dizginin UTF-8 karakter sayısı.
I64 AyHarf(U8 *s)
{
  I64 i, n = 0;
  for (i = 0; s[i]; i++)
    if ((s[i] & 0xC0) != 0x80) n++;
  return n;
}

U0 AyWfBaglan(U8 *ad, U8 *parola)
{
  ay_wf_hata = "";
  ay_wf_yaz = FALSE;
  WifiConn(ad, parola);
}

// Seçili satır: aç/kapa, bağlan ya da parola sor.
U0 AyWfSec()
{
  I64 no = ay_satir - 1, tur;
  U8 *ad;
  ay_wf_hata = "";
  if (no < 0) {
    if (WifiState)
      WifiOff;
    else
      WifiScan;
    return;
  }
  ad = WifiName(no);
  tur = WifiSec(no);
  if (!*ad) return;
  if (WifiState == 5 && !StrCmp(ad, WifiName(-1))) {
    WifiLeave;
    return;
  }
  if (tur == 3) {
    ay_wf_hata = "Bu ağın güvenlik türü desteklenmiyor";
    return;
  }
  if (!tur || WifiKnown(ad)) {
    AyWfBaglan(ad, "");
    return;
  }
  StrCpy(ay_wf_ad, ad);
  ay_wf_parola[0] = 0;
  ay_wf_goster = TRUE;
  ay_wf_yaz = TRUE;
}

// Parola yazılırken gelen tuş.
U0 AyWfYaz(I64 kod)
{
  I64 n = StrLen(ay_wf_parola);
  if (kod == 27)
    ay_wf_yaz = FALSE;
  else if (kod == 9)
    ay_wf_goster = !ay_wf_goster;
  else if (kod == 10) {
    if (n) AyWfBaglan(ay_wf_ad, ay_wf_parola);
  } else if (kod == 8) {
    while (n && (ay_wf_parola[n - 1] & 0xC0) == 0x80) n--;
    if (n) n--;
    ay_wf_parola[n] = 0;
  } else if (kod >= 32 && kod < 0x800 && n < 126) {
    if (kod < 0x80)
      ay_wf_parola[n++] = kod;
    else {
      ay_wf_parola[n++] = 0xC0 | kod >> 6;
      ay_wf_parola[n++] = 0x80 | kod & 0x3F;
    }
    ay_wf_parola[n] = 0;
  }
}

U0 AyWfParolaCiz()
{
  I64 i, n = AyHarf(ay_wf_parola), sig = (WinW - 40) / 8, bas = 0, atla;
  U8 *s;
  GrPrint(16, AY_SATIR_Y, ay_wf_ad, AY_YAZI);
  GrPrint(16, AY_SATIR_Y + 20, "Parola:", AY_YAZI);
  GrRect(12, AY_SATIR_Y + 34, WinW - 24, 18, AY_CUBUK);
  atla = n - sig + 1;
  if (ay_wf_goster) {
    // Uzun parolanın sonu görünür.
    for (i = 0; i < atla; i++) {
      bas++;
      while ((ay_wf_parola[bas] & 0xC0) == 0x80) bas++;
    }
    s = StrPrint("%s_", &ay_wf_parola[bas]);
  } else {
    if (atla > 0) n -= atla;
    s = MAlloc(n + 2);
    for (i = 0; i < n; i++) s[i] = '*';
    s[n] = '_';
    s[n + 1] = 0;
  }
  GrPrint(16, AY_SATIR_Y + 39, s, AY_CUBUK_YAZI);
  Free(s);
  GrPrint(16, AY_SATIR_Y + 64, "Enter bağlanır, Esc vazgeçer,", AY_YAZI);
  if (ay_wf_goster)
    GrPrint(16, AY_SATIR_Y + 78, "Tab parolayı gizler", AY_YAZI);
  else
    GrPrint(16, AY_SATIR_Y + 78, "Tab parolayı gösterir", AY_YAZI);
  GrPrint(16, AY_SATIR_Y + 98, "Bağlanınca parola /Home'da", AY_YAZI);
  GrPrint(16, AY_SATIR_Y + 112, "WifiAglar.txt'ye yazılır.", AY_YAZI);
}

U0 AyWifiCiz()
{
  I64 i, y, no, renk, durum = WifiState, sig = AyWfSigan, harf = (WinW - 24) / 8;
  U8 *s, *ad;
  ay_sayi[AY_WIFI] = WifiCnt + 1;
  if (ay_satir >= ay_sayi[AY_WIFI]) ay_satir = ay_sayi[AY_WIFI] - 1;
  if (ay_wf_yaz) {
    AyWfParolaCiz;
    return;
  }
  no = ay_satir - 1;
  if (no < ay_wf_ilk) ay_wf_ilk = no;
  if (no >= ay_wf_ilk + sig - 1) ay_wf_ilk = no - sig + 2;
  if (ay_wf_ilk < 0) ay_wf_ilk = 0;
  for (i = 0; i < sig; i++) {
    no = -1;
    if (i) no = ay_wf_ilk + i - 1;
    if (no >= WifiCnt) break;
    y = AY_SATIR_Y + i * AY_SATIR_BOY;
    renk = AY_YAZI;
    if (no == ay_satir - 1) {
      GrRect(8, y - 6, WinW - 16, AY_SATIR_BOY, AY_CUBUK);
      renk = AY_CUBUK_YAZI;
    }
    if (no < 0) {
      if (durum)
        GrPrint(16, y, "(■) Açık", renk);
      else
        GrPrint(16, y, "( ) Kapalı", renk);
    } else {
      ad = WifiName(no);
      GrPrint(16, y, " ", renk);
      if (durum == 5 && !StrCmp(ad, WifiName(-1))) GrPrint(16, y, "■", renk);
      GrPrint(32, y, ad, renk);
      s = StrPrint("%d", WifiSig(no));
      GrPrint(WinW - 48, y, s, renk);
      Free(s);
      if (!WifiSec(no)) GrPrint(WinW - 88, y, "açık", renk);
    }
  }
  y = WinH - 52;
  if (*ay_wf_hata)
    GrPrint(12, y, ay_wf_hata, AY_VURGU);
  else
    GrPrint(12, y, WifiMsg, AY_VURGU);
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
  if (ay_sekme == AY_WIFI)
    AyWifiCiz;
  else if (ay_ad[ay_sekme])
    AySecenekCiz;
  else
    AySistemCiz;
  GrPrint(8, WinH - 24, "Oklar gezinir, Enter seçer,", AY_YAZI);
  if (ay_sekme == AY_WIFI)
    GrPrint(8, WinH - 12, "T arar, U ağı unutur, Esc", AY_YAZI);
  else
    GrPrint(8, WinH - 12, "Esc kapatır", AY_YAZI);
  GrFlip;
}

U0 AyTus(I64 tus)
{
  I64 kod = tus & 0x1FFFFF, n = ay_sayi[ay_sekme];
  if (ay_wf_yaz) {
    AyWfYaz(kod);
    return;
  }
  switch (kod) {
    case 27:       ay_bitti = TRUE; break;
    case 9:
    case 0x1F004D: AySekmeSec(ay_sekme + 1); break;
    case 0x1F004B: AySekmeSec(ay_sekme - 1); break;
    case 0x1F0048: if (n) ay_satir = (ay_satir + n - 1) % n; break;
    case 0x1F0050: if (n) ay_satir = (ay_satir + 1) % n; break;
    case 10:
    case 32:
      if (ay_sekme == AY_WIFI)
        AyWfSec;
      else
        AyUygula;
      break;
    case 117:  // u
      if (ay_sekme == AY_WIFI && ay_satir) WifiForget(WifiName(ay_satir - 1));
      break;
    case 116:  // t
      if (ay_sekme == AY_WIFI && WifiState == 2) WifiScan;
      break;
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
  if (ay_wf_yaz) return;
  i = (y - AY_SATIR_Y + 6) / AY_SATIR_BOY;
  if (ay_sekme == AY_WIFI) {
    if (y < AY_SATIR_Y - 6 || i >= AyWfSigan) return;
    if (i) i += ay_wf_ilk;
    if (i >= ay_sayi[AY_WIFI]) return;
    ay_satir = i;
    AyWfSec;
    return;
  }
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
