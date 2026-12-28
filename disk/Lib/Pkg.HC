// HolyPKG: paket yöneticisi. Kabukta:  pkg kur yasam   (bu dosya o zaman yüklenir)
// Liste ve dosyalar https ile iner, her dosyanın SHA-256 özeti listedekiyle karşılaştırılır.
// Kurulum hiçbir paket kodunu çalıştırmaz.

U8 *PkAdres = "https://raw.githubusercontent.com/Padrosum/HolyPKG/main/";
I64 PkBoy = 0;  // PkIndir'in son indirdiği bayt

I64 PK_LISTE_BOY = 1048576;
I64 PK_DOSYA_BOY = 262144;
I64 PK_COK = 32;  // yerel dizilerin boyu da budur

// Satırın sekmeyle ayrılmış `no`'uncu alanı; yoksa "".
U8 *PkAlan(U8 *s, I64 i, I64 no)
{
  while (no > 0 && s[i] && s[i] != '\n') {
    if (s[i] == '\t') no--;
    i++;
  }
  I64 n = 0, k;
  if (!no)
    while (s[i + n] && s[i + n] != '\n' && s[i + n] != '\t') n++;
  U8 *y = MAlloc(n + 1);
  for (k = 0; k < n; k++) y[k] = s[i + k];
  y[n] = 0;
  return y;
}

// Sonraki satırın başı; metin bittiyse -1.
I64 PkSonra(U8 *s, I64 i)
{
  while (s[i] && s[i] != '\n') i++;
  if (!s[i] || !s[i + 1]) return -1;
  return i + 1;
}

// Paketin satırının yeri; yoksa -1.
I64 PkBul(U8 *liste, U8 *ad)
{
  I64 i = 0;
  while (i >= 0) {
    if (liste[i] == 'P' && !StrCmp(PkAlan(liste, i, 1), ad)) return i;
    i = PkSonra(liste, i);
  }
  return -1;
}

// Paket adı: küçük harf, rakam ve tire.
Bool PkAdMi(U8 *s)
{
  I64 i;
  for (i = 0; s[i]; i++)
    if (!(s[i] >= 'a' && s[i] <= 'z' || s[i] >= '0' && s[i] <= '9' || s[i] == '-' && i)) return FALSE;
  return i > 0 && i <= 24;
}

// Arkheos betiği mi?
Bool PkBetikMi(U8 *s)
{
  I64 n = StrLen(s);
  return n > 9 && !StrCmp(s + (n - 9), ".motorice");
}

// Dosya adı: klasörsüz, .HC .motorice .DD ya da .TXT. Klasör dışına yazılmasını önler.
Bool PkDosyaMi(U8 *s)
{
  I64 i, n = StrLen(s);
  if (n < 4 || n > 40 || s[0] == '.') return FALSE;
  for (i = 0; i < n; i++)
    if (!(s[i] >= 'a' && s[i] <= 'z' || s[i] >= 'A' && s[i] <= 'Z' || s[i] >= '0' && s[i] <= '9'
          || s[i] == '-' || s[i] == '_' || s[i] == '.')) return FALSE;
  U8 *u = s + (n - 3);
  if (!StrCmp(u, ".HC") || !StrCmp(u, ".DD")) return TRUE;
  return n > 4 && !StrCmp(s + (n - 4), ".TXT") || PkBetikMi(s);
}

U8 *PkIndir(U8 *yol, I64 encok)
{
  U8 *s = NULL;
  I64 h = HttpOpen(StrPrint("%s%s", PkAdres, yol), "", "");
  if (h < 0) {
    "En çok 8 istek açık olabilir; birinin bitmesini bekle.\n";
    return NULL;
  }
  while (!HttpState(h) && HttpGot(h) <= encok) Sleep(10);
  if (!HttpState(h) || HttpLen(h) > encok)
    "Dosya beklenenden büyük: %s\n", yol;
  else if (HttpState(h) < 0)
    "İndirilemedi: %s\n", HttpErr(h);
  else if (HttpStatus(h) != 200)
    "Sunucu %d yanıtını verdi: %s\n", HttpStatus(h), yol;
  else {
    PkBoy = HttpLen(h);
    s = HttpBody(h);
  }
  HttpClose(h);
  return s;
}

U8 *PkListe()
{
  U8 *s = PkIndir("liste.txt", PK_LISTE_BOY);
  if (!s) return NULL;
  if (StrCmp(PkAlan(s, 0, 0), "HolyPKG") || StrCmp(PkAlan(s, 0, 1), "1")) {
    "Paket listesi tanınmadı; KatharsisOS'un yeni sürümü gerekebilir.\n";
    return NULL;
  }
  return s;
}

U8 *PkYol(U8 *ad, U8 *dosya) { return StrPrint("/Home/Paket/%s/%s", ad, dosya); }

// Kurulu paketin kaydı: listedeki P ve D satırları. Kurulu değilse NULL.
U8 *PkKayit(U8 *ad)
{
  if (!PkAdMi(ad) || !FileExists(PkYol(ad, "paket.txt"))) return NULL;
  return FileRead(PkYol(ad, "paket.txt"));
}

// Listeden paketin kendi satırlarını ayırır.
U8 *PkBolum(U8 *liste, I64 bas)
{
  I64 k, son = PkSonra(liste, bas);
  while (son >= 0 && liste[son] == 'D') son = PkSonra(liste, son);
  if (son < 0) son = StrLen(liste);
  U8 *y = MAlloc(son - bas + 1);
  for (k = 0; k < son - bas; k++) y[k] = liste[bas + k];
  y[son - bas] = 0;
  return y;
}

Bool PkDosyasiMi(U8 *kayit, U8 *dosya)
{
  I64 i = PkSonra(kayit, 0);
  while (i >= 0) {
    if (kayit[i] == 'D' && !StrCmp(PkAlan(kayit, i, 1), dosya)) return TRUE;
    i = PkSonra(kayit, i);
  }
  return FALSE;
}

Bool PkSor(U8 *soru)
{
  "%s (e/h) ", soru;
  I64 c = KeyGet;
  Bool evet = c == 'e' || c == 'E';
  if (evet) "evet\n";
  else "hayır\n";
  return evet;
}

// Önce bütün dosyaları indirip denetler, sonra yazar: yarım inen paket kurulmaz.
Bool PkYukle(U8 *liste, U8 *ad)
{
  U8 *veri[32];
  I64 boy[32];
  I64 i, n = 0, k;
  U8 *kayit = PkBolum(liste, PkBul(liste, ad));
  U8 *surum = PkAlan(kayit, 0, 2);
  i = PkSonra(kayit, 0);
  while (i >= 0) {
    U8 *dosya = PkAlan(kayit, i, 1);
    if (n >= PK_COK || !PkDosyaMi(dosya)) {
      "Listede geçersiz dosya: %s\n", dosya;
      return FALSE;
    }
    veri[n] = PkIndir(StrPrint("paketler/%s/%s/%s", ad, surum, dosya), PK_DOSYA_BOY);
    if (!veri[n]) return FALSE;
    boy[n] = PkBoy;
    if (StrCmp(Sha256(veri[n], boy[n]), PkAlan(kayit, i, 3))) {
      "Özeti uymuyor, kurulmadı: %s/%s\n", ad, dosya;
      return FALSE;
    }
    n++;
    i = PkSonra(kayit, i);
  }
  if (!n) {
    "Pakette dosya yok: %s\n", ad;
    return FALSE;
  }
  if (!IsDir("/Home/Paket")) MkDir("/Home/Paket");
  if (!IsDir(StrPrint("/Home/Paket/%s", ad))) MkDir(StrPrint("/Home/Paket/%s", ad));
  U8 *eski = PkKayit(ad);
  k = 0;
  i = PkSonra(kayit, 0);
  while (i >= 0) {
    U8 *yol = PkYol(ad, PkAlan(kayit, i, 1));
    if (FileWrite(yol, veri[k], boy[k]) < 0) {
      "Yazılamadı: %s\n", yol;
      return FALSE;
    }
    Free(veri[k]);
    k++;
    i = PkSonra(kayit, i);
  }
  // Yeni sürümde olmayan eski dosyalar gider; kullanıcının eklediklerine dokunulmaz.
  if (eski) {
    i = PkSonra(eski, 0);
    while (i >= 0) {
      U8 *d = PkAlan(eski, i, 1);
      if (PkDosyaMi(d) && !PkDosyasiMi(kayit, d)) Del(PkYol(ad, d));
      i = PkSonra(eski, i);
    }
  }
  if (FileWrite(PkYol(ad, "paket.txt"), kayit, StrLen(kayit)) < 0) {
    "Yazılamadı: %s\n", PkYol(ad, "paket.txt");
    return FALSE;
  }
  "Kuruldu: %s %s\n", ad, surum;
  return TRUE;
}

// Paketi ve kurulu olmayan gereklerini sıraya ekler; yeni sayıyı, olmazsa -1 döndürür.
I64 PkSira(U8 *liste, U8 *ad, U8 **sira, I64 n)
{
  I64 i, a = 0, b;
  for (i = 0; i < n; i++)
    if (!StrCmp(sira[i], ad)) return n;
  I64 yer = PkBul(liste, ad);
  if (!PkAdMi(ad) || yer < 0) {
    "Listede yok: %s\n", ad;
    return -1;
  }
  if (n >= PK_COK) {
    "Çok fazla gerekli paket.\n";
    return -1;
  }
  sira[n++] = StrNew(ad);
  U8 *gerek = PkAlan(liste, yer, 7);
  while (gerek[a]) {
    b = a;
    while (gerek[b] && gerek[b] != ',') b++;
    Bool son = !gerek[b];
    gerek[b] = 0;
    if (!PkKayit(gerek + a)) {
      n = PkSira(liste, gerek + a, sira, n);
      if (n < 0) return -1;
    }
    if (son) break;
    a = b + 1;
  }
  return n;
}

U0 PkGoster(U8 *liste, U8 *ad)
{
  I64 i = PkBul(liste, ad);
  "$FG,19$%s$FG$ %s  %s, %s\n", ad, PkAlan(liste, i, 2), PkAlan(liste, i, 3), PkAlan(liste, i, 4);
  "  %s\n", PkAlan(liste, i, 5);
  i = PkSonra(liste, i);
  while (i >= 0 && liste[i] == 'D') {
    "  %s (%s bayt)\n", PkAlan(liste, i, 1), PkAlan(liste, i, 2);
    i = PkSonra(liste, i);
  }
}

U0 PkKur(U8 *ad)
{
  U8 *sira[32];
  I64 i, n;
  U8 *liste = PkListe;
  if (!liste) return;
  n = PkSira(liste, ad, sira, 0);
  if (n < 0) return;
  U8 *eski = PkKayit(ad);
  if (eski && !StrCmp(PkAlan(eski, 0, 2), PkAlan(liste, PkBul(liste, ad), 2)))
    "Bu sürüm zaten kurulu; yeniden kurulacak.\n";
  for (i = 0; i < n; i++) PkGoster(liste, sira[i]);
  "Paketler dosyalarını okuyabilir ve internete bağlanabilir.\n";
  if (!PkSor("Kurulsun mu?")) return;
  for (i = n - 1; i >= 0; i--)
    if (!PkYukle(liste, sira[i])) return;
  "Açmak için:  pkg ac %s\n", ad;
}

// Kurulu paketlerin adlarını diziye koyar.
I64 PkKurulular(U8 **ad, I64 encok)
{
  I64 i = 0, n = 0;
  if (!IsDir("/Home/Paket")) return 0;
  U8 *s = Dir("/Home/Paket");
  while (s && s[0] && i >= 0 && n < encok) {
    U8 *a = PkAlan(s, i, 0);
    if (PkKayit(a)) ad[n++] = a;
    i = PkSonra(s, i);
  }
  return n;
}

U0 PkGuncelle()
{
  U8 *ad[256];
  U8 *sira[32];
  I64 i, yer, once, say = 0, n = PkKurulular(ad, 256);
  U8 *liste;
  if (!n) {
    "Kurulu paket yok.\n";
    return;
  }
  liste = PkListe;
  if (!liste) return;
  for (i = 0; i < n; i++) {
    U8 *eski = PkAlan(PkKayit(ad[i]), 0, 2);
    yer = PkBul(liste, ad[i]);
    if (yer < 0) {
      "%s artık listede yok, olduğu gibi kalıyor.\n", ad[i];
    } else if (StrCmp(eski, PkAlan(liste, yer, 2))) {
      once = say;
      say = PkSira(liste, ad[i], sira, say);
      if (say < 0) return;
      "%s %s -> %s\n", ad[i], eski, PkAlan(liste, yer, 2);
      for (once++; once < say; once++) "  gerekli: %s\n", sira[once];
    }
  }
  if (!say) {
    "Hepsi güncel.\n";
    return;
  }
  if (!PkSor("Güncellensin mi?")) return;
  for (i = say - 1; i >= 0; i--)
    if (!PkYukle(liste, sira[i])) return;
}

U0 PkSil(U8 *ad)
{
  U8 *hepsi[256];
  I64 i, n;
  U8 *kayit = PkKayit(ad);
  if (!kayit) {
    "Kurulu değil: %s\n", ad;
    return;
  }
  n = PkKurulular(hepsi, 256);
  for (i = 0; i < n; i++) {
    U8 *g = StrPrint(",%s,", PkAlan(PkKayit(hepsi[i]), 0, 7));
    U8 *a = StrPrint(",%s,", ad);
    I64 j, k;
    for (j = 0; g[j]; j++) {
      for (k = 0; a[k] && g[j + k] == a[k]; k++);
      if (!a[k]) {
        "Silinmedi: %s paketi buna gerek duyuyor.\n", hepsi[i];
        return;
      }
    }
  }
  if (!PkSor(StrPrint("%s silinsin mi?", ad))) return;
  i = PkSonra(kayit, 0);
  while (i >= 0) {
    U8 *d = PkAlan(kayit, i, 1);
    if (PkDosyaMi(d)) Del(PkYol(ad, d));
    i = PkSonra(kayit, i);
  }
  Del(PkYol(ad, "paket.txt"));
  "Silindi: %s\n", ad;
  if (RmDir(StrPrint("/Home/Paket/%s", ad)))
    "Kendi eklediğin dosyalar duruyor: /Home/Paket/%s\n", ad;
}

U8 PkKucuk(U8 c)
{
  if (c >= 'A' && c <= 'Z') return c + 32;
  return c;
}

Bool PkIcinde(U8 *s, U8 *ara)
{
  I64 i, k;
  if (!ara[0]) return TRUE;
  for (i = 0; s[i]; i++) {
    for (k = 0; ara[k] && PkKucuk(s[i + k]) == PkKucuk(ara[k]); k++);
    if (!ara[k]) return TRUE;
  }
  return FALSE;
}

U0 PkAra(U8 *ara)
{
  I64 i = 0, say = 0;
  U8 *liste = PkListe;
  if (!liste) return;
  while (i >= 0) {
    if (liste[i] == 'P') {
      U8 *ad = PkAlan(liste, i, 1);
      U8 *ne = PkAlan(liste, i, 5);
      if (PkIcinde(ad, ara) || PkIcinde(ne, ara)) {
        "$FG,19$%s$FG$ %s  %s\n", ad, PkAlan(liste, i, 2), ne;
        say++;
      }
    }
    i = PkSonra(liste, i);
  }
  "%d paket\n", say;
}

U0 PkKuruluYaz()
{
  U8 *ad[256];
  I64 i, n = PkKurulular(ad, 256);
  for (i = 0; i < n; i++) {
    U8 *k = PkKayit(ad[i]);
    "$FG,19$%s$FG$ %s  %s\n", ad[i], PkAlan(k, 0, 2), PkAlan(k, 0, 5);
  }
  "%d paket kurulu\n", n;
}

// Programı kendi penceresinde açar.
U0 PkAc(U8 *ad)
{
  U8 *k = PkKayit(ad);
  if (!k) {
    "Kurulu değil: %s\n", ad;
    return;
  }
  U8 *ana = PkAlan(k, 0, 6);
  if (!PkDosyaMi(ana)) {
    "Paketin açılacak dosyası yok: %s\n", ad;
    return;
  }
  if (PkBetikMi(ana)) WinOpen(StrPrint("Arkheos(\"%s\");", PkYol(ad, ana)), ad);
  else WinOpen(StrPrint("#include \"%s\"", PkYol(ad, ana)), ad);
}

U0 Pkg(U8 *komut = "")
{
  I64 i = 0, k;
  while (komut[i] && komut[i] != ' ') i++;
  U8 *is = MAlloc(i + 1);
  for (k = 0; k < i; k++) is[k] = komut[k];
  is[i] = 0;
  while (komut[i] == ' ') i++;
  U8 *ad = komut + i;
  if (!StrCmp(is, "ara")) PkAra(ad);
  else if (!StrCmp(is, "liste")) PkKuruluYaz;
  else if (!StrCmp(is, "guncelle")) PkGuncelle;
  else if (ad[0] && !StrCmp(is, "kur")) PkKur(ad);
  else if (ad[0] && !StrCmp(is, "sil")) PkSil(ad);
  else if (ad[0] && !StrCmp(is, "ac")) PkAc(ad);
  else {
    "  pkg ara [söz]   paketleri listeler\n";
    "  pkg kur ad      kurar\n";
    "  pkg ac ad       kurulu paketi açar\n";
    "  pkg guncelle    yeni sürümleri kurar\n";
    "  pkg sil ad      kaldırır\n";
    "  pkg liste       kurulu olanlar\n";
  }
}
