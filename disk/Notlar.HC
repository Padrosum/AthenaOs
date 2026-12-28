// Not defteri. Kabukta:  not   ya da her yerden Ctrl+Alt+N
// Solda notlar, sağda yazı. Her not /Home/Notlar klasöründe düz yazı dosyasıdır; ilk satırı adıdır.
// Kaydet tuşu yoktur: yazmayı bırakınca kendisi kaydeder.
// Ctrl+N: yeni   Ctrl+D: sil   Tab: liste ile yazı arasında geç   Esc: kapat

I64 NO_YAZI = 16, NO_ZEMIN = 17, NO_BASLIK = 18, NO_VURGU = 19, NO_CUBUK_YAZI = 21, NO_CUBUK = 22;
I64 NO_EN_COK = 300;              // not sayısı
I64 NO_BOY = 32000;               // bir notun en büyük boyu, bayt
I64 NO_SOL = 184;                 // listenin eni
I64 NO_UST = 24, NO_ARA = 10;     // yazının başladığı yer ve satır aralığı
I64 NO_LISTE_ARA = 14;

U8 *no_dosya[300], *no_ad[300];   // en yeni başta
I64 no_say, no_sec = -1, no_ilk;  // seçili not, listenin ilk görünen satırı
Bool no_tasti;                    // hepsi listeye sığmadı

U8 no_y[32004];                   // açık notun metni
I64 no_n, no_im;                  // boyu ve imlecin yeri, bayt
I64 no_bas[32004], no_satir;      // görünen satırların başları ve sayısı
I64 no_kay, no_sutun = -1;        // ilk görünen satır; yukarı/aşağı giderken korunan sütun
Bool no_kirli, no_kilit, no_liste, no_bitti, no_sil_sor;
I64 no_kirli_an, no_ilk_kirli;
U8 *no_mesaj = "";
U8 no_gecici[520];

I64 NoEn() { return (WinW - NO_SOL - 16) / 8; }
I64 NoSigan() { return (WinH - NO_UST - 20) / NO_ARA; }
I64 NoListeSigan() { return (WinH - NO_UST - 20) / NO_LISTE_ARA; }
Bool NoDevam(I64 c) { return (c & 0xC0) == 0x80; }   // UTF-8 harfinin sonraki baytı

I64 NoIleri(I64 i)
{
  if (i < no_n) i++;
  while (i < no_n && NoDevam(no_y[i])) i++;
  return i;
}

I64 NoGeri(I64 i)
{
  if (i > 0) i--;
  while (i > 0 && NoDevam(no_y[i])) i--;
  return i;
}

// Metnin ilk dolu satırından not adı; en çok 20 harf. Free ile geri verilir.
U8 *NoAdBul(U8 *s)
{
  I64 i = 0, k = 0, harf = 0;
  U8 *ad = CAlloc(96);
  while (s[i] && s[i] <= 32) i++;
  while (s[i] && s[i] != 10 && k < 90) {
    if (!NoDevam(s[i])) harf++;
    if (harf > 20) break;
    ad[k++] = s[i] < 32 ? 32 : s[i];
    i++;
  }
  ad[k] = 0;
  return ad;
}

// ---- Dosyalar

U0 NoListeye(I64 yer, U8 *dosya, U8 *ad)
{
  I64 i;
  for (i = no_say; i > yer; i--) {
    no_dosya[i] = no_dosya[i - 1];
    no_ad[i] = no_ad[i - 1];
  }
  no_dosya[yer] = dosya;
  no_ad[yer] = ad;
  no_say++;
}

U0 NoListeden(I64 yer)
{
  I64 i;
  Free(no_dosya[yer]);
  Free(no_ad[yer]);
  no_say--;
  for (i = yer; i < no_say; i++) {
    no_dosya[i] = no_dosya[i + 1];
    no_ad[i] = no_ad[i + 1];
  }
}

// Listede a, b'den önce mi: önce tarihli notlar, yenisi başta; sonra elle konmuş dosyalar.
Bool NoOnce(U8 *a, U8 *b)
{
  I64 ra = a[13] >= '0' && a[13] <= '9', rb = b[13] >= '0' && b[13] <= '9';   // "/Home/Notlar/" 13 harftir
  if (ra != rb) return ra > rb;
  return StrCmp(a, b) > 0;
}

U0 NoOku()
{
  I64 i = 0, bas, yer;
  U8 *l, *yol, *s, *ad;
  if (!IsDir("/Home/Notlar")) MkDir("/Home/Notlar");
  l = Dir("/Home/Notlar/*.txt");
  while (l[i]) {
    bas = i;
    while (l[i] && l[i] != 10) i++;
    if (i > bas) {
      s = CAlloc(i - bas + 1);
      MemCpy(s, l + bas, i - bas);
      // Dir yalnız adı verir.
      yol = StrPrint("/Home/Notlar/%s", s);
      Free(s);
      if (!FileExists(yol) || IsDir(yol))
        Free(yol);
      else if (no_say >= NO_EN_COK) {
        no_tasti = TRUE;
        Free(yol);
      } else {
        s = FileRead(yol);
        ad = NoAdBul(s);
        Free(s);
        yer = 0;
        while (yer < no_say && NoOnce(no_dosya[yer], yol)) yer++;
        NoListeye(yer, yol, ad);
      }
    }
    if (l[i]) i++;
  }
  Free(l);
  if (no_tasti) no_mesaj = "300'den çok not var, hepsi görünmüyor";
}

Bool NoBos()
{
  I64 i;
  for (i = 0; i < no_n; i++)
    if (no_y[i] > 32) return FALSE;
  return TRUE;
}

Bool NoKaydet()
{
  if (!no_kirli || no_sec < 0) return TRUE;
  if (FileWrite(no_dosya[no_sec], no_y, no_n) != no_n) {
    no_mesaj = "KAYDEDİLEMEDİ: disk dolu ya da çıkarılmış";
    no_kirli_an = Ticks;
    no_ilk_kirli = Ticks;
    return FALSE;
  }
  no_kirli = FALSE;
  no_mesaj = "";
  return TRUE;
}

// ---- Satırlara bölme

// Görünen satırların başlarını bulur; sözcük sığmıyorsa alt satıra geçer.
U0 NoBol()
{
  I64 i = 0, sutun = 0, en = NoEn, bosluk = -1, c;
  no_satir = 0;
  no_bas[no_satir++] = 0;
  while (i < no_n) {
    c = no_y[i];
    if (c == 10) {
      no_bas[no_satir++] = i + 1;
      sutun = 0;
      bosluk = -1;
    } else if (!NoDevam(c)) {
      if (sutun >= en) {
        if (c == 32)
          bosluk = i;             // satır sonundaki boşluk taşar, görünmez
        else {
          if (bosluk > no_bas[no_satir - 1]) i = bosluk + 1;
          no_bas[no_satir++] = i;
          sutun = 0;
          bosluk = -1;
        }
      }
      if (no_y[i] == 32) bosluk = i;
      if (no_y[i] != 10) sutun++;
      else i--;
    }
    i++;
  }
}

// Baytın bulunduğu görünen satır.
I64 NoSatirBul(I64 yer)
{
  I64 a = 0, b = no_satir - 1, o;
  while (a < b) {
    o = (a + b + 1) / 2;
    if (no_bas[o] <= yer)
      a = o;
    else
      b = o - 1;
  }
  return a;
}

// Satırın sonu: satır sonu işaretinin ya da sonraki satırın yeri.
I64 NoSon(I64 s)
{
  I64 e = no_n;
  if (s + 1 < no_satir) e = no_bas[s + 1];
  if (e > no_bas[s] && (no_y[e - 1] == 10 || s + 1 < no_satir && no_y[e - 1] == 32)) e--;
  return e;
}

I64 NoSutun(I64 yer)
{
  I64 i, n = 0;
  for (i = no_bas[NoSatirBul(yer)]; i < yer; i++)
    if (!NoDevam(no_y[i])) n++;
  return n;
}

I64 NoYer(I64 s, I64 sutun)
{
  I64 i, son;
  if (s < 0) s = 0;
  if (s >= no_satir) s = no_satir - 1;
  i = no_bas[s];
  son = NoSon(s);
  while (sutun > 0 && i < son) {
    i = NoIleri(i);
    sutun--;
  }
  return i;
}

U0 NoGorunsun()
{
  I64 s = NoSatirBul(no_im), n = NoSigan;
  if (s < no_kay) no_kay = s;
  if (s >= no_kay + n) no_kay = s - n + 1;
}

U0 NoKayDuzelt()
{
  if (no_kay > no_satir - NoSigan) no_kay = no_satir - NoSigan;
  if (no_kay < 0) no_kay = 0;
}

// ---- Not seçme, açma, silme

U0 NoBosalt()
{
  no_n = 0;
  no_im = 0;
  no_y[0] = 0;
  no_kay = 0;
  no_sutun = -1;
  no_kirli = FALSE;
  no_kilit = FALSE;
}

// Açık notu bırakır: kaydeder, içi boşsa siler. Kaydedilemezse FALSE.
Bool NoBirak()
{
  if (no_sec < 0) return TRUE;
  if (!no_kilit && NoBos) {
    if (FileExists(no_dosya[no_sec])) Del(no_dosya[no_sec]);
    NoListeden(no_sec);
    no_sec = -1;
    NoBosalt;
    return TRUE;
  }
  return NoKaydet;
}

U0 NoYukle(I64 yer)
{
  U8 *s;
  I64 i, n;
  NoBosalt;
  no_mesaj = "";
  no_sec = yer;
  if (yer >= 0) {
    n = FileSize(no_dosya[yer]);
    if (n > NO_BOY) {
      no_kilit = TRUE;
      no_mesaj = "Bu dosya not defteri için çok büyük; kabukta ed ile aç";
    } else if (n > 0) {
      s = FileRead(no_dosya[yer]);
      MemCpy(no_y, s, n);
      Free(s);
      no_n = n;
      no_y[n] = 0;
      for (i = 0; i < n && !no_kilit; i++)
        if (!no_y[i]) no_kilit = TRUE;
      if (no_kilit) {
        no_n = 0;
        no_mesaj = "Bu dosya yazı değil";
      }
    }
  }
  no_im = no_n;
  NoBol;
  NoGorunsun;
}

// Listede başka nota geçer; açık not boş olduğu için silinirse sıra kayar.
U0 NoSec(I64 yer)
{
  I64 eski = no_sec, say = no_say;
  if (yer < 0 || yer >= no_say || yer == no_sec) return;
  if (!NoBirak) return;
  if (no_say < say && yer > eski) yer--;
  NoYukle(yer);
}

U0 NoYeni()
{
  I64 k = 0;
  U8 *yol;
  no_liste = FALSE;
  if (no_sec >= 0 && !no_kilit && NoBos) return;   // zaten boş bir not açık
  if (!NoBirak) return;
  if (no_say >= NO_EN_COK) {
    no_mesaj = "En çok 300 not olur; önce birini sil";
    return;
  }
  yol = StrPrint("/Home/Notlar/%04d%02d%02d-%02d%02d%02d.txt", TimeGet(0), TimeGet(1), TimeGet(2), TimeGet(3), TimeGet(4), TimeGet(5));
  while (FileExists(yol)) {
    Free(yol);
    k++;
    yol = StrPrint("/Home/Notlar/%04d%02d%02d-%02d%02d%02d-%d.txt", TimeGet(0), TimeGet(1), TimeGet(2), TimeGet(3), TimeGet(4), TimeGet(5), k);
  }
  NoListeye(0, yol, CAlloc(96));
  NoYukle(0);
  no_ilk = 0;
}

U0 NoSil()
{
  I64 yer = no_sec;
  no_sil_sor = FALSE;
  if (yer < 0) return;
  if (FileExists(no_dosya[yer]) && Del(no_dosya[yer])) {
    no_mesaj = "Silinemedi";
    return;
  }
  NoListeden(yer);
  no_sec = -1;
  if (yer >= no_say) yer = no_say - 1;
  NoYukle(yer);
  if (no_say)
    no_mesaj = "Silindi";
  else
    NoYeni;
}

// ---- Yazma

// Metin değişti: satırlar yeniden bölünür, soldaki ad yenilenir.
U0 NoDegisti()
{
  if (!no_kirli) no_ilk_kirli = Ticks;
  no_kirli = TRUE;
  no_kirli_an = Ticks;
  no_sutun = -1;
  no_mesaj = "";
  Free(no_ad[no_sec]);
  no_ad[no_sec] = NoAdBul(no_y);
  NoBol;
  NoGorunsun;
}

U0 NoCikar(I64 a, I64 b)
{
  I64 i, fark = b - a;
  if (fark <= 0) return;
  for (i = a; i + fark < no_n; i++) no_y[i] = no_y[i + fark];
  no_n -= fark;
  no_y[no_n] = 0;
  no_im = a;
  NoDegisti;
}

U0 NoEkle(I64 kod)
{
  I64 i, n = 1;
  if (kod >= 0x80) n = 2;
  if (kod >= 0x800) return;
  if (no_n + n > NO_BOY) {
    no_mesaj = "Not doldu; yeni not için Ctrl+N";
    return;
  }
  for (i = no_n - 1; i >= no_im; i--) no_y[i + n] = no_y[i];
  if (n == 1)
    no_y[no_im] = kod;
  else {
    no_y[no_im] = 0xC0 | kod >> 6;
    no_y[no_im + 1] = 0x80 | kod & 0x3F;
  }
  no_im += n;
  no_n += n;
  no_y[no_n] = 0;
  NoDegisti;
}

U0 NoGit(I64 yer)
{
  no_im = yer;
  no_sutun = -1;
  NoGorunsun;
}

U0 NoDikey(I64 fark)
{
  I64 s = NoSatirBul(no_im);
  if (no_sutun < 0) no_sutun = NoSutun(no_im);
  no_im = NoYer(s + fark, no_sutun);
  NoGorunsun;
}

U0 NoTus(I64 tus)
{
  I64 kod = tus & 0x1FFFFF, s;
  Bool ctrl = (tus & 0x02000000) != 0;
  if (no_sil_sor) {
    no_mesaj = "";
    if (kod == 'e' || kod == 'E')
      NoSil;
    no_sil_sor = FALSE;
    return;
  }
  if (kod == 27) {
    no_bitti = NoBirak;
    return;
  }
  if (kod == 9) {
    no_liste = !no_liste && no_say > 0;
    return;
  }
  if (ctrl && (kod == 'n' || kod == 'N') || no_liste && (kod == 'n' || kod == 'N')) {
    NoYeni;
    return;
  }
  if ((ctrl && (kod == 'd' || kod == 'D') || no_liste && kod == 0x1F0053) && no_sec >= 0) {
    no_sil_sor = TRUE;
    no_mesaj = "Bu not silinsin mi?  E: sil   başka tuş: vazgeç";
    return;
  }
  if (ctrl && kod == 0x1F0048 || no_liste && kod == 0x1F0048) { NoSec(no_sec - 1); return; }
  if (ctrl && kod == 0x1F0050 || no_liste && kod == 0x1F0050) { NoSec(no_sec + 1); return; }
  if (no_liste) {
    if (kod == 10 || kod == 0x1F004D) no_liste = FALSE;
    return;
  }
  if (no_sec < 0 || no_kilit) return;
  s = NoSatirBul(no_im);
  switch (kod) {
    case 0x1F004B: NoGit(NoGeri(no_im)); return;
    case 0x1F004D: NoGit(NoIleri(no_im)); return;
    case 0x1F0048: NoDikey(-1); return;
    case 0x1F0050: NoDikey(1); return;
    case 0x1F0049: NoDikey(1 - NoSigan); return;
    case 0x1F0051: NoDikey(NoSigan - 1); return;
    case 0x1F0047:
      if (ctrl) NoGit(0);
      else NoGit(no_bas[s]);
      return;
    case 0x1F004F:
      if (ctrl) NoGit(no_n);
      else NoGit(NoSon(s));
      return;
    case 8: NoCikar(NoGeri(no_im), no_im); return;
    case 0x1F0053: NoCikar(no_im, NoIleri(no_im)); return;
  }
  if (!ctrl && (kod == 10 || kod >= 32 && kod < 0x800)) NoEkle(kod);
}

U0 NoTikla(I64 x, I64 y)
{
  I64 i;
  if (no_sil_sor) {
    no_sil_sor = FALSE;
    no_mesaj = "";
  }
  if (y < NO_UST - 6) {
    if (x < NO_SOL) NoYeni;
    return;
  }
  if (y >= WinH - 20) return;
  if (x < NO_SOL) {
    i = no_ilk + (y - NO_UST + 3) / NO_LISTE_ARA;
    if (i < no_say) NoSec(i);
    no_liste = FALSE;
    return;
  }
  no_liste = FALSE;
  if (no_sec >= 0 && !no_kilit) NoGit(NoYer(no_kay + (y - NO_UST) / NO_ARA, (x - NO_SOL - 4) / 8));
}

// ---- Çizim

U0 NoCiz()
{
  I64 i, k, n, y, son, renk, sig = NoSigan, w = WinW, h = WinH;
  U8 *s;
  GrRect(0, 0, w, h, NO_ZEMIN);
  GrRect(0, 0, w, 18, NO_CUBUK);
  GrPrint(8, 5, "[+] Yeni not", NO_CUBUK_YAZI);
  s = StrPrint("%d not", no_say);
  GrPrint(NO_SOL + 8, 5, s, NO_CUBUK_YAZI);
  Free(s);
  if (no_kirli) GrPrint(w - 24, 5, "*", NO_CUBUK_YAZI);
  GrRect(NO_SOL - 2, 18, 1, h - 36, NO_CUBUK);
  // Liste
  n = NoListeSigan;
  if (no_sec >= 0 && no_sec < no_ilk) no_ilk = no_sec;
  if (no_sec >= no_ilk + n) no_ilk = no_sec - n + 1;
  if (no_ilk > no_say - n) no_ilk = no_say - n;
  if (no_ilk < 0) no_ilk = 0;
  for (i = 0; i < n && no_ilk + i < no_say; i++) {
    y = NO_UST + i * NO_LISTE_ARA;
    renk = NO_YAZI;
    if (no_ilk + i == no_sec) {
      GrRect(2, y - 3, NO_SOL - 6, NO_LISTE_ARA, NO_CUBUK);
      renk = NO_CUBUK_YAZI;
      if (no_liste) GrPrint(4, y, ">", renk);
    }
    s = no_ad[no_ilk + i];
    if (*s)
      GrPrint(14, y, s, renk);
    else
      GrPrint(14, y, "(yeni not)", renk);
  }
  // Yazı
  for (i = 0; i < sig && no_kay + i < no_satir; i++) {
    k = no_bas[no_kay + i];
    son = NoSon(no_kay + i);
    n = 0;
    while (k < son && n < 516) {
      no_gecici[n++] = no_y[k] < 32 ? 32 : no_y[k];
      k++;
    }
    no_gecici[n] = 0;
    renk = NO_YAZI;
    if (no_kay + i == 0) renk = NO_BASLIK;
    if (n) GrPrint(NO_SOL + 8, NO_UST + i * NO_ARA, no_gecici, renk);
  }
  if (no_sec >= 0 && !no_kilit) {
    if (!no_n) GrPrint(NO_SOL + 8, NO_UST, "Yazmaya başla. İlk satır notun adı olur.", NO_VURGU);
    i = NoSatirBul(no_im) - no_kay;
    if (!no_liste && i >= 0 && i < sig && Ticks / 400 % 2 == 0)
      GrRect(NO_SOL + 7 + NoSutun(no_im) * 8, NO_UST - 1 + i * NO_ARA, 2, NO_ARA, NO_VURGU);
  }
  GrRect(0, h - 18, w, 18, NO_CUBUK);
  if (*no_mesaj)
    GrPrint(8, h - 13, no_mesaj, NO_CUBUK_YAZI);
  else if (!HomeDsk)
    GrPrint(8, h - 13, "Kalıcı disk yok: notlar kapanınca silinir", NO_CUBUK_YAZI);
  else
    GrPrint(8, h - 13, "Ctrl+N yeni   Ctrl+D sil   Ctrl+Yukarı/Aşağı öbür not   Tab liste   Esc kapat", NO_CUBUK_YAZI);
  GrFlip;
}

U0 NoCalis()
{
  I64 tus, basili = MsBtn, onceki, en = NoEn, t;
  MsWheel;
  NoOku;
  if (no_say)
    NoYukle(0);
  else
    NoYeni;
  while (!no_bitti) {
    while (!no_bitti && (tus = KeyScan)) NoTus(tus);
    onceki = basili;
    basili = MsBtn;
    if (basili & 1 && !(onceki & 1)) NoTikla(MsX, MsY);
    t = MsWheel;
    if (t) {
      no_kay += t * 3;
      NoKayDuzelt;
    }
    if (en != NoEn) {              // pencere boyu değişti
      en = NoEn;
      NoBol;
      NoKayDuzelt;
      NoGorunsun;
    }
    // Yazı durunca hemen, hiç durmazsa üç saniyede bir kaydedilir.
    if (no_kirli && (Ticks - no_kirli_an > 500 || Ticks - no_ilk_kirli > 3000)) NoKaydet;
    NoCiz;
    Sleep(20);
  }
}

NoCalis;
