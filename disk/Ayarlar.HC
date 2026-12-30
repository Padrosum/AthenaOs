// Sistem Ayarları.   Ayarlar;   ya da üst çubuktaki düğme
// Ana sayfada bölümler ve o anki değerleri durur.
// Yukarı/Aşağı: satır   Enter: aç, seç   Sol/Sağ: komşu bölüm   Esc: geri, ana sayfada kapat   Fare de olur
// Seçimler hemen uygulanır ve /Home/Ayarlar.txt dosyasında saklanır.

// Tema renkleri: 16 yazı, 17 zemin, 18 başlık, 19 vurgu, 21 çubuk yazısı, 22 çubuk
I64 AY_YAZI = 16, AY_ZEMIN = 17, AY_BASLIK = 18, AY_VURGU = 19, AY_CUBUK_YAZI = 21, AY_CUBUK = 22;
I64 AY_SEKME = 9, AY_SATIR_Y = 56, AY_SATIR_BOY = 20;

// Bölümler; 0 ana sayfadır.
I64 AY_ANA = 0, AY_KUL = 1, AY_TEMA = 2, AY_EKRAN = 3, AY_TUS = 4, AY_SES = 5, AY_WIFI = 6, AY_SAAT = 7, AY_SISTEM = 8;

U8 *ay_bolum[9];
ay_bolum[1] = "Kullanıcı"; ay_bolum[2] = "Tema";  ay_bolum[3] = "Ekran"; ay_bolum[4] = "Klavye";
ay_bolum[5] = "Ses";       ay_bolum[6] = "Wi-Fi"; ay_bolum[7] = "Saat";  ay_bolum[8] = "Sistem";

// Bölümün ayarı ve seçenekleri; NULL olanları kendi işlevleri çizer.
U8 *ay_ad[9];
ay_ad[0] = NULL;   ay_ad[1] = NULL;  ay_ad[2] = "tema"; ay_ad[3] = "cozunurluk"; ay_ad[4] = "klavye";
ay_ad[5] = "ses";  ay_ad[6] = NULL;  ay_ad[7] = NULL;   ay_ad[8] = NULL;
U8 *ay_baslik[9];
ay_baslik[1] = "Adın ve resmin"; ay_baslik[2] = "Renk teması"; ay_baslik[3] = "Çözünürlük";
ay_baslik[4] = "Klavye düzeni";  ay_baslik[5] = "Sistem sesi"; ay_baslik[6] = "Kablosuz ağ";
ay_baslik[7] = "Tarih ve saat";  ay_baslik[8] = "Bu bilgisayar";
I64 ay_sayi[9];
ay_sayi[0] = 8; ay_sayi[1] = 3; ay_sayi[2] = 3; ay_sayi[3] = 0; ay_sayi[4] = 2; ay_sayi[5] = 4; ay_sayi[6] = 0;
ay_sayi[7] = 6; ay_sayi[8] = 0;
while (ScrOptVal(ay_sayi[AY_EKRAN]) >= 0) ay_sayi[AY_EKRAN]++;   // seçenekler bağlı ekrana göre değişir
U8 *ay_secenek[24];         // bölüm * 4 + satır; Ekran'ınkiler sistemden gelir
ay_secenek[8] = "Bordo";     ay_secenek[9] = "Gece bordosu"; ay_secenek[10] = "TempleOS mavisi";
ay_secenek[16] = "Türkçe Q"; ay_secenek[17] = "ABD (US)";
ay_secenek[20] = "Kapalı";   ay_secenek[21] = "Açık";      ay_secenek[23] = "Açılış ezgisi";

I64 ay_sekme, ay_satir;
Bool ay_bitti;

// Wi-Fi: ilk satır aç/kapa düğmesi, altındakiler ağlar.
I64 ay_wf_ilk;              // kaydırılmış listenin ilk ağı
Bool ay_wf_yaz, ay_wf_goster;
U8 ay_wf_ad[128];           // parolası yazılan ağ
U8 ay_wf_parola[132];
U8 *ay_wf_hata = "";

// Kullanıcı: ad yazılırken `ay_kul_yaz` açıktır.
Bool ay_kul_yaz;
U8 ay_kul_ad[132];
U8 *ay_kul_hata = "";
U8 ay_resim[4096], ay_buyuk[16384];   // profil resmi 64x64 ve iki katı
Bool ay_resim_var;
I64 ay_resim_an = -5000;              // son okunduğu an

// İlk satırın yeri; ana sayfada ve Kullanıcı'da üstte resim durur.
I64 AyBas()
{
  if (ay_sekme == AY_ANA) return 116;
  if (ay_sekme == AY_KUL) return 212;
  return AY_SATIR_Y;
}

// Ressam ayrı pencerede çalışır; kaydedilen resim en geç bir saniyede görünür.
U0 AyResimOku()
{
  I64 x, y, dx, dy;
  if (Ticks - ay_resim_an < 1000) return;
  ay_resim_an = Ticks;
  U8 *p = KulResim;
  ay_resim_var = p != NULL;
  if (p) {
    MemCpy(ay_resim, p, 4096);
    Free(p);
  } else
    // Resim yokken baş ve omuzdan bir gölge.
    for (y = 0; y < 64; y++)
      for (x = 0; x < 64; x++) {
        dx = x - 32;
        dy = y - 23;
        ay_resim[y * 64 + x] = 7;
        if (dx * dx + dy * dy < 170) ay_resim[y * 64 + x] = 8;
        dy = y - 66;
        if (dx * dx + dy * dy < 580) ay_resim[y * 64 + x] = 8;
      }
  for (y = 0; y < 128; y++)
    for (x = 0; x < 128; x++) ay_buyuk[y * 128 + x] = ay_resim[(y >> 1) * 64 + (x >> 1)];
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
  ay_kul_yaz = FALSE;
  ay_kul_hata = "";
  if (ay_sekme == AY_WIFI && WifiState == 2 && !WifiCnt) WifiScan;
  if (!ay_ad[ay_sekme]) return;
  for (i = 0; i < ay_sayi[ay_sekme]; i++)
    if (AyDeger(i) == CfgGet(ay_ad[ay_sekme])) ay_satir = i;
}

// Ses düzeyi onar onar değişir; duyulsun diye kısa bir ses çalar.
U0 AyDuzey(I64 yon)
{
  I64 d = (CfgGet("duzey") + 5) / 10 * 10 + yon * 10;
  if (d < 0) d = 0;
  if (d > 100) d = 100;
  CfgSet("duzey", d);
  if (CfgGet("ses")) Coin;
}

U0 AyUygula()
{
  if (!ay_ad[ay_sekme]) return;
  if (ay_sekme == AY_SES && ay_satir == 2) {
    AyDuzey(1);
    return;
  }
  if (ay_sekme == AY_SES && ay_satir == 3) {
    CfgSet("acilis", !CfgGet("acilis"));
    return;
  }
  CfgSet(ay_ad[ay_sekme], AyDeger(ay_satir));
  if (ay_sekme == AY_SES && ay_satir) Coin;
}

// Pilin satırları: durum, kalan süre, kapasite, sağlık. Pilsiz bilgisayarda bir satır.
U0 AyPilCiz(I64 y)
{
  U8 *s, *m = PilMsg;
  I64 dk = PilGet(2);
  if (!*m) m = "yok";
  s = StrPrint("Pil       %s", m);
  GrPrint(16, y, s, AY_YAZI);
  Free(s);
  if (PilGet(0) < 0) return;
  GrRect(96, y + 14, 162, 12, AY_YAZI);
  GrRect(97, y + 15, 160, 10, AY_ZEMIN);
  I64 renk = AY_BASLIK;
  if (PilGet(0) <= 10) renk = 4;
  GrRect(97, y + 15, PilGet(0) * 160 / 100, 10, renk);
  if (dk >= 0) {
    if (PilGet(1) == 2)
      s = StrPrint("Dolmasına %d sa %d dk", dk / 60, dk % 60);
    else
      s = StrPrint("Yaklaşık %d sa %d dk yeter", dk / 60, dk % 60);
    GrPrint(96, y + 32, s, AY_YAZI);
    Free(s);
  }
  if (PilGet(5) > 0 && PilGet(4) > 0) {
    s = StrPrint("Sağlık    %%%d (%d / %d Wh)", PilGet(4) * 100 / PilGet(5), PilGet(4) / 1000, PilGet(5) / 1000);
    GrPrint(16, y + 48, s, AY_YAZI);
    Free(s);
  }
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
  s = StrPrint("Sürüm     KatharsisOS %s", SysInfo(9));
  GrPrint(16, AY_SATIR_Y + 64, s, AY_YAZI);
  Free(s);
  GrPrint(16, AY_SATIR_Y + 80, SysInfo(2), AY_YAZI);
  GrPrint(16, AY_SATIR_Y + 104, "Donanım listesi: kabukta rapor", AY_YAZI);
  GrPrint(16, AY_SATIR_Y + 128, "KatharsisOS - Alihan (Padros)", AY_BASLIK);
  AyPilCiz(AY_SATIR_Y + 152);
}

I64 AY_EKSI_X = 112;        // [-] düğmesi; [+] sağ kenarda

U0 AyDuzeyCiz(I64 y, I64 renk)
{
  I64 d = CfgGet("duzey"), en = WinW - AY_EKSI_X - 128;
  U8 *s = StrPrint("%%%d", d);
  GrPrint(16, y, "Düzey", renk);
  GrPrint(AY_EKSI_X, y, "[-]", renk);
  GrRect(AY_EKSI_X + 32, y, en, 8, renk);
  GrRect(AY_EKSI_X + 33, y + 1, en - 2, 6, AY_ZEMIN);
  GrRect(AY_EKSI_X + 33, y + 1, (en - 2) * d / 100, 6, AY_BASLIK);
  GrPrint(WinW - 84, y, s, renk);
  GrPrint(WinW - 40, y, "[+]", renk);
  Free(s);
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
    if (ay_sekme == AY_SES && i == 2)
      AyDuzeyCiz(y, renk);
    else {
      if (ay_sekme == AY_SES && i == 3) {
        if (CfgGet("acilis"))
          GrPrint(16, y, "[■]", renk);
        else
          GrPrint(16, y, "[ ]", renk);
      } else if (AyDeger(i) == secili)
        GrPrint(16, y, "(■)", renk);
      else
        GrPrint(16, y, "( )", renk);
      if (ay_sekme == AY_EKRAN)
        ad = ScrOptName(i);
      else
        ad = ay_secenek[ay_sekme * 4 + i];
      GrPrint(48, y, ad, renk);
    }
  }
  y = AY_SATIR_Y + ay_sayi[ay_sekme] * AY_SATIR_BOY + 8;
  if (!HomeDsk) GrPrint(16, y, "Kalıcı disk yok: kapanınca unutulur", AY_VURGU);
  if (ay_sekme == AY_SES) {
    GrPrint(16, y + 20, "+ ve - düzeyi değiştirir.", AY_YAZI);
    GrPrint(16, y + 32, "Klavyenin ses tuşları da olur.", AY_YAZI);
    if (!SndCard) {
      GrPrint(16, y + 52, "Ses kartı bulunamadı. Düzey", AY_VURGU);
      GrPrint(16, y + 64, "PC hoparlöründe değişmez.", AY_VURGU);
    }
  }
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

// Yazı kutusuna gelen harfi ekler ya da son harfi siler; en çok 126 bayt.
U0 AyKutu(U8 *b, I64 kod)
{
  I64 n = StrLen(b);
  if (kod == 8) {
    while (n && (b[n - 1] & 0xC0) == 0x80) n--;
    if (n) n--;
  } else if (kod >= 32 && kod < 0x800 && n < 126) {
    if (kod < 0x80)
      b[n++] = kod;
    else {
      b[n++] = 0xC0 | kod >> 6;
      b[n++] = 0x80 | kod & 0x3F;
    }
  }
  b[n] = 0;
}

// Parola yazılırken gelen tuş.
U0 AyWfYaz(I64 kod)
{
  if (kod == 27)
    ay_wf_yaz = FALSE;
  else if (kod == 9)
    ay_wf_goster = !ay_wf_goster;
  else if (kod == 10) {
    if (*ay_wf_parola) AyWfBaglan(ay_wf_ad, ay_wf_parola);
  } else
    AyKutu(ay_wf_parola, kod);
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

// ---- Saat sekmesi: ilk satır saat dilimi, ötekiler sırayla saat, dakika, gün, ay, yıl.

I64 AY_DILIM = 37;
I64 ay_dilim[37];           // UTC'den fark, dakika
U8 *ay_dilim_yer[37];
I64 ay_dn;
U0 AyD(I64 fark, U8 *yer) { ay_dilim[ay_dn] = fark; ay_dilim_yer[ay_dn++] = yer; }
AyD(-720, "Baker Adası");           AyD(-660, "Samoa (ABD)");        AyD(-600, "Hawaii");
AyD(-570, "Markiz Adaları");        AyD(-540, "Alaska");             AyD(-480, "Los Angeles");
AyD(-420, "Denver");                AyD(-360, "Chicago, Meksiko");   AyD(-300, "New York, Lima");
AyD(-240, "Santiago, La Paz");      AyD(-210, "Newfoundland");       AyD(-180, "Buenos Aires");
AyD(-120, "Güney Georgia");         AyD(-60, "Azorlar");             AyD(0, "UTC, Londra (kış)");
AyD(60, "Berlin, Paris (kış)");     AyD(120, "Atina, Kahire (kış)"); AyD(180, "İstanbul, Mekke");
AyD(210, "Tahran");                 AyD(240, "Bakü, Dubai");         AyD(270, "Kabil");
AyD(300, "Taşkent, Karaçi");        AyD(330, "Delhi");               AyD(345, "Katmandu");
AyD(360, "Bişkek, Dakka");          AyD(390, "Yangon");              AyD(420, "Bangkok, Cakarta");
AyD(480, "Pekin, Singapur");        AyD(525, "Eucla");               AyD(540, "Tokyo, Seul");
AyD(570, "Darwin");                 AyD(600, "Sidney, Brisbane (kış)"); AyD(630, "Lord Howe (kış)");
AyD(660, "Solomon Adaları");        AyD(720, "Auckland (kış)");      AyD(765, "Chatham (kış)");
AyD(780, "Tonga");

U8 *ay_saat_ad[6];
ay_saat_ad[0] = "Dilim"; ay_saat_ad[1] = "Saat"; ay_saat_ad[2] = "Dakika";
ay_saat_ad[3] = "Gün";   ay_saat_ad[4] = "Ay";   ay_saat_ad[5] = "Yıl";

// Seçili dilimin listedeki yeri; dosyaya elle yazılmış bir değerse ondan önceki.
I64 AyDilimNo()
{
  I64 i, n = 0;
  for (i = 0; i < AY_DILIM; i++)
    if (ay_dilim[i] <= CfgGet("dilim")) n = i;
  return n;
}

I64 AyAyGun(I64 yil, I64 ay)
{
  if (ay == 2) {
    if (yil % 4) return 28;
    return 29;                // 2000-2099 arasında dörde bölünen her yıl
  }
  if (ay == 4 || ay == 6 || ay == 9 || ay == 11) return 30;
  return 31;
}

// Seçili satırı bir artırır ya da azaltır; saat 23'ten sonra 0 olur, gün değişmez.
U0 AySaatDegis(I64 yon)
{
  I64 yil = TimeGet(0), ay = TimeGet(1), gun = TimeGet(2), saat = TimeGet(3), dk = TimeGet(4), sn = TimeGet(5), n;
  switch (ay_satir) {
    case 0:
      n = AyDilimNo + yon;
      if (n >= 0 && n < AY_DILIM) CfgSet("dilim", ay_dilim[n]);
      return;
    case 1: saat = (saat + yon + 24) % 24; break;
    case 2: dk = (dk + yon + 60) % 60; sn = 0; break;
    case 3: n = AyAyGun(yil, ay); gun = (gun - 1 + yon + n) % n + 1; break;
    case 4: ay = (ay + yon + 11) % 12 + 1; break;
    case 5:
      yil += yon;
      if (yil < 2000 || yil > 2099) return;
      break;
  }
  TimeSet(yil, ay, gun, saat, dk, sn);
}

U0 AySaatCiz()
{
  I64 i, y, renk, d = CfgGet("dilim"), m = d;
  U8 *s, isaret = '+';
  if (d < 0) { m = -d; isaret = '-'; }
  for (i = 0; i < 6; i++) {
    y = AY_SATIR_Y + i * AY_SATIR_BOY;
    renk = AY_YAZI;
    if (i == ay_satir) {
      GrRect(8, y - 6, WinW - 16, AY_SATIR_BOY, AY_CUBUK);
      renk = AY_CUBUK_YAZI;
    }
    switch (i) {
      case 0: s = StrPrint("UTC%c%02d:%02d", isaret, m / 60, m % 60); break;
      case 1: s = StrPrint("%02d", TimeGet(3)); break;
      case 2: s = StrPrint("%02d", TimeGet(4)); break;
      case 3: s = StrPrint("%d", TimeGet(2)); break;
      case 4: s = StrPrint("%d", TimeGet(1)); break;
      case 5: s = StrPrint("%d", TimeGet(0)); break;
    }
    GrPrint(16, y, ay_saat_ad[i], renk);
    GrPrint(AY_EKSI_X, y, "[-]", renk);
    GrPrint(WinW - 40, y, "[+]", renk);
    GrPrint((AY_EKSI_X + WinW - 16) / 2 - StrLen(s) * 4, y, s, renk);
    Free(s);
  }
  y = AY_SATIR_Y + 6 * AY_SATIR_BOY + 8;
  GrPrint(16, y, ay_dilim_yer[AyDilimNo], AY_BASLIK);
  s = StrPrint("%02d.%02d.%d  %02d:%02d:%02d", TimeGet(2), TimeGet(1), TimeGet(0), TimeGet(3), TimeGet(4), TimeGet(5));
  GrPrint(16, y + 16, s, AY_YAZI);
  Free(s);
  GrPrint(16, y + 40, "Önce dilimi seç, saat yanlışsa", AY_YAZI);
  GrPrint(16, y + 52, "sonra düzelt. Bilgisayarın", AY_YAZI);
  GrPrint(16, y + 64, "kendi saati değişmez.", AY_YAZI);
  if (!HomeDsk) GrPrint(16, y + 84, "Kalıcı disk yok: unutulur", AY_VURGU);
}

// ---- Kullanıcı bölümü

U0 AyKulSec()
{
  U8 *s;
  ay_kul_hata = "";
  if (ay_satir == 0) {
    s = KulAd;
    StrCpy(ay_kul_ad, s);
    Free(s);
    ay_kul_yaz = TRUE;
  } else if (ay_satir == 1)
    Ressam(TRUE);
  else if (ay_resim_var) {
    if (Del("/Home/Profil.BMP")) ay_kul_hata = "Resim silinemedi";
    ay_resim_an = -5000;
  }
}

U0 AyKulYaz(I64 kod)
{
  if (kod == 27)
    ay_kul_yaz = FALSE;
  else if (kod == 10) {
    if (!KulAdYaz(ay_kul_ad)) ay_kul_hata = "Ad saklanamadı";
    ay_kul_yaz = FALSE;
  } else if (kod == 8 || AyHarf(ay_kul_ad) < 24)
    AyKutu(ay_kul_ad, kod);
}

U0 AyKulCiz()
{
  I64 i, y, renk;
  U8 *s, *ad = KulAd;
  GrRect(14, 56, 132, 132, AY_CUBUK);
  GrSprite(16, 58, 128, 128, ay_buyuk, 0);
  for (i = 0; i < 3; i++) {
    y = AyBas + i * AY_SATIR_BOY;
    renk = AY_YAZI;
    if (i == ay_satir) {
      GrRect(8, y - 6, WinW - 16, AY_SATIR_BOY, AY_CUBUK);
      renk = AY_CUBUK_YAZI;
    }
    if (!i) {
      if (ay_kul_yaz)
        s = StrPrint("Ad: %s_", ay_kul_ad);
      else if (*ad)
        s = StrPrint("Ad: %s", ad);
      else
        s = StrPrint("Ad: (yok)");
      GrPrint(16, y, s, renk);
      Free(s);
    } else if (i == 1) {
      if (ay_resim_var)
        GrPrint(16, y, "Resmi düzenle (Ressam)", renk);
      else
        GrPrint(16, y, "Resim çiz (Ressam)", renk);
    } else {
      GrPrint(16, y, "Resmi kaldır", renk);
    }
  }
  Free(ad);
  y = AyBas + 3 * AY_SATIR_BOY + 8;
  if (*ay_kul_hata)
    GrPrint(16, y, ay_kul_hata, AY_VURGU);
  else if (ay_kul_yaz)
    GrPrint(16, y, "Enter saklar, Esc vazgeçer", AY_VURGU);
  else if (!HomeDsk)
    GrPrint(16, y, "Kalıcı disk yok: unutulur", AY_VURGU);
}

// ---- Ana sayfa

// Bölümün o anki değeri; Free ile geri verilir.
U8 *AyOzet(I64 no)
{
  U8 *s;
  I64 n = 0;
  if (no == AY_KUL) {
    s = KulAd;
    if (*s) return s;
    Free(s);
    return StrPrint("ad yok");
  }
  if (no == AY_EKRAN) {
    // "640x480 (klasik, 3 kat)": yalnız boyu
    s = StrPrint("%s", ScrOptName(-1));
    while (s[n] && s[n] != ' ') n++;
    s[n] = 0;
    return s;
  }
  if (no == AY_SES && CfgGet("ses")) return StrPrint("%%%d", CfgGet("duzey"));
  if (ay_ad[no]) return StrPrint("%s", ay_secenek[no * 4 + CfgGet(ay_ad[no])]);
  if (no == AY_WIFI) {
    if (WifiState == 5) return StrPrint("%s", WifiName(-1));
    if (WifiState) return StrPrint("açık");
    return StrPrint("kapalı");
  }
  if (no == AY_SAAT) return StrPrint("%02d:%02d", TimeGet(3), TimeGet(4));
  if (PilGet(0) >= 0) return StrPrint("%s, pil %%%d", SysInfo(9), PilGet(0));
  return StrPrint("%s", SysInfo(9));
}

U0 AyAnaCiz()
{
  I64 i, y, renk;
  U8 *s = KulAd;
  GrRect(14, 34, 68, 68, AY_CUBUK);
  GrSprite(16, 36, 64, 64, ay_resim, 0);
  if (*s)
    GrPrint(92, 46, s, AY_BASLIK);
  else
    GrPrint(92, 46, "Adını yaz", AY_BASLIK);
  Free(s);
  s = StrPrint("KatharsisOS %s", SysInfo(9));
  GrPrint(92, 64, s, AY_YAZI);
  Free(s);
  GrPrint(92, 80, SysInfo(2), AY_YAZI);
  for (i = 0; i < ay_sayi[AY_ANA]; i++) {
    y = AyBas + i * AY_SATIR_BOY;
    renk = AY_YAZI;
    if (i == ay_satir) {
      GrRect(8, y - 6, WinW - 16, AY_SATIR_BOY, AY_CUBUK);
      renk = AY_CUBUK_YAZI;
    }
    GrPrint(16, y, ay_bolum[i + 1], renk);
    s = AyOzet(i + 1);
    GrPrint(104, y, s, renk);
    Free(s);
    GrPrint(WinW - 24, y, ">", renk);
  }
}

U0 AyCiz()
{
  GrRect(0, 0, WinW, WinH, AY_ZEMIN);
  GrRect(0, 0, WinW, 24, AY_CUBUK);
  AyResimOku;
  if (ay_sekme == AY_ANA)
    GrPrint(16, 9, "Sistem Ayarları", AY_CUBUK_YAZI);
  else {
    GrPrint(16, 9, "< Sistem Ayarları", AY_CUBUK_YAZI);
    GrPrint(16, 36, ay_baslik[ay_sekme], AY_BASLIK);
  }
  if (ay_sekme == AY_ANA)
    AyAnaCiz;
  else if (ay_sekme == AY_KUL)
    AyKulCiz;
  else if (ay_sekme == AY_WIFI)
    AyWifiCiz;
  else if (ay_sekme == AY_SAAT)
    AySaatCiz;
  else if (ay_ad[ay_sekme])
    AySecenekCiz;
  else
    AySistemCiz;
  if (ay_sekme == AY_SAAT)
    GrPrint(8, WinH - 24, "+ ve Enter artırır, - azaltır", AY_YAZI);
  else if (ay_sekme == AY_ANA)
    GrPrint(8, WinH - 24, "Oklar gezinir, Enter açar,", AY_YAZI);
  else
    GrPrint(8, WinH - 24, "Oklar gezinir, Enter seçer,", AY_YAZI);
  if (ay_sekme == AY_WIFI)
    GrPrint(8, WinH - 12, "T arar, U ağı unutur, Esc geri", AY_YAZI);
  else if (ay_sekme == AY_ANA)
    GrPrint(8, WinH - 12, "Esc kapatır", AY_YAZI);
  else
    GrPrint(8, WinH - 12, "Esc geri döner", AY_YAZI);
  GrFlip;
}

// Bölümden ana sayfaya; seçili satır çıkılan bölümde kalır.
U0 AyGeri()
{
  I64 no = ay_sekme;
  AySekmeSec(AY_ANA);
  ay_satir = no - 1;
}

// Seçili satırın işi; Saat bölümünde değer artar.
U0 AySec()
{
  if (ay_sekme == AY_ANA)
    AySekmeSec(ay_satir + 1);
  else if (ay_sekme == AY_KUL)
    AyKulSec;
  else if (ay_sekme == AY_WIFI)
    AyWfSec;
  else if (ay_sekme == AY_SAAT)
    AySaatDegis(1);
  else
    AyUygula;
}

U0 AyTus(I64 tus)
{
  I64 kod = tus & 0x1FFFFF, n = ay_sayi[ay_sekme];
  if (ay_wf_yaz) {
    AyWfYaz(kod);
    return;
  }
  if (ay_kul_yaz) {
    AyKulYaz(kod);
    return;
  }
  switch (kod) {
    case 27:
      if (ay_sekme == AY_ANA)
        ay_bitti = TRUE;
      else
        AyGeri;
      break;
    case 9:
    case 0x1F004D: AySekmeSec(ay_sekme + 1); break;
    case 0x1F004B: AySekmeSec(ay_sekme - 1); break;
    case 0x1F0048: if (n) ay_satir = (ay_satir + n - 1) % n; break;
    case 0x1F0050: if (n) ay_satir = (ay_satir + 1) % n; break;
    case 10:
    case 32:       AySec; break;
    case 43:   // +
      if (ay_sekme == AY_SAAT) AySaatDegis(1);
      if (ay_sekme == AY_SES) AyDuzey(1);
      break;
    case 45:   // -
      if (ay_sekme == AY_SAAT) AySaatDegis(-1);
      if (ay_sekme == AY_SES) AyDuzey(-1);
      break;
    case 117:  // u
      if (ay_sekme == AY_WIFI && ay_satir) WifiForget(WifiName(ay_satir - 1));
      break;
    case 116:  // t
      if (ay_sekme == AY_WIFI && WifiState == 2) WifiScan;
      break;
  }
}

U0 AyArtir(I64 yon)
{
  if (ay_sekme == AY_SES)
    AyDuzey(yon);
  else
    AySaatDegis(yon);
}

U0 AyTikla(I64 x, I64 y)
{
  I64 i;
  if (y < 26) {
    if (ay_sekme != AY_ANA) AyGeri;
    return;
  }
  if (ay_wf_yaz || ay_kul_yaz) return;
  i = (y - AyBas + 6) / AY_SATIR_BOY;
  if (ay_sekme == AY_WIFI) {
    if (y < AY_SATIR_Y - 6 || i >= AyWfSigan) return;
    if (i) i += ay_wf_ilk;
    if (i >= ay_sayi[AY_WIFI]) return;
    ay_satir = i;
    AyWfSec;
    return;
  }
  if (y >= AyBas - 6 && i < ay_sayi[ay_sekme]) {
    ay_satir = i;
    if (ay_sekme != AY_SAAT && (ay_sekme != AY_SES || i != 2))
      AySec;
    else if (x >= WinW - 48)
      AyArtir(1);
    else if (x >= AY_EKSI_X - 8 && x < AY_EKSI_X + 32)
      AyArtir(-1);
  }
}

U0 AyCalis()
{
  I64 tus, basili = MsBtn, onceki;
  AySekmeSec(AY_ANA);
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
