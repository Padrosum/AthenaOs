// Ağdan dosya paylaşımı. Kabukta:  paylas dosya   ya da   paylas klasör
// Aynı ağdaki telefon karekodu okutur; tarayıcısında dosyalar açılır, oradan dosya da gönderilir.
// PaYol'u çağıran verir (Adam.HC, Paylas). Esc: paylaşımı kapatır.

I64 PA_YAZI = 16, PA_ZEMIN = 17, PA_BASLIK = 18, PA_VURGU = 19, PA_CUBUK_YAZI = 21, PA_CUBUK = 22;
// Rakamların yedi çizgisi, her rakama bir bayt: üst, sol üst, sağ üst, orta, sol alt, sağ alt, alt
I64 PA_0_4 = 0x2E6D5D2477, PA_5_9 = 0x6F7F257B6B;

U0 PaRakam(I64 x, I64 y, I64 n, I64 renk)
{
  I64 c = PA_0_4 >> (n * 8);     // parantezsiz >> çarpmadan önce işlenir
  if (n > 4) c = PA_5_9 >> ((n - 5) * 8);
  if (c & 1) GrRect(x + 3, y, 14, 3, renk);
  if (c & 2) GrRect(x, y + 3, 3, 13, renk);
  if (c & 4) GrRect(x + 17, y + 3, 3, 13, renk);
  if (c & 8) GrRect(x + 3, y + 16, 14, 3, renk);
  if (c & 16) GrRect(x, y + 19, 3, 13, renk);
  if (c & 32) GrRect(x + 17, y + 19, 3, 13, renk);
  if (c & 64) GrRect(x + 3, y + 32, 14, 3, renk);
}

// Yazıyı ene göre böler; altındaki boş satırın yerini verir.
I64 PaYaz(I64 x, I64 y, I64 en, U8 *s, I64 renk)
{
  I64 i = 0, k, n, bosluk;
  U8 b[260];
  if (en > 120) en = 120;
  if (en < 8) en = 8;
  while (s[i] && y < WinH - 30) {
    k = 0;
    n = 0;
    bosluk = -1;
    while (s[i + k] && k < 250) {
      if ((s[i + k] & 0xC0) != 0x80) {
        if (n == en) break;
        n++;
      }
      if (s[i + k] == 32) bosluk = k;
      k++;
    }
    if (s[i + k] && bosluk > 0) k = bosluk;
    MemCpy(b, s + i, k);
    b[k] = 0;
    GrPrint(x, y, b, renk);
    y += 12;
    i += k;
    while (s[i] == 32) i++;
  }
  return y;
}

U0 PaCiz(U8 *hata)
{
  I64 w = WinW, h = WinH, n, i, j, olcek, qx, qy, y = 34, en = w / 8 - 4, durum = ShareGet(0);
  U8 *s, *t;
  GrRect(0, 0, w, h, PA_ZEMIN);
  GrRect(0, 0, w, 18, PA_CUBUK);
  GrPrint(8, 5, "Ağdan paylaşım", PA_CUBUK_YAZI);
  GrRect(0, h - 18, w, 18, PA_CUBUK);
  GrPrint(8, h - 13, "Esc: paylaşımı kapat", PA_CUBUK_YAZI);
  if (*hata) {
    PaYaz(16, y, en, hata, PA_VURGU);
    GrFlip;
    return;
  }
  if (durum == 0) {
    s = ShareStr(2);
    y = PaYaz(16, y, en, "Paylaşım kapandı.", PA_BASLIK);
    PaYaz(16, y + 6, en, s, PA_YAZI);
    Free(s);
    GrFlip;
    return;
  }
  n = ShareQr(-1, 0);
  if (n) {
    // Çevresinde dört noktalık açık kenar olmazsa telefon okuyamaz.
    olcek = (h - 52) / (n + 8);
    if (olcek > w / 2 / (n + 8)) olcek = w / 2 / (n + 8);
    if (olcek < 1) olcek = 1;
    qx = w - olcek * (n + 8) - 12;
    qy = 28;
    en = (qx - 28) / 8;
    GrRect(qx, qy, olcek * (n + 8), olcek * (n + 8), 15);
    for (j = 0; j < n; j++)
      for (i = 0; i < n; i++)
        if (ShareQr(i, j)) GrRect(qx + (i + 4) * olcek, qy + (j + 4) * olcek, olcek, olcek, 0);
  }
  s = ShareStr(3);
  t = StrPrint("Paylaşılan: %s", s);
  y = PaYaz(16, y, en, t, PA_YAZI) + 10;
  Free(t);
  Free(s);
  if (durum == 1)
    y = PaYaz(16, y, en, "Ağ adresi bekleniyor. Kablo takılı ya da Wi-Fi bağlı olmalı.", PA_VURGU);
  else {
    y = PaYaz(16, y, en, "Telefon aynı ağda olmalı. Karekodu okut ya da tarayıcıya yaz:", PA_YAZI) + 4;
    s = ShareStr(0);
    y = PaYaz(16, y, en, s, PA_BASLIK) + 10;
    Free(s);
    GrPrint(16, y, "Kod", PA_YAZI);
    y += 14;
    s = ShareStr(1);
    for (i = 0; i < 6 && s[i]; i++) PaRakam(16 + i * 28 + i / 3 * 10, y, s[i] - '0', PA_BASLIK);
    Free(s);
    y += 50;
  }
  t = StrPrint("İndirilen: %d   Gelen: %d", ShareGet(1), ShareGet(2));
  y = PaYaz(16, y, en, t, PA_YAZI) + 4;
  Free(t);
  s = ShareStr(2);
  y = PaYaz(16, y, en, s, PA_VURGU) + 10;
  Free(s);
  y = PaYaz(16, y, en, "Telefondan gelenler /Home/Gelen klasörüne konur.", PA_YAZI) + 4;
  if (!HomeDsk) y = PaYaz(16, y, en, "Kalıcı disk yok: gelen dosyalar kapanınca silinir.", PA_VURGU) + 4;
  PaYaz(16, y, en, "Bağlantı şifresizdir: yalnız güvendiğin ağda kullan.", PA_YAZI);
  GrFlip;
}

U0 PaCalis()
{
  U8 *hata = ShareOpen(PaYol);
  I64 tus = 0;
  WinMax(1);
  while ((tus & 0x1FFFFF) != 27) {
    PaCiz(hata);
    Sleep(100);
    tus = KeyScan;
  }
  if (!*hata) ShareClose;
}

PaCalis;
