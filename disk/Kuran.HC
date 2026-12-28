// Kur'an-ı Kerim ve Elmalılı Hamdi Yazır meali. Kabukta:  kuran   kuran yasin   kuran 2:255
// KuIlk'i çağıran verir (Adam.HC, Quran); boşsa sure listesi açılır.
// Listede yazmaya başlayınca sureye, ayete ya da mealde geçen söze gidilir.
// Okurken: Sol/Sağ önceki ve sonraki ayet, PgUp/PgDn sayfa, + - harf boyu, M görünüm, Esc liste

I64 KU_YAZI = 16, KU_ZEMIN = 17, KU_BASLIK = 18, KU_VURGU = 19, KU_CUBUK_YAZI = 21, KU_CUBUK = 22;
I64 KU_UST = 36, KU_ALT = 24;     // üst ve alt şeridin boyu
I64 KU_SATIR = 50;                // listede bir surenin boyu
I64 KU_COK = 100;                 // aramada gösterilen en çok ayet
U8 *KU_KAYIT = "/Home/Kuran.txt"; // kaldığın yer, harf boyu, görünüm

I64 ku_boy = 30, ku_gorunum;      // Arapça harf boyu; 0 Arapça ve meal, 1 Arapça, 2 meal
I64 ku_sure, ku_ayet = 1;         // okunan sure ve ayet; sure 0 ise hiç okunmadı
I64 ku_ust, ku_kay;               // görünen ilk öğe ve onun yukarıda kalan noktaları
I64 ku_kalan;                     // henüz kaydırılmamış nokta
Bool ku_okuma, ku_bitti, ku_kirli = TRUE;
I64 ku_sec, ku_ilk;               // listede seçilen (0 kaldığın yer, sonra sureler) ve görünen ilk satır
U8 ku_s[64];                      // aranan söz
I64 ku_sn, ku_yer;                // boyu; sözün gösterdiği sure ve ayet
I64 ku_bul[100], ku_bulunan;      // mealinde söz geçen ayetler
I64 ku_y[101], ku_satir;          // görünen sonuçların yeri ve sayısı

Bool KuDevam(I64 c) { return (c & 0xC0) == 0x80; }

I64 KuYaz(I64 x, I64 y, I64 en, I64 boy, U8 *s, I64 renk, I64 orta = 0) { return GrText(x, y, en, boy, s, renk, orta); }

// Tek satırlık Arapça yazının taban çizgisini `taban`a oturtur.
U0 KuArapca(I64 x, I64 taban, I64 en, I64 boy, U8 *s, I64 renk, I64 orta = 0)
{
  GrText(x, taban - boy * 198 / 100, en, boy, s, renk, orta);
}

// Ayet sonu gülü: içinde Arap rakamlarıyla n.
U8 *KuGul(I64 n)
{
  I64 i, bol = 100, k = 2;
  U8 *s = CAlloc(12);
  s[0] = 0xDB;
  s[1] = 0x9D;
  for (i = 0; i < 3; i++) {
    if (n >= bol || bol == 1) {
      s[k++] = 0xD9;
      s[k++] = 0xA0 + n / bol % 10;
    }
    bol /= 10;
  }
  return s;
}

// ---- Kaldığın yer

U0 KuSakla()
{
  U8 *s = StrPrint("%d %d %d %d\n", ku_sure, ku_ayet, ku_boy, ku_gorunum);
  FileWrite(KU_KAYIT, s, StrLen(s));
  Free(s);
}

U0 KuYukle()
{
  I64 i, k = 0, n[4];
  U8 *s;
  if (!FileExists(KU_KAYIT) || FileSize(KU_KAYIT) > 99) return;
  for (i = 0; i < 4; i++) n[i] = 0;
  s = FileRead(KU_KAYIT);
  for (i = 0; s[i] && k < 4; i++) {
    if (s[i] >= '0' && s[i] <= '9')
      n[k] = n[k] * 10 + s[i] - '0';
    else
      k++;
  }
  Free(s);
  if (n[1] < 1 || n[1] > QuranGet(1, n[0])) return;
  ku_sure = n[0];
  ku_ayet = n[1];
  if (n[2] >= 20 && n[2] <= 60) ku_boy = n[2];
  if (n[3] <= 2) ku_gorunum = n[3];
}

// ---- Okuma. Öğeler: 0 surenin başlığı, 1.. ayetler, en sonda sonraki sureye geçiş.

I64 KuEn()
{
  I64 en = WinW - 56, cok = 420 + ku_boy * 12;
  if (en > cok) en = cok;
  return en;
}

I64 KuAlan() { return WinH - KU_UST - KU_ALT; }

// Öğeyi çizer ve boyunu verir; renk vermezse yalnız ölçer.
I64 KuOge(I64 n, I64 y, Bool ciz)
{
  I64 en = KuEn, x = (WinW - en) / 2, bas = y, yazi = -1, baslik = -1, vurgu = -1, meal = ku_boy * 6 / 10;
  U8 *s, *t, *g;
  if (meal < 15) meal = 15;
  if (ciz) {
    yazi = KU_YAZI;
    baslik = KU_BASLIK;
    vurgu = KU_VURGU;
  }
  if (n == 0) {
    y += 14;
    if (ciz) {
      GrRect(x, y, en, 92, GrMix(KU_YAZI, 1));
      GrRect(x, y, en, 1, GrMix(KU_VURGU, 9));
      GrRect(x, y + 91, en, 1, GrMix(KU_VURGU, 9));
      s = QuranStr(1, ku_sure, 0);
      KuArapca(x, y + 46, en, 34, s, baslik, 1);
      Free(s);
      s = QuranStr(0, ku_sure, 0);
      if (QuranGet(2, ku_sure))
        t = StrPrint("%d. %s Suresi  ·  Medine  ·  %d ayet", ku_sure, s, QuranGet(1, ku_sure));
      else
        t = StrPrint("%d. %s Suresi  ·  Mekke  ·  %d ayet", ku_sure, s, QuranGet(1, ku_sure));
      KuYaz(x, y + 63, en, 14, t, yazi, 1);
      Free(t);
      Free(s);
    }
    y += 92;
    s = QuranStr(4, ku_sure, 0);
    if (*s && ku_gorunum != 2) y += KuYaz(x, y, en, ku_boy, s, vurgu, 1);
    Free(s);
    return y + 10 - bas;
  }
  if (n > QuranGet(1, ku_sure)) {
    if (ku_sure < 114) {
      s = QuranStr(0, ku_sure + 1, 0);
      t = StrPrint("Sonraki sure: %s  ›", s);
      Free(s);
    } else
      t = StrPrint("Hatim tamam. Baştan başla: Fâtiha  ›");
    y += 22;
    y += KuYaz(x, y, en, 17, t, baslik, 1) + 14;
    if (ciz) yazi = GrMix(KU_YAZI, 10);
    y += KuYaz(x, y, en, 12, "Arapça metin: Tanzil Project, tanzil.net  ·  Meal: Elmalılı M. Hamdi Yazır", yazi, 1) + 14;
    Free(t);
    return y - bas;
  }
  if (ku_gorunum != 2) {
    s = QuranStr(2, ku_sure, n);
    g = KuGul(n);
    t = StrPrint("%s %s", s, g);
    y += KuYaz(x, y, en, ku_boy, t, yazi);
    Free(t);
    Free(g);
    Free(s);
  } else
    y += 10;
  if (ku_gorunum != 1) {
    s = StrPrint("%d", n);
    KuYaz(x, y, 40, meal, s, vurgu);
    Free(s);
    s = QuranStr(3, ku_sure, n);
    y += KuYaz(x + meal * 2, y, en - meal * 2, meal, s, yazi) + 12;
    Free(s);
  } else
    y += 4;
  if (ciz) GrRect(x, y, en, 1, GrMix(KU_YAZI, 2));
  return y + 1 - bas;
}

I64 KuSon() { return QuranGet(1, ku_sure) + 1; }

// Kaydırılan yeri öğelere böler; surenin iki ucunda durur.
U0 KuDuzelt()
{
  I64 h, i, toplam, son = KuSon;
  while (ku_kay < 0 && ku_ust > 0) {
    ku_ust--;
    ku_kay += KuOge(ku_ust, 0, FALSE);
  }
  if (ku_kay < 0) {
    ku_kay = 0;
    ku_kalan = 0;
  }
  h = KuOge(ku_ust, 0, FALSE);
  while (ku_kay >= h && ku_ust < son) {
    ku_kay -= h;
    ku_ust++;
    h = KuOge(ku_ust, 0, FALSE);
  }
  // Altta boşluk kalmasın.
  toplam = h - ku_kay;
  i = ku_ust + 1;
  while (toplam < KuAlan && i <= son) {
    toplam += KuOge(i, 0, FALSE);
    i++;
  }
  if (toplam < KuAlan) {
    ku_kay -= KuAlan - toplam;
    ku_kalan = 0;
    while (ku_kay < 0 && ku_ust > 0) {
      ku_ust--;
      ku_kay += KuOge(ku_ust, 0, FALSE);
    }
    if (ku_kay < 0) ku_kay = 0;
  }
}

// Okunan ayet: üst kenarı görünen ilk ayet; uzun ayet ekranı dolduruyorsa o ayet.
U0 KuNerede()
{
  I64 n = ku_ust, eski = ku_ayet;
  if (ku_kay > 24 && KuOge(ku_ust, 0, FALSE) - ku_kay < KuAlan / 2) n++;
  if (n < 1) n = 1;
  if (n > QuranGet(1, ku_sure)) n = QuranGet(1, ku_sure);
  ku_ayet = n;
  if (n != eski) KuSakla;
}

U0 KuGit(I64 sure, I64 ayet)
{
  ku_sure = sure;
  ku_ust = ayet;
  if (ayet == 1) ku_ust = 0;      // ilk ayete surenin başlığıyla gidilir
  ku_kay = 0;
  ku_kalan = 0;
  ku_ayet = ayet;
  ku_okuma = TRUE;
  ku_kirli = TRUE;
  KuDuzelt;
  KuSakla;
}

U0 KuKomsuSure(I64 fark)
{
  I64 s = ku_sure + fark;
  if (s > 114) s = 1;
  if (s < 1) s = 114;
  KuGit(s, 1);
}

U0 KuAyetGit(I64 fark)
{
  I64 n = ku_ayet + fark;
  if (n < 1) {
    if (ku_ust > 0 || ku_kay > 0 || ku_sure == 1)
      KuGit(ku_sure, 1);
    else
      KuGit(ku_sure - 1, QuranGet(1, ku_sure - 1));
    return;
  }
  if (n > QuranGet(1, ku_sure)) {
    KuKomsuSure(1);
    return;
  }
  KuGit(ku_sure, n);
  ku_ayet = n;                    // surenin sonunda ayet en üste çıkamaz; sayaç yine ilerler
}

U0 KuBoyla(I64 fark)
{
  I64 ayet = ku_ayet;
  ku_boy += fark;
  if (ku_boy < 20) ku_boy = 20;
  if (ku_boy > 60) ku_boy = 60;
  KuGit(ku_sure, ayet);
}

U0 KuSerit(U8 *alt)
{
  I64 w = WinW, h = WinH;
  GrRect(0, 0, w, KU_UST, KU_CUBUK);
  GrRect(0, h - KU_ALT, w, KU_ALT, KU_CUBUK);
  KuYaz(12, h - KU_ALT + 3, w - 24, 13, alt, KU_CUBUK_YAZI);
}

U0 KuOkumaCiz()
{
  I64 i = ku_ust, y = KU_UST - ku_kay, w = WinW, h = WinH, son = KuSon, n = QuranGet(1, ku_sure);
  U8 *s, *t;
  GrRect(0, 0, w, h, KU_ZEMIN);
  while (y < h - KU_ALT && i <= son) {
    y += KuOge(i, y, TRUE);
    i++;
  }
  if (!HomeDsk)
    KuSerit("Kalıcı disk yok: kaldığın yer kapanınca unutulur");
  else
    KuSerit("Sol Sağ: ayet  ·  PgUp PgDn: sayfa  ·  + −: harf boyu  ·  M: görünüm  ·  Esc: sureler");
  s = QuranStr(0, ku_sure, 0);
  t = StrPrint("‹  %s", s);
  KuYaz(12, 6, w / 2, 18, t, KU_CUBUK_YAZI);
  Free(t);
  Free(s);
  t = StrPrint("%d / %d", ku_ayet, n);
  KuYaz(0, 9, w, 14, t, KU_CUBUK_YAZI, 1);
  Free(t);
  s = QuranStr(1, ku_sure, 0);
  KuArapca(w / 2, 24, w / 2 - 14, 20, s, KU_CUBUK_YAZI);
  Free(s);
  GrRect(0, KU_UST - 2, w * ku_ayet / n, 2, KU_VURGU);
  GrFlip;
}

U0 KuOkumaTus(I64 kod)
{
  I64 sayfa = KuAlan - ku_boy * 2;
  switch (kod) {
    case 27:
      ku_okuma = FALSE;
      ku_sec = ku_sure;
      return;
    case 0x1F0048: ku_kalan -= 56; return;
    case 0x1F0050: ku_kalan += 56; return;
    case 0x1F0049: ku_kalan -= sayfa; return;
    case 0x1F0051: ku_kalan += sayfa; return;
    case 32: ku_kalan += sayfa; return;
    case 0x1F004B: KuAyetGit(-1); return;
    case 0x1F004D: KuAyetGit(1); return;
    case 0x1F0047: KuGit(ku_sure, 1); return;
    case 0x1F004F: KuGit(ku_sure, QuranGet(1, ku_sure)); return;
    case 43: KuBoyla(2); return;     // + = -
    case 61: KuBoyla(2); return;
    case 45: KuBoyla(-2); return;
    case 10: if (ku_ust + 1 >= KuSon || ku_ayet == QuranGet(1, ku_sure)) KuKomsuSure(1); return;
  }
  if (kod == 'm' || kod == 'M') {
    ku_gorunum = (ku_gorunum + 1) % 3;
    KuGit(ku_sure, ku_ayet);
  }
}

U0 KuOkumaTikla(I64 x, I64 y)
{
  I64 i = ku_ust, alt = KU_UST - ku_kay;
  if (y < KU_UST) {
    if (x < WinW / 3) KuOkumaTus(27);
    return;
  }
  while (i <= KuSon && alt <= y) {
    alt += KuOge(i, 0, FALSE);
    i++;
  }
  if (alt > y && i - 1 == KuSon && y < WinH - KU_ALT) KuKomsuSure(1);
}

// ---- Sure listesi ve arama

I64 KuSutun()
{
  I64 n = WinW / 310;
  if (n < 1) n = 1;
  return n;
}

// Kaldığın yer kartı listenin üstündedir.
I64 KuKart() { if (ku_sure) return 54; return 0; }
I64 KuListeSigan() { return (WinH - KU_UST - KU_ALT - 8 - KuKart) / KU_SATIR; }

U0 KuAra()
{
  I64 yer = 0;
  ku_yer = 0;
  ku_bulunan = 0;
  ku_sec = 0;
  ku_ilk = 0;
  if (!ku_sn) {
    if (!ku_sure) ku_sec = 1;
    return;
  }
  ku_yer = QuranPlace(ku_s);
  if (ku_sn < 3) return;
  while (ku_bulunan < KU_COK && (yer = QuranFind(ku_s, yer))) ku_bul[ku_bulunan++] = yer;
}

// Arama sonuçlarının sayısı: sözün gösterdiği yer ve mealler.
I64 KuSonuc() { return ku_bulunan + (ku_yer != 0); }

I64 KuSonucYer(I64 n)
{
  if (ku_yer) {
    if (!n) return ku_yer;
    n--;
  }
  return ku_bul[n];
}

U0 KuSec()
{
  I64 yer;
  if (ku_sn) {
    if (ku_sec >= KuSonuc) return;
    yer = KuSonucYer(ku_sec);
    ku_sn = 0;
    ku_s[0] = 0;
    KuGit(yer / 1000, yer % 1000);
    return;
  }
  if (ku_sec)
    KuGit(ku_sec, 1);
  else if (ku_sure)
    KuGit(ku_sure, ku_ayet);
}

U0 KuSonucCiz()
{
  I64 i, h, y = KU_UST + 8, w = WinW, alt = WinH - KU_ALT, yer, renk;
  U8 *s, *t;
  if (!KuSonuc) {
    if (ku_sn < 3)
      KuYaz(0, y + 40, w, 16, "Mealde aramak için en az üç harf yaz.", KU_YAZI, 1);
    else
      KuYaz(0, y + 40, w, 16, "Bulunamadı. Meal 1935 Türkçesiyledir: ör. \"iman\" yerine \"iyman\" da dene.", KU_YAZI, 1);
    return;
  }
  if (ku_sec < ku_ilk) ku_ilk = ku_sec;
  ku_satir = 0;
  for (i = ku_ilk; i < KuSonuc && y < alt; i++) {
    yer = KuSonucYer(i);
    s = QuranStr(0, yer / 1000, 0);
    if (ku_yer && !i)
      t = StrPrint("%s Suresi, %d. ayete git", s, yer % 1000);
    else
      t = StrPrint("%s %d:%d", s, yer / 1000, yer % 1000);
    Free(s);
    s = QuranStr(3, yer / 1000, yer % 1000);
    h = 30 + KuYaz(24, 0, w - 48, 15, s, -1);
    if (i == ku_sec) {
      GrRect(8, y, w - 16, h, GrMix(KU_YAZI, 1));
      GrRect(8, y, 3, h, KU_VURGU);
    }
    renk = KU_BASLIK;
    KuYaz(24, y + 5, w - 48, 14, t, renk);
    KuYaz(24, y + 24, w - 48, 15, s, KU_YAZI);
    Free(s);
    Free(t);
    ku_y[ku_satir++] = y;
    y += h;
    // Seçilen tam görünmüyorsa liste bir sonraki çizimde kayar.
    if (i == ku_sec && y > alt && ku_ilk < ku_sec) {
      ku_ilk++;
      ku_kirli = TRUE;
    }
  }
  ku_y[ku_satir] = y;
}

U0 KuListeCiz()
{
  I64 i, n, x, y, w = WinW, h = WinH, sutun = KuSutun, en = (w - 16) / sutun, ust = KU_UST + 6 + KuKart, sigan = KuListeSigan, satir;
  U8 *s, *t;
  GrRect(0, 0, w, h, KU_ZEMIN);
  if (ku_sn)
    KuSonucCiz;
  else {
    if (ku_sure) {
      if (!ku_sec) {
        GrRect(8, KU_UST + 8, w - 16, 44, GrMix(KU_YAZI, 1));
        GrRect(8, KU_UST + 8, 3, 44, KU_VURGU);
      }
      KuYaz(24, KU_UST + 11, w, 12, "Kaldığın yer", KU_VURGU);
      s = QuranStr(0, ku_sure, 0);
      t = StrPrint("%s Suresi, %d. ayet", s, ku_ayet);
      KuYaz(24, KU_UST + 27, w, 17, t, KU_BASLIK);
      Free(t);
      Free(s);
      GrRect(8, KU_UST + 55, w - 16, 1, GrMix(KU_YAZI, 3));
    }
    satir = (ku_sec - 1) / sutun;
    if (ku_sec) {
      if (satir < ku_ilk) ku_ilk = satir;
      if (satir >= ku_ilk + sigan) ku_ilk = satir - sigan + 1;
    }
    i = (114 + sutun - 1) / sutun - sigan;
    if (ku_ilk > i) ku_ilk = i;
    if (ku_ilk < 0) ku_ilk = 0;
    for (i = 0; i < sigan * sutun; i++) {
      n = ku_ilk * sutun + i + 1;
      if (n <= 114) {
        x = 8 + i % sutun * en;
        y = ust + i / sutun * KU_SATIR;
        if (n == ku_sec) {
          GrRect(x, y + 1, en - 4, KU_SATIR - 2, GrMix(KU_YAZI, 1));
          GrRect(x, y + 1, 3, KU_SATIR - 2, KU_VURGU);
        }
        s = KuGul(n);
        KuArapca(x + 6, y + 31, 44, 27, s, KU_VURGU, 1);
        Free(s);
        s = QuranStr(0, n, 0);
        t = StrPrint("%d. %s", n, s);
        KuYaz(x + 56, y + 6, en - 60, 17, t, KU_YAZI);
        Free(t);
        Free(s);
        if (QuranGet(2, n))
          t = StrPrint("Medine  ·  %d ayet", QuranGet(1, n));
        else
          t = StrPrint("Mekke  ·  %d ayet", QuranGet(1, n));
        KuYaz(x + 56, y + 28, en - 60, 12, t, GrMix(KU_YAZI, 11));
        Free(t);
        s = QuranStr(1, n, 0);
        KuArapca(x + 56, y + 31, en - 74, 22, s, KU_BASLIK);
        Free(s);
      }
    }
  }
  if (ku_sn)
    KuSerit("Yukarı Aşağı: seç  ·  Enter: git  ·  Esc: sureler");
  else
    KuSerit("Oklar ve Enter: aç  ·  Aramak için yaz: sure adı, 2:255 ya da mealde geçen söz  ·  Esc: kapat");
  if (ku_sn) {
    t = StrPrint("Ara: %s_", ku_s);
    KuYaz(12, 6, w * 2 / 3, 18, t, KU_CUBUK_YAZI);
    Free(t);
    if (ku_bulunan >= KU_COK)
      t = StrPrint("ilk %d ayet", KU_COK);
    else if (ku_yer && !ku_bulunan)
      t = StrPrint("");
    else
      t = StrPrint("%d ayet", ku_bulunan);
    KuYaz(w - 100, 9, 90, 14, t, KU_CUBUK_YAZI);
    Free(t);
  } else {
    KuYaz(12, 6, w / 2, 18, "Kur'an-ı Kerim", KU_CUBUK_YAZI);
    KuArapca(w / 2, 24, w / 2 - 14, 20, "ٱلْقُرْآنُ ٱلْكَرِيمُ", KU_CUBUK_YAZI);
  }
  GrFlip;
}

U0 KuSecim(I64 n)
{
  I64 ilk = 1, son = 114;
  if (ku_sure) ilk = 0;
  if (ku_sn) {
    ilk = 0;
    son = KuSonuc - 1;
  }
  if (n > son) n = son;
  if (n < ilk) n = ilk;
  ku_sec = n;
}

U0 KuListeTus(I64 kod)
{
  I64 adim = 1;
  if (kod == 27) {
    if (ku_sn) {
      ku_sn = 0;
      ku_s[0] = 0;
      KuAra;
    } else
      ku_bitti = TRUE;
    return;
  }
  if (!ku_sn) adim = KuSutun;
  switch (kod) {
    case 10: KuSec; return;
    case 0x1F0048:
      if (!ku_sn && ku_sec <= adim) KuSecim(0);
      else KuSecim(ku_sec - adim);
      return;
    case 0x1F0050:
      if (!ku_sn && !ku_sec) KuSecim(1);
      else KuSecim(ku_sec + adim);
      return;
    case 0x1F004B: KuSecim(ku_sec - 1); return;
    case 0x1F004D: KuSecim(ku_sec + 1); return;
    case 0x1F0049: KuSecim(ku_sec - adim * 7); return;
    case 0x1F0051: KuSecim(ku_sec + adim * 7); return;
    case 0x1F0047: KuSecim(0); return;
    case 0x1F004F: KuSecim(999); return;
    case 8:
      if (!ku_sn) return;
      ku_sn--;
      while (ku_sn && KuDevam(ku_s[ku_sn])) ku_sn--;
      ku_s[ku_sn] = 0;
      KuAra;
      return;
  }
  if (kod < 32 || kod >= 0x800 || ku_sn > 56 || !ku_sn && kod == 32) return;
  if (kod < 0x80)
    ku_s[ku_sn++] = kod;
  else {
    ku_s[ku_sn++] = 0xC0 | kod >> 6;
    ku_s[ku_sn++] = 0x80 | kod & 0x3F;
  }
  ku_s[ku_sn] = 0;
  KuAra;
}

U0 KuListeTikla(I64 x, I64 y)
{
  I64 i, n, sutun = KuSutun, ust = KU_UST + 6 + KuKart;
  if (y < KU_UST || y >= WinH - KU_ALT) return;
  if (ku_sn) {
    for (i = 0; i < ku_satir; i++)
      if (y >= ku_y[i] && y < ku_y[i + 1]) {
        ku_sec = ku_ilk + i;
        KuSec;
        return;
      }
    return;
  }
  if (y < ust) {
    ku_sec = 0;
    KuSec;
    return;
  }
  i = (x - 8) / ((WinW - 16) / sutun);
  if (i >= sutun || (y - ust) / KU_SATIR >= KuListeSigan) return;
  n = (ku_ilk + (y - ust) / KU_SATIR) * sutun + i + 1;
  if (n > 114) return;
  ku_sec = n;
  KuSec;
}

U0 KuTeker(I64 t)
{
  if (ku_okuma)
    ku_kalan += t * 80;
  else if (ku_sn)
    KuSecim(ku_sec + t);
  else {
    // Seçim görünen satırların dışında kalmasın diye onunla birlikte kayar.
    if (!ku_sec) ku_sec = 1;
    KuSecim(ku_sec + t * KuSutun);
  }
}

U0 KuCalis()
{
  I64 tus, basili = MsBtn, onceki, t, w = 0, h = 0, yer;
  WinMax(1);
  MsWheel;
  if (!QuranGet(0, 0)) {
    "Kur'an metni açılamadı: bellek yetmiyor.\n";
    KeyGet;
    return;
  }
  KuYukle;
  KuAra;
  if (*KuIlk) {
    yer = QuranPlace(KuIlk);
    if (yer)
      KuGit(yer / 1000, yer % 1000);
    else {
      // Yer değilse mealde aranır.
      while (ku_sn < 56 && KuIlk[ku_sn]) {
        ku_s[ku_sn] = KuIlk[ku_sn];
        ku_sn++;
      }
      while (ku_sn && KuIlk[ku_sn] && KuDevam(KuIlk[ku_sn])) ku_sn--;
      ku_s[ku_sn] = 0;
      KuAra;
    }
  }
  while (!ku_bitti) {
    while (!ku_bitti && (tus = KeyScan)) {
      if (ku_okuma)
        KuOkumaTus(tus & 0x1FFFFF);
      else
        KuListeTus(tus & 0x1FFFFF);
      ku_kirli = TRUE;
    }
    onceki = basili;
    basili = MsBtn;
    if (basili & 1 && !(onceki & 1)) {
      if (ku_okuma)
        KuOkumaTikla(MsX, MsY);
      else
        KuListeTikla(MsX, MsY);
      ku_kirli = TRUE;
    }
    t = MsWheel;
    if (t) {
      KuTeker(t);
      ku_kirli = TRUE;
    }
    if (w != WinW || h != WinH) {
      if (ku_okuma) KuGit(ku_sure, ku_ayet);
      w = WinW;
      h = WinH;
      ku_kirli = TRUE;
    }
    if (ku_okuma && ku_kalan) {
      t = ku_kalan / 4;           // yaklaştıkça yavaşlar
      if (!t) t = ku_kalan;
      ku_kalan -= t;
      ku_kay += t;
      KuDuzelt;
      KuNerede;
      ku_kirli = TRUE;
    }
    if (ku_kirli) {
      ku_kirli = FALSE;
      if (ku_okuma)
        KuOkumaCiz;
      else
        KuListeCiz;
    }
    Sleep(16);
  }
}

KuCalis;
