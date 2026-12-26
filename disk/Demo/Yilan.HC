// Yılan.   #include "Yilan.HC"
// Oklar ya da WASD: yön   P: duraklat   Esc / Q: çıkış   R: yeniden
// Sınama: önce  I64 YilanOto = 600;  yazılırsa 600 kare kendi kendine oynar.
#include "/Lib/Ses.HC"

// Daha önce tanımlandıysa değeri korunur, tanımlanmadıysa 0'dır.
I64 YilanOto;

// Alan 32 x 22 hücre. Hücre numarası: satır * 32 + sütun.
I64 YL_EN = 32, YL_BOY = 22, YL_HUCRE = 704, YL_K = 20, YL_UST = 36;
// Yönler: 0 yukarı, 1 sağ, 2 aşağı, 3 sol. Tersi (yön + 2) % 4.
I64 YL_DX[4], YL_DY[4];
YL_DX[0] = 0;  YL_DX[1] = 1; YL_DX[2] = 0; YL_DX[3] = -1;
YL_DY[0] = -1; YL_DY[1] = 0; YL_DY[2] = 1; YL_DY[3] = 0;
// Tarama kodlu tuşlar (oklar)
I64 YL_YUKARI = 0x1F0048, YL_SAG = 0x1F004D, YL_ASAGI = 0x1F0050, YL_SOL = 0x1F004B;
// Durumlar
I64 YL_GIRIS = 0, YL_OYUN = 1, YL_DURAK = 2, YL_BITTI = 3, YL_CIK = 4;

// Gövde halka tampondur: baş ilerler, kuyruk arkadan silinir.
I64 yl_govde[704];
U8  yl_dolu[704];           // hücrede yılan var mı
I64 yl_bas, yl_boyu;        // tampondaki baş yeri ve uzunluk
I64 yl_yon;
I64 yl_kuyruk[3];           // henüz uygulanmamış dönüşler
I64 yl_bekleyen;
I64 yl_yem, yl_odul;        // hücre numarası, yoksa -1
I64 yl_odul_ms;             // ödülün kalan süresi
I64 yl_yenen, yl_puan, yl_rekor;
I64 yl_birikim;             // henüz adıma dönüşmemiş süre (ms)
I64 yl_durum, yl_kayit_hatasi;

// Yazılar bir kez oluşturulur: döngüde "..." kullanmak her karede bellek ayırır.
U8 *yl_yol        = "/Home/Yilan.skor";
U8 *yl_m_puan     = "PUAN";
U8 *yl_m_rekor    = "REKOR";
U8 *yl_m_ad       = "Y I L A N";
U8 *yl_m_basla    = "Başlamak için Enter ya da boşluk";
U8 *yl_m_yon      = "Oklar / WASD: yön    P: duraklat";
U8 *yl_m_cikis    = "Esc / Q: çıkış";
U8 *yl_m_durak    = "DURAKLATILDI - devam için P";
U8 *yl_m_bitti    = "OYUN BİTTİ";
U8 *yl_m_yeniden  = "R: yeniden oyna    Esc: çıkış";
U8 *yl_m_kayit    = "Rekor kaydedilemedi";
U8 yl_rakam[24];            // sayılar buraya yazılır

// ---- Rekor

// Dosya yoksa ya da içinde rakamdan başka bir şey varsa 0.
I64 YlRekorOku()
{
  U8 *s = FileRead(yl_yol);
  if (!s) return 0;
  I64 i, n = FileSize(yl_yol), v = 0;
  if (n < 1 || n > 15) n = 0;
  for (i = 0; i < n; i++) {
    if (s[i] < '0' || s[i] > '9') {
      v = 0;
      break;
    }
    v = v * 10 + s[i] - '0';
  }
  Free(s);
  return v;
}

// Sayıyı yl_rakam'a yazar, uzunluğunu döndürür (StrPrint bellek ayırırdı).
I64 YlSayi(I64 v)
{
  I64 i, n = 1, t = v;
  while (t >= 10) {
    t /= 10;
    n++;
  }
  for (i = n - 1; i >= 0; i--) {
    yl_rakam[i] = '0' + v % 10;
    v /= 10;
  }
  yl_rakam[n] = 0;
  return n;
}

// Yazılamazsa oyun sürer, yalnız bitiş ekranında söylenir.
U0 YlRekorYaz()
{
  if (YilanOto) return;     // sınama gerçek rekora dokunmaz
  I64 n = YlSayi(yl_rekor);
  yl_kayit_hatasi = FileWrite(yl_yol, yl_rakam, n) != n;
}

// ---- Oyun kuralları

// Rastgele boş bir hücre; hiç yoksa -1.
I64 YlBosHucre()
{
  I64 i, bos = 0;
  for (i = 0; i < YL_HUCRE; i++)
    if (!yl_dolu[i] && i != yl_yem && i != yl_odul) bos++;
  if (!bos) return -1;
  I64 sira = Rand % bos;
  for (i = 0; i < YL_HUCRE; i++)
    if (!yl_dolu[i] && i != yl_yem && i != yl_odul)
      if (!sira--) return i;
  return -1;
}

U0 YlSifirla()
{
  I64 i;
  for (i = 0; i < YL_HUCRE; i++) yl_dolu[i] = 0;
  yl_boyu = 4;
  yl_bas = yl_boyu - 1;
  for (i = 0; i < yl_boyu; i++) {
    yl_govde[i] = 11 * YL_EN + 6 + i;
    yl_dolu[yl_govde[i]] = 1;
  }
  yl_yon = 1;
  yl_bekleyen = 0;
  yl_yem = -1;
  yl_odul = -1;
  yl_yem = YlBosHucre;
  yl_yenen = 0;
  yl_puan = 0;
  yl_birikim = 0;
  yl_kayit_hatasi = 0;
}

// Dönüş sıraya girer; bir adım içinde basılan iki tuş da sayılır. Karşılaştırma
// sıradaki son yönle yapılır, böylece yılan hiçbir zaman kendi üstüne dönemez.
U0 YlDon(I64 yon)
{
  I64 son = yl_yon;
  if (yl_bekleyen) son = yl_kuyruk[yl_bekleyen - 1];
  if (yl_bekleyen < 3 && yon != son && yon != (son + 2) % 4)
    yl_kuyruk[yl_bekleyen++] = yon;
}

// Puan arttıkça adım süresi kısalır.
I64 YlAdimSuresi()
{
  I64 ms = 140 - yl_puan / 5;
  if (ms < 60) ms = 60;
  return ms;
}

U0 YlBitir()
{
  yl_durum = YL_BITTI;
  Boom;
  if (yl_puan > yl_rekor) {
    yl_rekor = yl_puan;
    YlRekorYaz;
  }
}

U0 YlAdim()
{
  I64 i;
  if (yl_bekleyen) {
    yl_yon = yl_kuyruk[0];
    yl_bekleyen--;
    for (i = 0; i < yl_bekleyen; i++) yl_kuyruk[i] = yl_kuyruk[i + 1];
  }
  I64 bas = yl_govde[yl_bas];
  I64 x = bas % YL_EN + YL_DX[yl_yon];
  I64 y = bas / YL_EN + YL_DY[yl_yon];
  if (x < 0 || x >= YL_EN || y < 0 || y >= YL_BOY) {
    YlBitir;
    return;
  }
  I64 yeni = y * YL_EN + x;
  // Yem yenmiyorsa kuyruk önce çekilir: boşalan yere girilebilir.
  if (yeni != yl_yem)
    yl_dolu[yl_govde[(yl_bas - yl_boyu + 1 + YL_HUCRE) % YL_HUCRE]] = 0;
  if (yl_dolu[yeni]) {
    YlBitir;
    return;
  }
  yl_bas = (yl_bas + 1) % YL_HUCRE;
  yl_govde[yl_bas] = yeni;
  yl_dolu[yeni] = 1;
  if (yeni == yl_yem) {
    yl_boyu++;
    yl_puan += 10;
    Coin;
    yl_yem = -1;
    yl_yem = YlBosHucre;
    // Her beşinci yemden sonra kısa süreli ödül
    if (++yl_yenen % 5 == 0 && yl_odul < 0) {
      yl_odul = YlBosHucre;
      yl_odul_ms = 5000;
    }
    if (yl_yem < 0) YlBitir;   // alan doldu
  } else if (yeni == yl_odul) {
    yl_puan += 50;
    yl_odul = -1;
    Jump;
  }
}

// Sınama oyuncusu: çarpmayan yönlerden yeme en yakın olanı seçer.
U0 YlOtoYon()
{
  I64 d, x, y, uzak, en_iyi = 100000, secim = yl_yon;
  I64 bas = yl_govde[yl_bas], hedef = yl_yem;
  if (yl_odul >= 0) hedef = yl_odul;
  for (d = 0; d < 4; d++) {
    x = bas % YL_EN + YL_DX[d];
    y = bas / YL_EN + YL_DY[d];
    if (d != (yl_yon + 2) % 4 && x >= 0 && x < YL_EN && y >= 0 && y < YL_BOY
        && !yl_dolu[y * YL_EN + x]) {
      uzak = Abs(x - hedef % YL_EN) + Abs(y - hedef / YL_EN);
      if (uzak < en_iyi) {
        en_iyi = uzak;
        secim = d;
      }
    }
  }
  YlDon(secim);
}

// ---- Girdi ve zaman

U0 YlTus(I64 k)
{
  k &= 0x1FFFFF;             // Shift, Ctrl, Alt bitlerini at
  if (k >= 'A' && k <= 'Z') k += 'a' - 'A';
  if (k == 27 || k == 'q') {
    yl_durum = YL_CIK;
  } else if (yl_durum == YL_GIRIS) {
    if (k == '\n' || k == ' ') yl_durum = YL_OYUN;
  } else if (yl_durum == YL_BITTI) {
    if (k == 'r') {
      YlSifirla;
      yl_durum = YL_OYUN;
    }
  } else if (k == 'p') {
    if (yl_durum == YL_OYUN)
      yl_durum = YL_DURAK;
    else
      yl_durum = YL_OYUN;
  } else if (yl_durum == YL_OYUN) {
    if (k == 'w' || k == YL_YUKARI) YlDon(0);
    if (k == 'd' || k == YL_SAG)    YlDon(1);
    if (k == 's' || k == YL_ASAGI)  YlDon(2);
    if (k == 'a' || k == YL_SOL)    YlDon(3);
  }
}

// Geçen süre kadar ilerler: hız, saniyedeki kare sayısına bağlı değildir.
U0 YlIlerle(I64 ms)
{
  if (yl_durum != YL_OYUN) return;
  if (ms > 200) ms = 200;    // uzun bir duraksama yılanı ışınlamasın
  if (yl_odul >= 0) {
    yl_odul_ms -= ms;
    if (yl_odul_ms <= 0) yl_odul = -1;
  }
  yl_birikim += ms;
  while (yl_durum == YL_OYUN && yl_birikim >= YlAdimSuresi) {
    yl_birikim -= YlAdimSuresi;
    if (YilanOto) YlOtoYon;
    YlAdim;
  }
}

// ---- Çizim

U0 YlHucreCiz(I64 h, I64 pay, I64 renk)
{
  GrRect(h % YL_EN * YL_K + pay, h / YL_EN * YL_K + YL_UST + pay,
         YL_K - 2 * pay, YL_K - 2 * pay, renk);
}

// GrCircle yalnız çember çizer; içi dolu daire satır satır boyanır.
U0 YlDaire(I64 h, I64 r, I64 renk)
{
  I64 x = h % YL_EN * YL_K + YL_K / 2, y = h / YL_EN * YL_K + YL_UST + YL_K / 2;
  I64 dy, w;
  for (dy = -r; dy <= r; dy++) {
    w = ToI64(Sqrt(r * r + r - dy * dy));
    GrRect(x - w, y + dy, 2 * w + 1, 1, renk);
  }
}

// Yazıyı yatayda ortalar. StrLen bayt sayar; Türkçe harf iki bayttır, ama ekranda birdir.
U0 YlOrtala(I64 y, U8 *s, I64 renk)
{
  I64 i, n = 0;
  for (i = 0; s[i]; i++)
    if ((s[i] & 0xC0) != 0x80) n++;
  GrPrint(320 - n * 4, y, s, renk);
}

U0 YlPano(I64 y)
{
  GrRect(152, y, 336, 120, 1);
  GrLine(152, y, 487, y, 15);
  GrLine(152, y + 119, 487, y + 119, 15);
  GrLine(152, y, 152, y + 119, 15);
  GrLine(487, y, 487, y + 119, 15);
}

U0 YlCiz(I64 kare)
{
  I64 i;
  GrRect(0, 0, 640, 480, 0);
  GrPrint(8, 12, yl_m_puan, 7);
  YlSayi(yl_puan);
  GrPrint(56, 12, yl_rakam, 15);
  GrPrint(528, 12, yl_m_rekor, 7);
  YlSayi(yl_rekor);
  GrPrint(584, 12, yl_rakam, 14);
  GrLine(0, YL_UST - 2, 639, YL_UST - 2, 8);

  for (i = 0; i < yl_boyu; i++)
    YlHucreCiz(yl_govde[(yl_bas - i + YL_HUCRE) % YL_HUCRE], 1, 2);
  YlHucreCiz(yl_govde[yl_bas], 1, 10);
  YlHucreCiz(yl_govde[yl_bas], 7, 0);
  if (yl_yem >= 0) YlDaire(yl_yem, 7, 12);
  // Ödül yanıp söner; üstteki çubuk kalan süreyi gösterir.
  if (yl_odul >= 0) {
    if (kare / 8 % 2)
      YlDaire(yl_odul, 9, 14);
    else
      YlDaire(yl_odul, 7, 13);
    GrRect(220, 12, yl_odul_ms / 25, 8, 14);
  }

  if (yl_durum == YL_GIRIS) {
    YlPano(92);             // başlangıçta yılan görünsün diye yukarıda
    YlOrtala(108, yl_m_ad, 10);
    YlOrtala(136, yl_m_basla, 15);
    YlOrtala(160, yl_m_yon, 11);
    YlOrtala(184, yl_m_cikis, 7);
  } else if (yl_durum == YL_DURAK) {
    YlPano(160);
    YlOrtala(216, yl_m_durak, 15);
  } else if (yl_durum == YL_BITTI) {
    YlPano(160);
    YlOrtala(176, yl_m_bitti, 12);
    GrPrint(268, 204, yl_m_puan, 7);
    YlSayi(yl_puan);
    GrPrint(324, 204, yl_rakam, 15);
    YlOrtala(232, yl_m_yeniden, 11);
    if (yl_kayit_hatasi) YlOrtala(256, yl_m_kayit, 12);
  }
}

// ---- Ana döngü

U0 YlOyna()
{
  I64 k, kare = 0, simdi, once, ilk, taban, sira = 0, bekle;
  I64 bellek;

  WinArea(640, 480);         // büyük ekranda ortada durur
  Seed(Ticks);
  yl_rekor = YlRekorOku;
  YlSifirla;
  yl_durum = YL_GIRIS;
  if (YilanOto) yl_durum = YL_OYUN;
  while (KeyScan) {}         // önceden basılan tuşlar sayılmasın

  bellek = MemUsed;
  ilk = Ticks;
  once = ilk;
  taban = ilk;
  while (yl_durum != YL_CIK) {
    while ((k = KeyScan) != 0) YlTus(k);
    if (yl_durum == YL_CIK) break;
    simdi = Ticks;
    YlIlerle(simdi - once);
    once = simdi;
    if (YilanOto && yl_durum == YL_BITTI) YlTus('r');
    YlCiz(kare);
    GrFlip;
    kare++;
    if (YilanOto && kare >= YilanOto) break;
    // n. karenin zamanı taban + n * 1000 / 60; yuvarlama hatası birikmez.
    sira++;
    bekle = taban + sira * 1000 / 60 - Ticks;
    if (bekle > 0) {
      Sleep(bekle);
    } else if (bekle < -100) {
      taban = Ticks;         // çok geride kaldıysak yakalamaya çalışma
      sira = 0;
    }
  }
  simdi = Ticks - ilk;
  bellek = MemUsed - bellek;

  if (yl_puan > yl_rekor) {  // oyun ortasında çıkıldıysa
    yl_rekor = yl_puan;
    YlRekorYaz;
  }
  while (KeyScan) {}
  GrCls;
  if (YilanOto)
    "YILAN kare=%d ms=%d bellek=%d puan=%d\n", kare, simdi, bellek, yl_puan;
}

YlOyna;
