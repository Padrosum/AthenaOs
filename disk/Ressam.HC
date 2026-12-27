// Ressam. Kabukta:  ressam   Sol düğme çizer, tekerlek kalınlığı değiştirir. Resimler /Home/Resim klasöründe BMP'dir.
// U: geri al   S: kaydet   N: yeni resim   O: sonraki resmi aç   Q ya da Esc: çık
// Profil kipi (Ayarlar > Kullanıcı): tuval karedir; kaydedince küçüğü /Home/Profil.BMP olur.

I64 RE_PX = 80;                             // soldaki panelin eni
I64 RE_X = 80, RE_EN = 560, RE_BOY = 416;   // resim alanı: sağ üst
Bool ReProfil;
U8 ReKucuk[4096];                           // profil resminin 64x64 hâli
U8 ReAn[232960];                            // resmin son hâli
U8 ReGecmis[1164800];                       // son beş hâl
I64 ReGecBas, ReGecSay;
I64 ReArac, ReRenk, ReKalin = 3, ReNo = 1;
I64 ReX0, ReY0, ReX1, ReY1;                 // değişen bölge
Bool ReDegisti, ReCikSor;
U8 *ReMesaj;

U8 *ReAd[7];
ReAd[0] = "Kalem"; ReAd[1] = "Çizgi"; ReAd[2] = "Kutu"; ReAd[3] = "Dolu kutu";
ReAd[4] = "Çember"; ReAd[5] = "Doldur"; ReAd[6] = "Silgi";
U8 *ReMKalin = "Kalın %d", *ReMResim = "Resim %d%s", *ReMYildiz = "*", *ReMBos = "";
U8 *ReY1Y = "U geri al   S kaydet   N yeni   O sonraki   Tekerlek: kalınlık   Q çık";
U8 *ReY1P = "U geri al   S kaydet   N temizle   Tekerlek: kalınlık   Q çık";
U8 *ReMProfil = "Profil resmin kaydedildi", *ReMKayit = "Kaydedildi: /Home/Resim", *ReMHata = "Kaydedilemedi", *ReMAcildi = "Açıldı", *ReMYok = "Başka kayıtlı resim yok";
U8 *ReMBozuk = "Bu dosya Ressam'ın resmi değil", *ReMCik = "Kaydedilmedi! Çıkmak için bir daha Q", *ReMGeriYok = "Geri alınacak bir şey yok";

// 16 rengin BMP'deki karşılığı
I64 RePalet[16];
RePalet[0] = 0x000000; RePalet[1] = 0x0000AA; RePalet[2] = 0x00AA00; RePalet[3] = 0x00AAAA;
RePalet[4] = 0xAA0000; RePalet[5] = 0xAA00AA; RePalet[6] = 0xAA5500; RePalet[7] = 0xAAAAAA;
RePalet[8] = 0x555555; RePalet[9] = 0x5555FF; RePalet[10] = 0x55FF55; RePalet[11] = 0x55FFFF;
RePalet[12] = 0xFF5555; RePalet[13] = 0xFF55FF; RePalet[14] = 0xFFFF55; RePalet[15] = 0xFFFFFF;

U0 ReGoster() { GrSprite(RE_X, 0, RE_EN, RE_BOY, ReAn, 0); }

// Profil tuvalini 64x64'e indirir: her karede en çok geçen renk alınır; ince çizgi kaybolmasın diye
// zemin (beyaz) ancak karenin dörtte üçünü kaplıyorsa kazanır.
U0 ReKucult()
{
  I64 x, y, i, j, x0, x1, y0, y1, enc, say[16];
  if (!ReProfil) return;
  for (y = 0; y < 64; y++) {
    y0 = y * RE_BOY / 64;
    y1 = (y + 1) * RE_BOY / 64;
    for (x = 0; x < 64; x++) {
      x0 = x * RE_EN / 64;
      x1 = (x + 1) * RE_EN / 64;
      for (i = 0; i < 16; i++) say[i] = 0;
      for (j = y0; j < y1; j++)
        for (i = x0; i < x1; i++) say[ReAn[j * RE_EN + i]]++;
      enc = 15;
      if (say[15] * 4 < (x1 - x0) * (y1 - y0) * 3) {
        enc = 0;
        for (i = 1; i < 15; i++)
          if (say[i] > say[enc]) enc = i;
      }
      ReKucuk[y * 64 + x] = enc;
    }
  }
}

U0 ReSakla()
{
  MemCpy(ReGecmis + ReGecBas * 232960, ReAn, 232960);
  ReGecBas = (ReGecBas + 1) % 5;
  if (ReGecSay < 5) ReGecSay++;
}

U0 ReBolge(I64 x, I64 y, I64 pay)
{
  if (x - pay < ReX0) ReX0 = x - pay;
  if (y - pay < ReY0) ReY0 = y - pay;
  if (x + pay > ReX1) ReX1 = x + pay;
  if (y + pay > ReY1) ReY1 = y + pay;
}

U0 ReBolgeSil()
{
  ReX0 = 9999;
  ReY0 = 9999;
  ReX1 = -9999;
  ReY1 = -9999;
}

// Ekrana çizileni resme alır: yalnız değişen bölge okunur.
U0 ReAl()
{
  I64 x, y;
  if (ReX0 < 0) ReX0 = 0;
  if (ReY0 < 0) ReY0 = 0;
  if (ReX1 >= RE_EN) ReX1 = RE_EN - 1;
  if (ReY1 >= RE_BOY) ReY1 = RE_BOY - 1;
  if (ReX1 < ReX0 || ReY1 < ReY0) return;
  ReSakla;
  for (y = ReY0; y <= ReY1; y++)
    for (x = ReX0; x <= ReX1; x++) ReAn[y * RE_EN + x] = GrPeek(RE_X + x, y);
  ReKucult;
  ReDegisti = TRUE;
  ReMesaj = NULL;
}

// Kalın çizgi: ucu kare fırça.
U0 ReCizgi(I64 x0, I64 y0, I64 x1, I64 y1, I64 renk)
{
  I64 i, n, dx = x1 - x0, dy = y1 - y0, k = ReKalin;
  n = dx < 0 ? -dx : dx;
  if (dy > n) n = dy;
  if (-dy > n) n = -dy;
  if (!n) n = 1;
  for (i = 0; i <= n; i++)
    GrRect(RE_X + x0 + dx * i / n - k / 2, y0 + dy * i / n - k / 2, k, k, renk);
}

U0 ReSekil(I64 x0, I64 y0, I64 x1, I64 y1)
{
  I64 i, t, dx = x1 - x0, dy = y1 - y0, r = 0;
  if (ReArac == 1) ReCizgi(x0, y0, x1, y1, ReRenk);
  else if (ReArac == 2) {
    ReCizgi(x0, y0, x1, y0, ReRenk);
    ReCizgi(x1, y0, x1, y1, ReRenk);
    ReCizgi(x1, y1, x0, y1, ReRenk);
    ReCizgi(x0, y1, x0, y0, ReRenk);
  } else if (ReArac == 3) {
    if (x1 < x0) { t = x0; x0 = x1; x1 = t; }
    if (y1 < y0) { t = y0; y0 = y1; y1 = t; }
    GrRect(RE_X + x0, y0, x1 - x0 + 1, y1 - y0 + 1, ReRenk);
  } else {
    r = ToI64(Round(Sqrt(ToF64(dx * dx + dy * dy))));
    // Bir nokta kaydırılmış çemberler aradaki boşlukları kapatır.
    for (i = 0; i < ReKalin; i++) {
      GrCircle(RE_X + x0, y0, r + i - ReKalin / 2, ReRenk);
      if (i)
        for (t = -1; t <= 1; t += 2) {
          GrCircle(RE_X + x0 + t, y0, r + i - ReKalin / 2 - 1, ReRenk);
          GrCircle(RE_X + x0, y0 + t, r + i - ReKalin / 2 - 1, ReRenk);
        }
    }
  }
  if (ReArac == 4) ReBolge(x0, y0, r + ReKalin + 2);
  else {
    ReBolge(x0, y0, ReKalin);
    ReBolge(x1, y1, ReKalin);
  }
}

// Araçlar ve renkler; resmin dışına taşan çizimi de örter.
U0 RePanel()
{
  I64 i;
  U8 *s;
  GrRect(0, 0, RE_X, 480, 8);
  GrRect(RE_X + RE_EN, 0, 640 - RE_X - RE_EN, 480, 8);
  GrRect(0, RE_BOY, 640, 480 - RE_BOY, 8);
  for (i = 0; i < 7; i++) {
    GrRect(3, 4 + i * 30, 74, 26, i == ReArac ? 14 : 7);
    GrPrint(5, 13 + i * 30, ReAd[i], 0);
  }
  s = StrPrint(ReMKalin, ReKalin);
  GrPrint(4, 222, s, 15);
  Free(s);
  GrRect(4, 240, 72, 40, 15);
  GrRect(40 - ReKalin / 2, 260 - ReKalin / 2, ReKalin, ReKalin, ReArac == 6 ? 7 : ReRenk);
  if (ReProfil) {
    GrPrint(4, 290, "Profil", 15);
    if (ReDegisti) GrPrint(56, 290, ReMYildiz, 15);
    GrRect(6, 304, 68, 68, 15);
    GrSprite(8, 306, 64, 64, ReKucuk, 0);
  } else {
    s = StrPrint(ReMResim, ReNo, ReDegisti ? ReMYildiz : ReMBos);
    GrPrint(4, 300, s, 15);
    Free(s);
  }
  for (i = 0; i < 16; i++) {
    GrRect(RE_PX + i * 35, RE_BOY + 4, 33, 28, i == ReRenk ? 15 : 0);
    GrRect(RE_PX + i * 35 + 3, RE_BOY + 7, 27, 22, i);
  }
  if (ReMesaj) GrPrint(RE_PX, 456, ReMesaj, 14);
  else GrPrint(RE_PX, 456, ReProfil ? ReY1P : ReY1Y, 15);
}

U8 *ReYol(I64 no)
{
  if (ReProfil) return StrPrint("/Home/Resim/Profil.BMP");
  return StrPrint("/Home/Resim/Resim%d.BMP", no);
}

U0 ReSayiYaz(U8 *b, I64 yer, I64 n)
{
  I64 i;
  for (i = 0; i < 4; i++) b[yer + i] = n >> (i * 8) & 255;
}

I64 ReSayiOku(U8 *b, I64 yer) { return b[yer] | b[yer + 1] << 8 | b[yer + 2] << 16 | b[yer + 3] << 24; }

// 4 bitlik BMP: başlık 54, palet 64 bayt; satırlar alttan üste. en 8'in katıdır.
Bool ReBmpYaz(U8 *yol, U8 *an, I64 en, I64 boyu)
{
  I64 i, x, y, yer = 118, boy = 118 + en / 2 * boyu;
  U8 *b = CAlloc(boy);
  b[0] = 'B';
  b[1] = 'M';
  ReSayiYaz(b, 2, boy);
  ReSayiYaz(b, 10, 118);
  ReSayiYaz(b, 14, 40);
  ReSayiYaz(b, 18, en);
  ReSayiYaz(b, 22, boyu);
  b[26] = 1;
  b[28] = 4;
  ReSayiYaz(b, 34, en / 2 * boyu);
  ReSayiYaz(b, 46, 16);
  for (i = 0; i < 16; i++) ReSayiYaz(b, 54 + i * 4, RePalet[i]);
  for (y = boyu - 1; y >= 0; y--) {
    i = y * en;
    for (x = 0; x < en; x += 2) b[yer++] = an[i + x] << 4 | an[i + x + 1];
  }
  Bool oldu = FileWrite(yol, b, boy) == boy;
  Free(b);
  return oldu;
}

U0 ReKaydet()
{
  if (!IsDir("/Home/Resim")) MkDir("/Home/Resim");
  Bool oldu = ReBmpYaz(ReYol(ReNo), ReAn, RE_EN, RE_BOY);
  if (ReProfil && oldu) oldu = ReBmpYaz("/Home/Profil.BMP", ReKucuk, 64, 64);
  if (oldu) {
    ReDegisti = FALSE;
    ReMesaj = ReProfil ? ReMProfil : ReMKayit;
  } else
    ReMesaj = ReMHata;
}

Bool ReYukle(I64 no)
{
  I64 i, x, y, yer = 118;
  U8 *yol = ReYol(no);
  if (!FileExists(yol)) return FALSE;
  U8 *b = FileRead(yol);
  if (FileSize(yol) != 118 + RE_EN / 2 * RE_BOY || b[0] != 'B' || b[1] != 'M' || ReSayiOku(b, 10) != 118
      || ReSayiOku(b, 18) != RE_EN || ReSayiOku(b, 22) != RE_BOY || b[28] != 4) {
    Free(b);
    ReMesaj = ReMBozuk;
    return FALSE;
  }
  ReSakla;
  for (y = RE_BOY - 1; y >= 0; y--) {
    i = y * RE_EN;
    for (x = 0; x < RE_EN; x += 2) {
      ReAn[i + x] = b[yer] >> 4;
      ReAn[i + x + 1] = b[yer] & 15;
      yer++;
    }
  }
  Free(b);
  ReNo = no;
  ReKucult;
  ReDegisti = FALSE;
  ReMesaj = ReMAcildi;
  return TRUE;
}

U0 ReSonraki()
{
  I64 i;
  ReMesaj = ReMYok;
  for (i = 1; i < 100; i++)
    if (ReYukle((ReNo + i - 1) % 99 + 1)) return;
}

U0 ReYeni()
{
  I64 i;
  ReSakla;
  MemSet(ReAn, 15, 232960);
  ReKucult;
  for (i = 1; !ReProfil && i < 99 && FileExists(ReYol(i)); i++);
  ReNo = i;
  ReDegisti = FALSE;
  ReMesaj = NULL;
}

U0 ReGeriAl()
{
  if (!ReGecSay) {
    ReMesaj = ReMGeriYok;
    return;
  }
  ReGecSay--;
  ReGecBas = (ReGecBas + 4) % 5;
  MemCpy(ReAn, ReGecmis + ReGecBas * 232960, 232960);
  ReKucult;
  ReDegisti = TRUE;
  ReMesaj = NULL;
}

U0 ReBaslat(Bool profil)
{
  I64 c, b, eski = 0, x, y, sx = 0, sy = 0, bx = 0, by = 0;
  Bool ciziyor = FALSE;
  ReProfil = profil;
  if (ReProfil) {
    RE_EN = 416;                 // kare tuval, sağdaki boşluğun ortasında
    RE_X = RE_PX + 72;
  }
  WinMax(1);
  WinArea(640, 480);
  MemSet(ReAn, 15, 232960);
  ReYeni;
  if (ReProfil && ReYukle(1)) ReMesaj = NULL;
  ReGecSay = 0;
  ReGoster;
  MsWheel;
  while (TRUE) {
    c = KeyScan;
    b = MsBtn & 1;
    x = MsX - RE_X;
    y = MsY;
    if (c && !ciziyor) {
      if (c == 'q' || c == 'Q' || c == 27) {
        if (!ReDegisti || ReCikSor) break;
        ReCikSor = TRUE;
        ReMesaj = ReMCik;
      } else {
        ReCikSor = FALSE;
        if (c == 'u' || c == 'U') ReGeriAl;
        if (c == 's' || c == 'S') ReKaydet;
        if (c == 'n' || c == 'N') ReYeni;
        if ((c == 'o' || c == 'O') && !ReProfil) ReSonraki;
        ReGoster;
      }
    }
    if (!ciziyor) {
      ReKalin += MsWheel;
      if (ReKalin < 1) ReKalin = 1;
      if (ReKalin > 32) ReKalin = 32;
    }
    if (b && !eski) {
      ReCikSor = FALSE;
      if (x >= 0 && x < RE_EN && y < RE_BOY) {
        ReBolgeSil;
        if (ReArac == 5) {
          GrFill(RE_X + x, y, ReRenk);
          // Panel ayrı renkte olsa da doldurma oraya taşmış olabilir; panel her karede yeniden çizilir.
          ReBolge(0, 0, 0);
          ReBolge(RE_EN - 1, RE_BOY - 1, 0);
          ReAl;
        } else {
          ciziyor = TRUE;
          sx = x;
          sy = y;
          bx = x;
          by = y;
        }
      } else if (MsX < RE_PX && y < 214) ReArac = y / 30 > 6 ? 6 : y / 30;
      else if (MsX >= RE_PX && y >= RE_BOY + 4 && y < RE_BOY + 32) ReRenk = (MsX - RE_PX) / 35 > 15 ? 15 : (MsX - RE_PX) / 35;
    }
    if (ciziyor) {
      if (!ReArac || ReArac == 6) {
        ReCizgi(sx, sy, x, y, ReArac ? 15 : ReRenk);
        ReBolge(sx, sy, ReKalin);
        ReBolge(x, y, ReKalin);
        sx = x;
        sy = y;
      } else {
        // Şekil bırakılana dek önizlemedir: her karede resim yenilenip üstüne çizilir.
        ReGoster;
        ReBolgeSil;
        ReSekil(bx, by, x, y);
      }
      if (!b) {
        ciziyor = FALSE;
        ReAl;
      }
    }
    eski = b;
    RePanel;
    GrFlip;
    Sleep(10);
  }
  GrCls;
}
