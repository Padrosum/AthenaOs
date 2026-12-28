// pvim - KatharsisOS için vim benzeri metin editörü.
// Başlatma: kabukta  pvim dosya.txt  ya da  Pvim("dosya.txt");
// Yardım: editör içinde  :help  (disk/Doc/Pvim.DD)

// ---- Sabitler

// Modlar
I64 pv_MOD_NORM = 0, pv_MOD_EKLE = 1, pv_MOD_GOR = 2, pv_MOD_GSAT = 3;
I64 pv_MOD_KOM  = 4, pv_MOD_ARA  = 5, pv_MOD_ARAG = 6, pv_MOD_KURT = 7;
I64 pv_MOD_DEG  = 8;

// Klavye bitleri ve özel tuş kodları (kernel/src/kbd.rs ile aynı)
I64 pv_SHIFT  = 0x01000000, pv_CTRL = 0x02000000, pv_ALT = 0x04000000;
I64 pv_OZEL   = 0x1F0000;
I64 pv_YUKARI = 0x1F0048, pv_ASAGI = 0x1F0050;
I64 pv_SOL    = 0x1F004B, pv_SAG   = 0x1F004D;
I64 pv_HOME   = 0x1F0047, pv_END   = 0x1F004F;
I64 pv_PGUP   = 0x1F0049, pv_PGDN  = 0x1F0051;
I64 pv_DEL    = 0x1F0053;

// Tema renkleri (16-22)
I64 pv_R_YAZI = 16, pv_R_ZEMIN = 17, pv_R_BASLIK = 18, pv_R_VURGU = 19;
I64 pv_R_BAG  = 20, pv_R_CYAZI = 21, pv_R_CUBUK  = 22;

// Geri alma sınırı (uzun oturumlarda bellek büyümesin)
I64 pv_U_SINIR = 32768;

// ---- Tampon durumu

U8 **pv_sat;            // satır bayt dizileri (0 ile biter)
I64 *pv_len;            // her satırın bayt uzunluğu
I64 *pv_cap;            // her satırın ayrılmış boyu
U8  *pv_crlf;           // 1: CRLF (\r\n), 0: LF (\n)
I64  pv_nsat;           // satır sayısı (en az 1)
I64  pv_sat_cap;        // satır dizisinin kapasitesi
I64  pv_son_nl;         // 1: dosya sonunda satır sonu var
I64  pv_tek_nl;         // 1: dosya yalnızca tek boş satır + NL idi
I64  pv_dos_eol;        // yeni satırlar için varsayılan CRLF

// ---- İmleç ve görünüm

I64 pv_csat, pv_cb;     // imleç satırı ve UTF-8 bayt konumu
I64 pv_hedef_x;         // dikey harekette korunan ekran sütunu
I64 pv_ust, pv_sol;     // en üst görünür satır ve en sol ekran sütunu
I64 pv_ekr_w, pv_ekr_h; // pencere boyutu (piksel)
I64 pv_sut, pv_sat_ekr; // pencere boyutu (hücre)
I64 pv_numara;          // 1: satır numaraları açık (:set nu/nonu)
I64 pv_ts;              // sekme genişliği (:set ts, varsayılan 2)
I64 pv_mod;             // şimdiki mod
I64 pv_bitti;           // 1: çıkış istendi
I64 pv_kirli;           // 1: ekran yeniden çizilmeli

// ---- Dosya ve ileti

U8  pv_yol[512];        // açık dosyanın yolu (boşsa yeni dosya)
U8  pv_acilacak[512];   // kurtarma sorusu varken bekleyen dosya
I64 pv_yeni;            // 1: henüz kaydedilmemiş yeni dosya
I64 pv_hc;              // 1: .HC sözdizimi renklendirmesi açık
U8  pv_ileti[256];      // alt satır iletisi
I64 pv_ileti_hata;      // 1: hata renginde göster

// ---- Komut ve arama girdisi

U8  pv_girdi[256];
I64 pv_girdi_n;         // girdi bayt uzunluğu
I64 pv_girdi_im;        // girdi imleç bayt konumu

U8  pv_ara[256];        // son arama dizgisi
I64 pv_ara_n;
I64 pv_ara_yon;         // 1: ileri (/), -1: geri (?)
I64 pv_ara_tam;         // 1: tam sözcük (* ve # için)
I64 pv_ara_vurg;        // 1: eşleşmeleri vurgula (:noh kapatır)

// ---- İşleç, sayaç ve bekleyen tuşlar

I64 pv_say;             // komut öncesi sayaç (0 = yok)
I64 pv_op;              // bekleyen işleç (0, 100='d', 99='c', 121='y', 62='>', 60='<')
I64 pv_op_say;          // işleç sonrası sayaç (0 = yok)
I64 pv_bekle;           // 1:g 2:z 3:Z 4:r 5:f 6:F 7:t 8:T 9:m 10:' 11:` 12:i-obj 13:a-obj
I64 pv_son_f_tur;       // 5:f 6:F 7:t 8:T
I64 pv_son_f_cp;        // son f/F/t/T karakteri (Unicode)

// ---- Görsel seçim ve işaretler

I64 pv_v_sat, pv_v_b;   // görsel seçim çapası
I64 pv_mk_sat[26];      // m{a-z} satır
I64 pv_mk_b[26];        // m{a-z} bayt
U8  pv_mk_var[26];      // 1: işaret tanımlı

// ---- Kayıt defteri (yank / silme)

U8 **pv_reg_s;
I64 *pv_reg_l;
I64  pv_reg_n, pv_reg_cap, pv_reg_sat;  // pv_reg_sat: 1 ise satır bazlı

// ---- Geri alma ve yineleme yığınları (satır aralığı farkları)
// Not: HolyP'de virgülle ayrılmış işaretçiler (*a, *b) ikinciyi ** yapar; ayrı bildirilir.

I64 *pv_u_grp; I64 *pv_u_sat; I64 *pv_u_on; I64 *pv_u_nn;
I64 *pv_u_cs;  I64 *pv_u_cb;  I64 *pv_u_as; I64 *pv_u_ab;
I64 *pv_u_osnl; I64 *pv_u_nsnl;
U8 **pv_u_veri;
I64  pv_u_n, pv_u_cap;

I64 *pv_r_grp; I64 *pv_r_sat; I64 *pv_r_on; I64 *pv_r_nn;
I64 *pv_r_cs;  I64 *pv_r_cb;  I64 *pv_r_as; I64 *pv_r_ab;
I64 *pv_r_osnl; I64 *pv_r_nsnl;
U8 **pv_r_veri;
I64  pv_r_n, pv_r_cap;

I64 pv_grp_sayac;       // her değişiklik grubuna benzersiz kimlik
I64 pv_etkin_grp;       // açık grubun kimliği (0 ise yok)
I64 pv_kayit_u;         // son kayıttaki pv_u_n (-1: kaydedilmemiş)
I64 pv_u_kapali;        // 1: geri alma/yineleme sırasında yeni kayıt ekleme

// ---- Nokta (.) yineleme kaydı

I64 *pv_dot_buf;
I64  pv_dot_n, pv_dot_cap;
I64 *pv_kay_buf;
I64  pv_kay_n, pv_kay_cap, pv_kay_acik;
I64  pv_dot_calis;      // 1: . yürütülüyor

// ---- Kurtarma dosyası

U8  *pv_kurt_yol = "/Home/.pvim-kurtarma";
U8  *pv_m_oom    = "Bellek yetmiyor (OutMem)";
I64  pv_kurt_zaman, pv_kurt_deg, pv_kurt_yazildi;

// ---- Fare durumu

I64 pv_fare_b;          // önceki düğme durumu
I64 pv_fare_s, pv_fare_col, pv_fare_suruk;

// ---- Çizim çalışma tamponları (kare başına bellek ayırmamak için)

U8 pv_ciz_s[256];
U8 pv_durum_s[256];
U8 pv_num_s[32];
U8 pv_renk_buf[512];
U8 pv_sat_vurg[512];    // görünür satırdaki arama vurgulama bayrakları

// ============================================================
// UTF-8, Türkçe ve Ekran Sütunu Yardımcıları
// ============================================================

// pos konumundaki UTF-8 karakterinin bayt uzunluğu (1-4)
I64 PvUtfLen(U8 *s, I64 len, I64 pos)
{
  if (pos >= len) return 0;
  U8 b = s[pos];
  if (b < 0x80) return 1;
  if ((b & 0xE0) == 0xC0 && pos + 1 < len && (s[pos + 1] & 0xC0) == 0x80) return 2;
  if ((b & 0xF0) == 0xE0 && pos + 2 < len && (s[pos + 1] & 0xC0) == 0x80
      && (s[pos + 2] & 0xC0) == 0x80) return 3;
  if ((b & 0xF8) == 0xF0 && pos + 3 < len && (s[pos + 1] & 0xC0) == 0x80
      && (s[pos + 2] & 0xC0) == 0x80 && (s[pos + 3] & 0xC0) == 0x80) return 4;
  return 1;
}

// pos konumundan bir önceki UTF-8 karakterinin başlangıç baytı
I64 PvUtfPrev(U8 *s, I64 pos)
{
  if (pos <= 0) return 0;
  I64 p = pos - 1, adim = 0;
  while (p > 0 && (s[p] & 0xC0) == 0x80 && adim < 3) {
    p--;
    adim++;
  }
  return p;
}

// pos konumundaki UTF-8 karakterinin Unicode kod noktası
I64 PvUtfCoz(U8 *s, I64 len, I64 pos)
{
  if (pos >= len) return 0;
  U8 b = s[pos];
  if (b < 0x80) return b;
  I64 u = PvUtfLen(s, len, pos);
  if (u == 2) return ((b & 0x1F) << 6) | (s[pos + 1] & 0x3F);
  if (u == 3) return ((b & 0x0F) << 12) | ((s[pos + 1] & 0x3F) << 6) | (s[pos + 2] & 0x3F);
  if (u == 4) return ((b & 0x07) << 18) | ((s[pos + 1] & 0x3F) << 12)
                     | ((s[pos + 2] & 0x3F) << 6) | (s[pos + 3] & 0x3F);
  return b;
}

// Unicode kod noktasını out[0..4] içine UTF-8 yazar, bayt sayısını döndürür
I64 PvUtfKod(I64 cp, U8 *out)
{
  if (cp < 0x80) {
    out[0] = cp;
    return 1;
  }
  if (cp < 0x800) {
    out[0] = 0xC0 | (cp >> 6);
    out[1] = 0x80 | (cp & 0x3F);
    return 2;
  }
  if (cp < 0x10000) {
    out[0] = 0xE0 | (cp >> 12);
    out[1] = 0x80 | ((cp >> 6) & 0x3F);
    out[2] = 0x80 | (cp & 0x3F);
    return 3;
  }
  out[0] = 0xF0 | (cp >> 18);
  out[1] = 0x80 | ((cp >> 12) & 0x3F);
  out[2] = 0x80 | ((cp >> 6) & 0x3F);
  out[3] = 0x80 | (cp & 0x3F);
  return 4;
}

// Türkçe kurallarıyla büyük harf (i -> İ, ı -> I)
I64 PvTrBuyuk(I64 cp)
{
  if (cp == 'i') return 0x0130;
  if (cp == 0x0131) return 'I';
  if (cp >= 'a' && cp <= 'z') return cp - 32;
  if (cp == 0x00E7) return 0x00C7;  // ç -> Ç
  if (cp == 0x011F) return 0x011E;  // ğ -> Ğ
  if (cp == 0x00F6) return 0x00D6;  // ö -> Ö
  if (cp == 0x015F) return 0x015E;  // ş -> Ş
  if (cp == 0x00FC) return 0x00DC;  // ü -> Ü
  return cp;
}

// Türkçe kurallarıyla küçük harf (I -> ı, İ -> i)
I64 PvTrKucuk(I64 cp)
{
  if (cp == 'I') return 0x0131;
  if (cp == 0x0130) return 'i';
  if (cp >= 'A' && cp <= 'Z') return cp + 32;
  if (cp == 0x00C7) return 0x00E7;  // Ç -> ç
  if (cp == 0x011E) return 0x011F;  // Ğ -> ğ
  if (cp == 0x00D6) return 0x00F6;  // Ö -> ö
  if (cp == 0x015E) return 0x015F;  // Ş -> ş
  if (cp == 0x00DC) return 0x00FC;  // Ü -> ü
  return cp;
}

// Türkçe kurallarıyla harf boyu değiştir (~)
I64 PvTrDegis(I64 cp)
{
  I64 b = PvTrBuyuk(cp);
  if (b != cp) return b;
  return PvTrKucuk(cp);
}

// Sözcük karakteri mi (harf, rakam, _, Türkçe harfler)
I64 PvSozcukMu(I64 cp)
{
  if (cp == '_') return 1;
  if (cp >= '0' && cp <= '9') return 1;
  if (cp >= 'A' && cp <= 'Z') return 1;
  if (cp >= 'a' && cp <= 'z') return 1;
  if (cp == 0x00C7 || cp == 0x00E7 || cp == 0x011E || cp == 0x011F) return 1;
  if (cp == 0x0130 || cp == 0x0131 || cp == 0x00D6 || cp == 0x00F6) return 1;
  if (cp == 0x015E || cp == 0x015F || cp == 0x00DC || cp == 0x00FC) return 1;
  if (cp >= 0xC0) return 1;
  return 0;
}

// 0: boşluk, 1: sözcük, 2: noktalama
I64 PvSinif(I64 cp)
{
  if (cp == ' ' || cp == 9) return 0;
  if (PvSozcukMu(cp)) return 1;
  return 2;
}

// Tek karakterin ekrandaki sütun genişliği
I64 PvCharGen(U8 b, I64 x)
{
  if (b == 9) return pv_ts - (x % pv_ts);
  if (b < 32 || b == 127) return 2;
  return 1;
}

// Bayt konumundan ekran sütununa çevirir
I64 PvSutunX(I64 sat, I64 b)
{
  U8 *s = pv_sat[sat];
  I64 len = pv_len[sat], i = 0, x = 0;
  if (b > len) b = len;
  while (i < b) {
    I64 u = PvUtfLen(s, len, i);
    x += PvCharGen(s[i], x);
    i += u;
  }
  return x;
}

// Ekran sütunundan en yakın UTF-8 bayt konumuna çevirir
I64 PvXSutun(I64 sat, I64 hedef_x, I64 ekle_mi)
{
  U8 *s = pv_sat[sat];
  I64 len = pv_len[sat], i = 0, x = 0, son = 0;
  if (len == 0) return 0;
  while (i < len) {
    I64 u = PvUtfLen(s, len, i);
    I64 g = PvCharGen(s[i], x);
    if (x + g > hedef_x) return i;
    son = i;
    x += g;
    i += u;
  }
  if (ekle_mi) return len;
  return son;
}

// Sayıyı onluk dizgiye çevirir (bellek ayırmaz), uzunluk döndürür
I64 PvSayiYaz(U8 *dst, I64 v)
{
  I64 i = 0, neg = 0, k, n;
  U8 tmp[24];
  if (v < 0) {
    neg = 1;
    v = -v;
  }
  if (v == 0) {
    tmp[i++] = '0';
  } else {
    while (v > 0) {
      tmp[i++] = '0' + (v % 10);
      v /= 10;
    }
  }
  n = 0;
  if (neg) dst[n++] = '-';
  for (k = i - 1; k >= 0; k--) dst[n++] = tmp[k];
  dst[n] = 0;
  return n;
}

// Sayının basamak sayısı
I64 PvBasamak(I64 v)
{
  I64 n = 1;
  while (v >= 10) {
    v /= 10;
    n++;
  }
  return n;
}

// İleti ayarlama
U0 PvIleti(U8 *s)
{
  I64 i = 0;
  while (s[i] && i < 255) {
    pv_ileti[i] = s[i];
    i++;
  }
  pv_ileti[i] = 0;
  pv_ileti_hata = 0;
  pv_kirli = 1;
}

U0 PvHata(U8 *s)
{
  PvIleti(s);
  pv_ileti_hata = 1;
}

I64 PvDegistiMi()
{
  return pv_u_n != pv_kayit_u;
}

// ============================================================
// Tampon ve Fark Tabanlı Geri Alma / Yineleme
// ============================================================

// Satır dizilerini en az gerek kadar büyütür (OutMem'de mevcut tampon bozulmaz)
U0 PvSatirYer(I64 gerek)
{
  if (gerek <= pv_sat_cap) return;
  I64 ycap = pv_sat_cap;
  if (ycap < 64) ycap = 64;
  while (ycap < gerek) ycap *= 2;
  U8 **ys = NULL;
  I64 *yl = NULL;
  I64 *yc = NULL;
  U8  *yr = NULL;
  try {
    ys = MAlloc(ycap * 8);
    yl = MAlloc(ycap * 8);
    yc = MAlloc(ycap * 8);
    yr = MAlloc(ycap);
  } catch {
    if (ys) Free(ys);
    if (yl) Free(yl);
    if (yc) Free(yc);
    if (yr) Free(yr);
    Fs->catch_except = FALSE;
    return;
  }
  if (pv_nsat > 0) {
    MemCpy(ys, pv_sat, pv_nsat * 8);
    MemCpy(yl, pv_len, pv_nsat * 8);
    MemCpy(yc, pv_cap, pv_nsat * 8);
    MemCpy(yr, pv_crlf, pv_nsat);
  }
  if (pv_sat)  Free(pv_sat);
  if (pv_len)  Free(pv_len);
  if (pv_cap)  Free(pv_cap);
  if (pv_crlf) Free(pv_crlf);
  pv_sat = ys;
  pv_len = yl;
  pv_cap = yc;
  pv_crlf = yr;
  pv_sat_cap = ycap;
}

// Yeni satır belleği ayırır ve kopyalar
U8 *PvSatirKopya(U8 *src, I64 len, I64 *out_cap)
{
  I64 cap = len + 16;
  U8 *p = MAlloc(cap);
  if (len > 0 && src) MemCpy(p, src, len);
  p[len] = 0;
  *out_cap = cap;
  return p;
}

// [sat .. sat + n) satırlarını tek düz bellek bloğuna paketler: [len:4][crlf:1][bytes]
U8 *PvBlobPaketle(I64 sat, I64 n)
{
  if (n <= 0) return NULL;
  I64 i, top = 0, pos = 0;
  for (i = 0; i < n; i++) top += 5 + pv_len[sat + i];
  U8 *b = MAlloc(top + 1);
  for (i = 0; i < n; i++) {
    I64 l = pv_len[sat + i];
    b[pos]     = l & 255;
    b[pos + 1] = (l >> 8) & 255;
    b[pos + 2] = (l >> 16) & 255;
    b[pos + 3] = (l >> 24) & 255;
    b[pos + 4] = pv_crlf[sat + i];
    pos += 5;
    if (l > 0) {
      MemCpy(b + pos, pv_sat[sat + i], l);
      pos += l;
    }
  }
  b[pos] = 0;
  return b;
}

// Paketli bloktaki n satırı diziye açar (OutMem olursa ayırdıklarını bırakır)
U0 PvBlobAc(U8 *b, I64 n, U8 **out_s, I64 *out_l, I64 *out_c, U8 *out_r)
{
  I64 i = 0, pos = 0;
  try {
    for (i = 0; i < n; i++) {
      I64 l = b[pos] | (b[pos + 1] << 8) | (b[pos + 2] << 16) | (b[pos + 3] << 24);
      U8 r = b[pos + 4];
      pos += 5;
      I64 cap = 0;
      out_s[i] = PvSatirKopya(b + pos, l, &cap);
      out_l[i] = l;
      out_c[i] = cap;
      out_r[i] = r;
      pos += l;
    }
  } catch {
    I64 k;
    for (k = 0; k < i; k++) Free(out_s[k]);
    Fs->catch_except = FALSE;
  }
}

// Geri alma yığını yer büyütme
U0 PvGeriYer(I64 gerek)
{
  if (gerek <= pv_u_cap) return;
  I64 nc = pv_u_cap;
  if (nc < 64) nc = 64;
  while (nc < gerek) nc *= 2;
  I64 *g1 = NULL; I64 *g2 = NULL; I64 *g3 = NULL; I64 *g4 = NULL; I64 *g5 = NULL;
  I64 *g6 = NULL; I64 *g7 = NULL; I64 *g8 = NULL; I64 *g9 = NULL; I64 *g10 = NULL;
  U8 **gv = NULL;
  try {
    g1 = MAlloc(nc * 8); g2 = MAlloc(nc * 8); g3 = MAlloc(nc * 8); g4 = MAlloc(nc * 8);
    g5 = MAlloc(nc * 8); g6 = MAlloc(nc * 8); g7 = MAlloc(nc * 8); g8 = MAlloc(nc * 8);
    g9 = MAlloc(nc * 8); g10 = MAlloc(nc * 8); gv = MAlloc(nc * 8);
  } catch {
    if (g1) Free(g1); if (g2) Free(g2); if (g3) Free(g3); if (g4) Free(g4);
    if (g5) Free(g5); if (g6) Free(g6); if (g7) Free(g7); if (g8) Free(g8);
    if (g9) Free(g9); if (g10) Free(g10); if (gv) Free(gv);
    Fs->catch_except = FALSE;
    return;
  }
  if (pv_u_n > 0) {
    I64 nb = pv_u_n * 8;
    MemCpy(g1, pv_u_grp, nb);  MemCpy(g2, pv_u_sat, nb);
    MemCpy(g3, pv_u_on, nb);   MemCpy(g4, pv_u_nn, nb);
    MemCpy(g5, pv_u_cs, nb);   MemCpy(g6, pv_u_cb, nb);
    MemCpy(g7, pv_u_as, nb);   MemCpy(g8, pv_u_ab, nb);
    MemCpy(g9, pv_u_osnl, nb); MemCpy(g10, pv_u_nsnl, nb);
    MemCpy(gv, pv_u_veri, nb);
  }
  if (pv_u_grp)  Free(pv_u_grp);  if (pv_u_sat)  Free(pv_u_sat);
  if (pv_u_on)   Free(pv_u_on);   if (pv_u_nn)   Free(pv_u_nn);
  if (pv_u_cs)   Free(pv_u_cs);   if (pv_u_cb)   Free(pv_u_cb);
  if (pv_u_as)   Free(pv_u_as);   if (pv_u_ab)   Free(pv_u_ab);
  if (pv_u_osnl) Free(pv_u_osnl); if (pv_u_nsnl) Free(pv_u_nsnl);
  if (pv_u_veri) Free(pv_u_veri);
  pv_u_grp = g1; pv_u_sat = g2; pv_u_on = g3; pv_u_nn = g4;
  pv_u_cs = g5;  pv_u_cb = g6;  pv_u_as = g7; pv_u_ab = g8;
  pv_u_osnl = g9; pv_u_nsnl = g10; pv_u_veri = gv;
  pv_u_cap = nc;
}

// Yineleme yığını yer büyütme
U0 PvYineleYer(I64 gerek)
{
  if (gerek <= pv_r_cap) return;
  I64 nc = pv_r_cap;
  if (nc < 64) nc = 64;
  while (nc < gerek) nc *= 2;
  I64 *g1 = NULL; I64 *g2 = NULL; I64 *g3 = NULL; I64 *g4 = NULL; I64 *g5 = NULL;
  I64 *g6 = NULL; I64 *g7 = NULL; I64 *g8 = NULL; I64 *g9 = NULL; I64 *g10 = NULL;
  U8 **gv = NULL;
  try {
    g1 = MAlloc(nc * 8); g2 = MAlloc(nc * 8); g3 = MAlloc(nc * 8); g4 = MAlloc(nc * 8);
    g5 = MAlloc(nc * 8); g6 = MAlloc(nc * 8); g7 = MAlloc(nc * 8); g8 = MAlloc(nc * 8);
    g9 = MAlloc(nc * 8); g10 = MAlloc(nc * 8); gv = MAlloc(nc * 8);
  } catch {
    if (g1) Free(g1); if (g2) Free(g2); if (g3) Free(g3); if (g4) Free(g4);
    if (g5) Free(g5); if (g6) Free(g6); if (g7) Free(g7); if (g8) Free(g8);
    if (g9) Free(g9); if (g10) Free(g10); if (gv) Free(gv);
    Fs->catch_except = FALSE;
    return;
  }
  if (pv_r_n > 0) {
    I64 nb = pv_r_n * 8;
    MemCpy(g1, pv_r_grp, nb);  MemCpy(g2, pv_r_sat, nb);
    MemCpy(g3, pv_r_on, nb);   MemCpy(g4, pv_r_nn, nb);
    MemCpy(g5, pv_r_cs, nb);   MemCpy(g6, pv_r_cb, nb);
    MemCpy(g7, pv_r_as, nb);   MemCpy(g8, pv_r_ab, nb);
    MemCpy(g9, pv_r_osnl, nb); MemCpy(g10, pv_r_nsnl, nb);
    MemCpy(gv, pv_r_veri, nb);
  }
  if (pv_r_grp)  Free(pv_r_grp);  if (pv_r_sat)  Free(pv_r_sat);
  if (pv_r_on)   Free(pv_r_on);   if (pv_r_nn)   Free(pv_r_nn);
  if (pv_r_cs)   Free(pv_r_cs);   if (pv_r_cb)   Free(pv_r_cb);
  if (pv_r_as)   Free(pv_r_as);   if (pv_r_ab)   Free(pv_r_ab);
  if (pv_r_osnl) Free(pv_r_osnl); if (pv_r_nsnl) Free(pv_r_nsnl);
  if (pv_r_veri) Free(pv_r_veri);
  pv_r_grp = g1; pv_r_sat = g2; pv_r_on = g3; pv_r_nn = g4;
  pv_r_cs = g5;  pv_r_cb = g6;  pv_r_as = g7; pv_r_ab = g8;
  pv_r_osnl = g9; pv_r_nsnl = g10; pv_r_veri = gv;
  pv_r_cap = nc;
}

U0 PvYineleTemizle()
{
  I64 i;
  for (i = 0; i < pv_r_n; i++) {
    if (pv_r_veri[i]) Free(pv_r_veri[i]);
    pv_r_veri[i] = NULL;
  }
  pv_r_n = 0;
  if (pv_kayit_u > pv_u_n) pv_kayit_u = -1;
}

U0 PvGeriAlTemizle()
{
  I64 i;
  for (i = 0; i < pv_u_n; i++) {
    if (pv_u_veri[i]) Free(pv_u_veri[i]);
    pv_u_veri[i] = NULL;
  }
  pv_u_n = 0;
  PvYineleTemizle;
  pv_kayit_u = 0;
}

// Yeni bir geri alma grubu açar (bir komut ya da bir ekleme oturumu = tek grup)
I64 PvGrupBasla()
{
  if (pv_etkin_grp) return 0;
  pv_grp_sayac++;
  pv_etkin_grp = pv_grp_sayac;
  return 1;
}

U0 PvGrupBitir(I64 ben_actim)
{
  if (ben_actim) pv_etkin_grp = 0;
}

// Geri alma sınırı aşılırsa en eski grubu silip belleğini bırakır
U0 PvGeriKirp()
{
  if (pv_u_n < pv_U_SINIR) return;
  I64 eski_g = pv_u_grp[0], at = 0, i;
  while (at < pv_u_n && pv_u_grp[at] == eski_g) {
    if (pv_u_veri[at]) Free(pv_u_veri[at]);
    at++;
  }
  I64 kalan = pv_u_n - at;
  if (kalan > 0) {
    I64 nb = kalan * 8;
    MemCpy(pv_u_grp, pv_u_grp + at, nb);
    MemCpy(pv_u_sat, pv_u_sat + at, nb);
    MemCpy(pv_u_on, pv_u_on + at, nb);
    MemCpy(pv_u_nn, pv_u_nn + at, nb);
    MemCpy(pv_u_cs, pv_u_cs + at, nb);
    MemCpy(pv_u_cb, pv_u_cb + at, nb);
    MemCpy(pv_u_as, pv_u_as + at, nb);
    MemCpy(pv_u_ab, pv_u_ab + at, nb);
    MemCpy(pv_u_osnl, pv_u_osnl + at, nb);
    MemCpy(pv_u_nsnl, pv_u_nsnl + at, nb);
    MemCpy(pv_u_veri, pv_u_veri + at, nb);
  }
  pv_u_n = kalan;
  if (pv_kayit_u >= 0) {
    pv_kayit_u -= at;
    if (pv_kayit_u < 0) pv_kayit_u = -1;
  }
}

// İşaretleri satır ekleme/silmeye göre günceller
U0 PvIsaretGuncelle(I64 sat, I64 eski_n, I64 yeni_n)
{
  I64 i, fark = yeni_n - eski_n;
  if (fark == 0) return;
  for (i = 0; i < 26; i++) {
    if (!pv_mk_var[i]) {
      // boş
    } else if (pv_mk_sat[i] >= sat + eski_n) {
      pv_mk_sat[i] += fark;
    } else if (pv_mk_sat[i] >= sat && pv_mk_sat[i] >= sat + yeni_n) {
      pv_mk_sat[i] = sat + yeni_n - 1;
      if (pv_mk_sat[i] < 0) pv_mk_sat[i] = 0;
    }
  }
}

// Atomik tampon değişikliği: [sat .. sat + eski_n) yerine yeni_n satır koyar.
// yeni_s / yeni_l / yeni_c / yeni_r sahipliği bu işleve geçer (hata olursa bırakılır).
U0 PvDegistir(I64 sat, I64 eski_n, U8 **yeni_s, I64 *yeni_l, I64 *yeni_c, U8 *yeni_r,
              I64 yeni_n, I64 asat, I64 ab)
{
  I64 i, yeni_nsat = pv_nsat - eski_n + yeni_n;
  if (yeni_nsat < 1) yeni_nsat = 1;
  I64 grp = pv_etkin_grp;
  if (!grp) {
    pv_grp_sayac++;
    grp = pv_grp_sayac;
  }

  U8 *blob = NULL;
  try {
    PvSatirYer(yeni_nsat);
    if (!pv_u_kapali) {
      PvGeriKirp;
      PvGeriYer(pv_u_n + 1);
      blob = PvBlobPaketle(sat, eski_n);
    }
  } catch {
    if (blob) Free(blob);
    for (i = 0; i < yeni_n; i++) if (yeni_s[i]) Free(yeni_s[i]);
    Fs->catch_except = FALSE;
    return;
  }

  // Eski satırları bırak, kuyruğu kaydır, yenilerini yerleştir
  for (i = 0; i < eski_n; i++) {
    if (pv_sat[sat + i]) Free(pv_sat[sat + i]);
  }
  I64 kuyruk = pv_nsat - (sat + eski_n);
  if (kuyruk > 0 && eski_n != yeni_n) {
    MemCpy(pv_sat + sat + yeni_n, pv_sat + sat + eski_n, kuyruk * 8);
    MemCpy(pv_len + sat + yeni_n, pv_len + sat + eski_n, kuyruk * 8);
    MemCpy(pv_cap + sat + yeni_n, pv_cap + sat + eski_n, kuyruk * 8);
    MemCpy(pv_crlf + sat + yeni_n, pv_crlf + sat + eski_n, kuyruk);
  }
  for (i = 0; i < yeni_n; i++) {
    pv_sat[sat + i]  = yeni_s[i];
    pv_len[sat + i]  = yeni_l[i];
    pv_cap[sat + i]  = yeni_c[i];
    pv_crlf[sat + i] = yeni_r[i];
  }
  pv_nsat = yeni_nsat;

  if (!pv_u_kapali) {
    PvYineleTemizle;
    I64 k = pv_u_n++;
    pv_u_grp[k]  = grp;
    pv_u_sat[k]  = sat;
    pv_u_on[k]   = eski_n;
    pv_u_nn[k]   = yeni_n;
    pv_u_cs[k]   = pv_csat;
    pv_u_cb[k]   = pv_cb;
    pv_u_as[k]   = asat;
    pv_u_ab[k]   = ab;
    pv_u_osnl[k] = pv_son_nl;
    pv_u_nsnl[k] = pv_son_nl;
    pv_u_veri[k] = blob;
  }
  PvIsaretGuncelle(sat, eski_n, yeni_n);
  pv_csat = asat;
  pv_cb = ab;
  pv_kurt_deg = 1;
  pv_kirli = 1;
}

// Tek satır güncelleme (aynı grupta art arda yazarken tek geri alma kaydında birleştirir)
U0 PvSatirGuncelle(I64 sat, U8 *yeni, I64 ylen, I64 ycap, I64 ab)
{
  I64 grp = pv_etkin_grp;
  if (!pv_u_kapali && grp && pv_u_n > 0) {
    I64 ust = pv_u_n - 1;
    if (pv_u_grp[ust] == grp && pv_u_sat[ust] == sat && pv_u_on[ust] == 1 && pv_u_nn[ust] == 1) {
      Free(pv_sat[sat]);
      pv_sat[sat] = yeni;
      pv_len[sat] = ylen;
      pv_cap[sat] = ycap;
      pv_csat = sat;
      pv_cb = ab;
      pv_u_as[ust] = sat;
      pv_u_ab[ust] = ab;
      pv_kurt_deg = 1;
      pv_kirli = 1;
      return;
    }
  }
  U8 *ys[1];
  I64 yl[1], yc[1];
  U8  yr[1];
  ys[0] = yeni;
  yl[0] = ylen;
  yc[0] = ycap;
  yr[0] = pv_crlf[sat];
  PvDegistir(sat, 1, ys, yl, yc, yr, 1, sat, ab);
}

// Geri alma ya da yineleme yığınından tek bir kaydı uygular ve öteki yığına taşır
U0 PvUygulaFark(I64 geri_mi)
{
  I64 k, grp, sat, on, nn, cs, cb, as, ab, osnl, nsnl;
  U8 *blob;
  if (geri_mi) {
    k = pv_u_n - 1;
    grp = pv_u_grp[k]; sat = pv_u_sat[k]; on = pv_u_on[k]; nn = pv_u_nn[k];
    cs = pv_u_cs[k]; cb = pv_u_cb[k]; as = pv_u_as[k]; ab = pv_u_ab[k];
    osnl = pv_u_osnl[k]; nsnl = pv_u_nsnl[k]; blob = pv_u_veri[k];
  } else {
    k = pv_r_n - 1;
    grp = pv_r_grp[k]; sat = pv_r_sat[k]; on = pv_r_on[k]; nn = pv_r_nn[k];
    cs = pv_r_cs[k]; cb = pv_r_cb[k]; as = pv_r_as[k]; ab = pv_r_ab[k];
    osnl = pv_r_osnl[k]; nsnl = pv_r_nsnl[k]; blob = pv_r_veri[k];
  }

  // Şimdiki [sat..sat+nn) satırlarını öteki yığın için paketle, eski bloğu aç
  I64 yeni_nsat = pv_nsat - nn + on;
  U8 *ters_blob = NULL;
  U8 **ac_s = NULL;
  I64 *ac_l = NULL;
  I64 *ac_c = NULL;
  U8  *ac_r = NULL;
  try {
    PvSatirYer(yeni_nsat);
    if (geri_mi) PvYineleYer(pv_r_n + 1); else PvGeriYer(pv_u_n + 1);
    ters_blob = PvBlobPaketle(sat, nn);
    if (on > 0) {
      ac_s = MAlloc(on * 8);
      ac_l = MAlloc(on * 8);
      ac_c = MAlloc(on * 8);
      ac_r = MAlloc(on);
      PvBlobAc(blob, on, ac_s, ac_l, ac_c, ac_r);
    }
  } catch {
    if (ters_blob) Free(ters_blob);
    if (ac_s) Free(ac_s);
    if (ac_l) Free(ac_l);
    if (ac_c) Free(ac_c);
    if (ac_r) Free(ac_r);
    Fs->catch_except = FALSE;
    return;
  }

  I64 i;
  for (i = 0; i < nn; i++) if (pv_sat[sat + i]) Free(pv_sat[sat + i]);
  I64 kuyruk = pv_nsat - (sat + nn);
  if (kuyruk > 0 && nn != on) {
    MemCpy(pv_sat + sat + on, pv_sat + sat + nn, kuyruk * 8);
    MemCpy(pv_len + sat + on, pv_len + sat + nn, kuyruk * 8);
    MemCpy(pv_cap + sat + on, pv_cap + sat + nn, kuyruk * 8);
    MemCpy(pv_crlf + sat + on, pv_crlf + sat + nn, kuyruk);
  }
  for (i = 0; i < on; i++) {
    pv_sat[sat + i]  = ac_s[i];
    pv_len[sat + i]  = ac_l[i];
    pv_cap[sat + i]  = ac_c[i];
    pv_crlf[sat + i] = ac_r[i];
  }
  if (ac_s) Free(ac_s);
  if (ac_l) Free(ac_l);
  if (ac_c) Free(ac_c);
  if (ac_r) Free(ac_r);
  if (blob) Free(blob);

  pv_nsat = yeni_nsat;
  pv_son_nl = osnl;
  PvIsaretGuncelle(sat, nn, on);

  if (geri_mi) {
    pv_u_n--;
    I64 j = pv_r_n++;
    pv_r_grp[j] = grp; pv_r_sat[j] = sat; pv_r_on[j] = nn; pv_r_nn[j] = on;
    pv_r_cs[j] = as; pv_r_cb[j] = ab; pv_r_as[j] = cs; pv_r_ab[j] = cb;
    pv_r_osnl[j] = nsnl; pv_r_nsnl[j] = osnl; pv_r_veri[j] = ters_blob;
  } else {
    pv_r_n--;
    I64 j = pv_u_n++;
    pv_u_grp[j] = grp; pv_u_sat[j] = sat; pv_u_on[j] = nn; pv_u_nn[j] = on;
    pv_u_cs[j] = as; pv_u_cb[j] = ab; pv_u_as[j] = cs; pv_u_ab[j] = cb;
    pv_u_osnl[j] = nsnl; pv_u_nsnl[j] = osnl; pv_u_veri[j] = ters_blob;
  }
  pv_csat = cs;
  pv_cb = cb;
  pv_kurt_deg = 1;
  pv_kirli = 1;
}

U0 PvGeriAl(I64 say)
{
  if (pv_u_n == 0) {
    PvIleti("En eski değişiklikte");
    return;
  }
  I64 k;
  for (k = 0; k < say && pv_u_n > 0; k++) {
    I64 g = pv_u_grp[pv_u_n - 1];
    while (pv_u_n > 0 && pv_u_grp[pv_u_n - 1] == g) PvUygulaFark(1);
  }
  PvImlecDuzelt(0);
  pv_hedef_x = PvSutunX(pv_csat, pv_cb);
}

U0 PvYinele(I64 say)
{
  if (pv_r_n == 0) {
    PvIleti("En yeni değişiklikte");
    return;
  }
  I64 k;
  for (k = 0; k < say && pv_r_n > 0; k++) {
    I64 g = pv_r_grp[pv_r_n - 1];
    while (pv_r_n > 0 && pv_r_grp[pv_r_n - 1] == g) PvUygulaFark(0);
  }
  PvImlecDuzelt(0);
  pv_hedef_x = PvSutunX(pv_csat, pv_cb);
}

// ============================================================
// Dosya İşlemleri ve Kurtarma Dosyası
// ============================================================

U0 PvTamponBosalt()
{
  I64 i;
  for (i = 0; i < pv_nsat; i++) {
    if (pv_sat[i]) Free(pv_sat[i]);
    pv_sat[i] = NULL;
  }
  pv_nsat = 0;
  PvGeriAlTemizle;
  for (i = 0; i < 26; i++) pv_mk_var[i] = 0;
}

U0 PvBosTamponKur()
{
  PvSatirYer(64);
  I64 cap = 0;
  pv_sat[0] = PvSatirKopya(NULL, 0, &cap);
  pv_len[0] = 0;
  pv_cap[0] = cap;
  pv_crlf[0] = 0;
  pv_nsat = 1;
  pv_son_nl = 1;
  pv_tek_nl = 0;
  pv_dos_eol = 0;
  pv_csat = 0;
  pv_cb = 0;
  pv_hedef_x = 0;
  pv_ust = 0;
  pv_sol = 0;
  pv_kayit_u = 0;
}

// Dosya uzantısı .HC / .hc mi?
I64 PvHcMi(U8 *yol)
{
  I64 n = StrLen(yol);
  if (n < 3) return 0;
  U8 a = yol[n - 3], b = yol[n - 2], c = yol[n - 1];
  if (a != '.') return 0;
  if ((b == 'H' || b == 'h') && (c == 'C' || c == 'c')) return 1;
  return 0;
}

// Pencere başlığını güncelle
U0 PvBaslikGuncelle()
{
  U8 ad[64];
  I64 i = 0, k = 0;
  U8 *p = pv_yol;
  if (!p[0]) p = "[Yeni]";
  U8 *on = "pvim - ";
  while (on[k]) {
    ad[i++] = on[k++];
  }
  k = 0;
  while (p[k] && i < 60) {
    ad[i++] = p[k++];
  }
  ad[i] = 0;
  WinTitle(ad);
}

// Ham bayt dizisini satırlara ayırıp tampona yükler. İkili (NUL) ise 0 döndürür.
I64 PvHamYukle(U8 *ham, I64 n)
{
  I64 i, nsat = 1;
  // Tek geçişte NUL denetimi ve satır sayımı
  for (i = 0; i < n; i++) {
    U8 c = ham[i];
    if (c == 0) return 0;
    if (c == 10) nsat++;
  }
  // Dosya sonunda \n varsa son boş parça ayrı satır sayılmaz
  I64 son_nl = 0, tek_nl = 0;
  if (n > 0 && ham[n - 1] == 10) {
    son_nl = 1;
    nsat--;
    if (nsat < 1) nsat = 1;
    if (n == 1 || (n == 2 && ham[0] == 13)) tek_nl = 1;
  }

  PvTamponBosalt;
  if (n == 0) {
    PvBosTamponKur;
    return 1;
  }

  PvSatirYer(nsat + 32);
  I64 bas = 0, sat = 0, dos_say = 0;
  for (i = 0; i <= n; i++) {
    if (i == n || ham[i] == 10) {
      if (i == n && son_nl) break;
      I64 son = i, crlf = 0;
      if (son > bas && ham[son - 1] == 13 && i < n) {
        son--;
        crlf = 1;
        dos_say++;
      }
      I64 l = son - bas, cap = 0;
      pv_sat[sat]  = PvSatirKopya(ham + bas, l, &cap);
      pv_len[sat]  = l;
      pv_cap[sat]  = cap;
      pv_crlf[sat] = crlf;
      sat++;
      bas = i + 1;
    }
  }
  if (sat == 0) {
    I64 cap = 0;
    pv_sat[0] = PvSatirKopya(NULL, 0, &cap);
    pv_len[0] = 0;
    pv_cap[0] = cap;
    pv_crlf[0] = (n == 2 && ham[0] == 13);
    sat = 1;
  }
  pv_nsat = sat;
  pv_son_nl = son_nl;
  pv_tek_nl = tek_nl;
  pv_dos_eol = (dos_say > sat / 2);
  pv_csat = 0;
  pv_cb = 0;
  pv_hedef_x = 0;
  pv_ust = 0;
  pv_sol = 0;
  pv_kayit_u = 0;
  return 1;
}

U0 PvYolAyarla(U8 *yol)
{
  I64 i = 0;
  if (yol) {
    while (yol[i] && i < 511) {
      pv_yol[i] = yol[i];
      i++;
    }
  }
  pv_yol[i] = 0;
  pv_hc = PvHcMi(pv_yol);
  PvBaslikGuncelle;
}

// Dosyayı açar; başarılıysa 1, ikili ya da klasörse 0 döndürür
I64 PvDosyaAc(U8 *yol)
{
  if (!yol || !yol[0]) {
    PvTamponBosalt;
    PvBosTamponKur;
    PvYolAyarla("");
    pv_yeni = 1;
    PvIleti("[Yeni]");
    return 1;
  }
  if (IsDir(yol)) {
    PvHata("Bu bir klasör");
    return 0;
  }
  if (!FileExists(yol)) {
    PvTamponBosalt;
    PvBosTamponKur;
    PvYolAyarla(yol);
    pv_yeni = 1;
    PvIleti("[Yeni dosya]");
    return 1;
  }
  I64 boy = FileSize(yol);
  if (boy < 0) {
    PvHata("Dosya okunamadı");
    return 0;
  }
  U8 *ham = NULL;
  if (boy > 0) {
    ham = FileRead(yol);
    if (!ham) {
      PvHata("Dosya okunamadı");
      return 0;
    }
  }
  I64 ok = 1;
  if (boy == 0) {
    PvTamponBosalt;
    PvBosTamponKur;
  } else {
    ok = PvHamYukle(ham, boy);
    Free(ham);
  }
  if (!ok) {
    PvHata("İkili dosya (NUL) açılamaz");
    return 0;
  }
  PvYolAyarla(yol);
  pv_yeni = 0;
  U8 msg[96];
  U8 num[24];
  I64 m = 0, k = 0;
  PvSayiYaz(num, pv_nsat);
  while (num[k]) msg[m++] = num[k++];
  U8 *ek = " satır açıldı";
  k = 0;
  while (ek[k]) msg[m++] = ek[k++];
  msg[m] = 0;
  PvIleti(msg);
  return 1;
}

// Tamponu tek düz bayt dizisine birleştirir (çağıran Free ile bırakmalı)
U8 *PvTamponBirlestir(I64 *out_n)
{
  // Boş tampon: 0 bayt (yalnız dosya tek \n idiyse koru)
  if (pv_nsat == 1 && pv_len[0] == 0 && !pv_tek_nl) {
    U8 *bos = MAlloc(1);
    bos[0] = 0;
    *out_n = 0;
    return bos;
  }
  I64 i, top = 0;
  for (i = 0; i < pv_nsat; i++) {
    top += pv_len[i];
    if (i < pv_nsat - 1 || pv_son_nl) {
      top += 1 + pv_crlf[i];
    }
  }
  U8 *buf = MAlloc(top + 1);
  I64 pos = 0;
  for (i = 0; i < pv_nsat; i++) {
    I64 l = pv_len[i];
    if (l > 0) {
      MemCpy(buf + pos, pv_sat[i], l);
      pos += l;
    }
    if (i < pv_nsat - 1 || pv_son_nl) {
      if (pv_crlf[i]) buf[pos++] = 13;
      buf[pos++] = 10;
    }
  }
  buf[pos] = 0;
  *out_n = pos;
  return buf;
}

U0 PvKurtarmaSil()
{
  if (pv_kurt_yazildi) {
    Del(pv_kurt_yol);
    pv_kurt_yazildi = 0;
  }
  pv_kurt_deg = 0;
}

U0 PvKurtarmaYaz()
{
  I64 n = 0;
  U8 *metin = NULL;
  U8 *hepsi = NULL;
  U8 *yol = NULL;
  try {
    metin = PvTamponBirlestir(&n);
    // Tam yol: kurtarma başka bir klasörden de açılabilir.
    if (pv_yol[0] && pv_yol[0] != '/') {
      U8 *kls = DirGet;
      yol = StrPrint("%s/%s", kls, pv_yol);
      Free(kls);
    } else {
      yol = StrPrint("%s", pv_yol);
    }
    I64 yn = StrLen(yol);
    I64 bas_n = 7 + yn + 1;   // "#PVIM1 " + yol + "\n"
    hepsi = MAlloc(bas_n + n + 1);
    MemCpy(hepsi, "#PVIM1 ", 7);
    if (yn > 0) MemCpy(hepsi + 7, yol, yn);
    hepsi[7 + yn] = 10;
    if (n > 0) MemCpy(hepsi + bas_n, metin, n);
    if (FileWrite(pv_kurt_yol, hepsi, bas_n + n) == bas_n + n) {
      pv_kurt_yazildi = 1;
      pv_kurt_deg = 0;
    }
  } catch {
    // Kurtarma yazımı başarısızsa sessizce sürdür
  }
  if (metin) Free(metin);
  if (hepsi) Free(hepsi);
  if (yol) Free(yol);
  pv_kurt_zaman = Ticks;
}

I64 PvKurtarmaYukle()
{
  I64 boy = FileSize(pv_kurt_yol);
  if (boy < 8) return 0;
  U8 *ham = FileRead(pv_kurt_yol);
  if (!ham) return 0;
  // İlk satır: #PVIM1 <yol>\n
  I64 nl = 0;
  while (nl < boy && ham[nl] != 10) nl++;
  U8 eski_yol[512];
  I64 ey = 0, i;
  if (nl >= 7 && ham[0] == '#' && ham[1] == 'P' && ham[2] == 'V'
      && ham[3] == 'I' && ham[4] == 'M' && ham[5] == '1' && ham[6] == ' ') {
    for (i = 7; i < nl && ey < 511; i++) eski_yol[ey++] = ham[i];
  }
  eski_yol[ey] = 0;
  I64 bas = nl + 1;
  if (bas > boy) bas = boy;
  I64 ok = PvHamYukle(ham + bas, boy - bas);
  Free(ham);
  if (!ok) return 0;
  if (ey > 0) PvYolAyarla(eski_yol);
  else if (pv_acilacak[0]) PvYolAyarla(pv_acilacak);
  else PvYolAyarla("");
  pv_yeni = (pv_yol[0] == 0);
  pv_kayit_u = -1;      // değiştirilmiş olarak işaretle [+]
  pv_kurt_yazildi = 1;
  pv_kurt_deg = 0;
  pv_kurt_zaman = Ticks;
  PvIleti("Kurtarma dosyası açıldı");
  return 1;
}

// Dosyaya yazar; başarılıysa 1, hata olursa 0 döndürür ve [+] korunur
I64 PvDosyaYaz(U8 *hedef)
{
  U8 *yol = hedef;
  if (!yol || !yol[0]) yol = pv_yol;
  if (!yol[0]) {
    PvHata("Dosya adı yok (:w ad)");
    return 0;
  }
  if (IsDir(yol)) {
    PvHata("Yazılamadı: bu bir klasör");
    return 0;
  }
  I64 n = 0;
  U8 *buf = PvTamponBirlestir(&n);
  I64 yaz = FileWrite(yol, buf, n);
  Free(buf);
  if (yaz != n) {
    PvHata("Yazılamadı!");
    return 0;
  }
  if (hedef && hedef[0] && (!pv_yol[0] || StrCmp(hedef, pv_yol) == 0)) {
    PvYolAyarla(hedef);
  }
  pv_yeni = 0;
  pv_kayit_u = pv_u_n;
  PvKurtarmaSil;
  U8 msg[96], num[24];
  I64 m = 0, k = 0;
  PvSayiYaz(num, pv_nsat);
  while (num[k]) msg[m++] = num[k++];
  U8 *ek = " satır yazıldı";
  k = 0;
  while (ek[k]) msg[m++] = ek[k++];
  msg[m] = 0;
  PvIleti(msg);
  return 1;
}

// ============================================================
// İmleç Düzeltme, Kayıt Defteri ve Yapıştırma
// ============================================================

U0 PvImlecDuzelt(I64 ekle_mi)
{
  if (pv_nsat < 1) pv_nsat = 1;
  if (pv_ust >= pv_nsat) pv_ust = pv_nsat - 1;
  if (pv_ust < 0) pv_ust = 0;
  if (pv_csat < 0) pv_csat = 0;
  if (pv_csat >= pv_nsat) pv_csat = pv_nsat - 1;
  I64 len = pv_len[pv_csat];
  if (len <= 0) {
    pv_cb = 0;
    return;
  }
  if (pv_cb < 0) pv_cb = 0;
  if (ekle_mi) {
    if (pv_cb > len) pv_cb = len;
  } else {
    if (pv_cb >= len) pv_cb = PvUtfPrev(pv_sat[pv_csat], len);
  }
  // Devam baytının ortasında kaldıysak başlangıca çek
  if (pv_cb > 0 && pv_cb < len && (pv_sat[pv_csat][pv_cb] & 0xC0) == 0x80) {
    pv_cb = PvUtfPrev(pv_sat[pv_csat], pv_cb);
  }
}

U0 PvRegTemizle()
{
  I64 i;
  for (i = 0; i < pv_reg_n; i++) {
    if (pv_reg_s[i]) Free(pv_reg_s[i]);
    pv_reg_s[i] = NULL;
  }
  pv_reg_n = 0;
}

U0 PvRegYer(I64 gerek)
{
  if (gerek <= pv_reg_cap) return;
  I64 nc = pv_reg_cap;
  if (nc < 16) nc = 16;
  while (nc < gerek) nc *= 2;
  U8 **ns = NULL;
  I64 *nl = NULL;
  try {
    ns = MAlloc(nc * 8);
    nl = MAlloc(nc * 8);
  } catch {
    if (ns) Free(ns);
    if (nl) Free(nl);
    Fs->catch_except = FALSE;
    return;
  }
  if (pv_reg_n > 0) {
    MemCpy(ns, pv_reg_s, pv_reg_n * 8);
    MemCpy(nl, pv_reg_l, pv_reg_n * 8);
  }
  if (pv_reg_s) Free(pv_reg_s);
  if (pv_reg_l) Free(pv_reg_l);
  pv_reg_s = ns;
  pv_reg_l = nl;
  pv_reg_cap = nc;
}

// Satır aralığını [s1..s2] (dahil) satır bazlı olarak kayıt defterine alır
U0 PvRegAlSatir(I64 s1, I64 s2)
{
  if (s1 > s2) { I64 t = s1; s1 = s2; s2 = t; }
  I64 n = s2 - s1 + 1, i;
  PvRegTemizle;
  PvRegYer(n);
  for (i = 0; i < n; i++) {
    I64 l = pv_len[s1 + i], cap = 0;
    pv_reg_s[i] = PvSatirKopya(pv_sat[s1 + i], l, &cap);
    pv_reg_l[i] = l;
    pv_reg_n = i + 1;
  }
  pv_reg_sat = 1;
}

// Karakter aralığını [(s1,b1) .. (s2,b2)) (b2 hariç) kayıt defterine alır
U0 PvRegAlAralik(I64 s1, I64 b1, I64 s2, I64 b2)
{
  if (s1 > s2 || (s1 == s2 && b1 > b2)) {
    I64 ts = s1, tb = b1;
    s1 = s2; b1 = b2; s2 = ts; b2 = tb;
  }
  I64 n = s2 - s1 + 1, i;
  PvRegTemizle;
  PvRegYer(n);
  for (i = 0; i < n; i++) {
    I64 sat = s1 + i;
    I64 bas = 0, son = pv_len[sat];
    if (i == 0) bas = b1;
    if (i == n - 1) son = b2;
    if (bas > pv_len[sat]) bas = pv_len[sat];
    if (son > pv_len[sat]) son = pv_len[sat];
    if (son < bas) son = bas;
    I64 l = son - bas, cap = 0;
    pv_reg_s[i] = PvSatirKopya(pv_sat[sat] + bas, l, &cap);
    pv_reg_l[i] = l;
    pv_reg_n = i + 1;
  }
  pv_reg_sat = 0;
}

// İlk boşluk olmayan karakterin bayt konumu (^)
I64 PvIlkDolu(I64 sat)
{
  U8 *s = pv_sat[sat];
  I64 len = pv_len[sat], i = 0;
  while (i < len && (s[i] == ' ' || s[i] == 9)) i++;
  if (i >= len && len > 0) return PvUtfPrev(s, len);
  return i;
}

// Yapıştır: sonra=1 (p), sonra=0 (P)
U0 PvYapistir(I64 sonra, I64 say)
{
  if (pv_reg_n <= 0) return;
  if (say < 1) say = 1;
  I64 g = PvGrupBasla;
  I64 i, k;
  if (pv_reg_sat) {
    I64 top = pv_reg_n * say;
    I64 yer = pv_csat + sonra;
    U8 **ys = MAlloc(top * 8);
    I64 *yl = MAlloc(top * 8);
    I64 *yc = MAlloc(top * 8);
    U8  *yr = MAlloc(top);
    I64 idx = 0;
    try {
      for (k = 0; k < say; k++) {
        for (i = 0; i < pv_reg_n; i++) {
          I64 cap = 0;
          ys[idx] = PvSatirKopya(pv_reg_s[i], pv_reg_l[i], &cap);
          yl[idx] = pv_reg_l[i];
          yc[idx] = cap;
          yr[idx] = pv_dos_eol;
          idx++;
        }
      }
    } catch {
      for (i = 0; i < idx; i++) Free(ys[i]);
      Free(ys); Free(yl); Free(yc); Free(yr);
      PvGrupBitir(g);
      Fs->catch_except = FALSE;
      return;
    }
    PvDegistir(yer, 0, ys, yl, yc, yr, top, yer, 0);
    Free(ys); Free(yl); Free(yc); Free(yr);
    pv_cb = PvIlkDolu(pv_csat);
  } else {
    // Karakter bazlı yapıştırma
    I64 sat = pv_csat;
    I64 ek = pv_cb;
    if (sonra && pv_len[sat] > 0) {
      ek += PvUtfLen(pv_sat[sat], pv_len[sat], ek);
    }
    if (pv_reg_n == 1) {
      I64 pl = pv_reg_l[0];
      I64 nlen = pv_len[sat] + pl * say, cap = 0;
      U8 *ns = PvSatirKopya(NULL, nlen, &cap);
      if (ek > 0) MemCpy(ns, pv_sat[sat], ek);
      I64 pos = ek;
      for (k = 0; k < say; k++) {
        if (pl > 0) {
          MemCpy(ns + pos, pv_reg_s[0], pl);
          pos += pl;
        }
      }
      I64 sag = pv_len[sat] - ek;
      if (sag > 0) MemCpy(ns + pos, pv_sat[sat] + ek, sag);
      ns[nlen] = 0;
      I64 acb = pos;
      if (acb > ek) acb = PvUtfPrev(ns, acb);
      PvSatirGuncelle(sat, ns, nlen, cap, acb);
    } else {
      // Çok satırlı karakter bazlı yapıştırma
      I64 top = (pv_reg_n - 1) * say + 1;
      U8 **ys = MAlloc(top * 8);
      I64 *yl = MAlloc(top * 8);
      I64 *yc = MAlloc(top * 8);
      U8  *yr = MAlloc(top);
      I64 idx = 0, acb = 0;
      U8 *on = pv_sat[sat];
      I64 sag_n = pv_len[sat] - ek;
      try {
        // İlk satır: önek + reg[0]
        I64 l0 = ek + pv_reg_l[0], cap0 = 0;
        ys[0] = PvSatirKopya(NULL, l0, &cap0);
        if (ek > 0) MemCpy(ys[0], on, ek);
        if (pv_reg_l[0] > 0) MemCpy(ys[0] + ek, pv_reg_s[0], pv_reg_l[0]);
        ys[0][l0] = 0;
        yl[0] = l0; yc[0] = cap0; yr[0] = pv_crlf[sat];
        idx = 1;
        for (k = 0; k < say; k++) {
          for (i = 1; i < pv_reg_n - 1; i++) {
            I64 cap = 0;
            ys[idx] = PvSatirKopya(pv_reg_s[i], pv_reg_l[i], &cap);
            yl[idx] = pv_reg_l[i]; yc[idx] = cap; yr[idx] = pv_dos_eol;
            idx++;
          }
          I64 son_l = pv_reg_l[pv_reg_n - 1];
          if (k + 1 < say) {
            I64 ml = son_l + pv_reg_l[0], cap = 0;
            ys[idx] = PvSatirKopya(NULL, ml, &cap);
            if (son_l > 0) MemCpy(ys[idx], pv_reg_s[pv_reg_n - 1], son_l);
            if (pv_reg_l[0] > 0) MemCpy(ys[idx] + son_l, pv_reg_s[0], pv_reg_l[0]);
            ys[idx][ml] = 0;
            yl[idx] = ml; yc[idx] = cap; yr[idx] = pv_dos_eol;
            idx++;
          } else {
            I64 ml = son_l + sag_n, cap = 0;
            ys[idx] = PvSatirKopya(NULL, ml, &cap);
            if (son_l > 0) MemCpy(ys[idx], pv_reg_s[pv_reg_n - 1], son_l);
            if (sag_n > 0) MemCpy(ys[idx] + son_l, on + ek, sag_n);
            ys[idx][ml] = 0;
            yl[idx] = ml; yc[idx] = cap; yr[idx] = pv_crlf[sat];
            acb = son_l;
            if (acb > 0) acb = PvUtfPrev(ys[idx], acb);
            idx++;
          }
        }
      } catch {
        for (i = 0; i < idx; i++) Free(ys[i]);
        Free(ys); Free(yl); Free(yc); Free(yr);
        PvGrupBitir(g);
        Fs->catch_except = FALSE;
        return;
      }
      PvDegistir(sat, 1, ys, yl, yc, yr, top, sat + top - 1, acb);
      Free(ys); Free(yl); Free(yc); Free(yr);
    }
  }
  PvGrupBitir(g);
  PvImlecDuzelt(0);
  pv_hedef_x = PvSutunX(pv_csat, pv_cb);
}

// ============================================================
// Hareketler (Motions) ve Metin Nesneleri (Text Objects)
// ============================================================

I64 PvSinifTur(I64 cp, I64 buyuk)
{
  if (cp == ' ' || cp == 9) return 0;
  if (buyuk) return 1;
  return PvSinif(cp);
}

// w / W hareketi (op_mi: 1 ise son adımda satır sonunda durur)
U0 PvWordIleri(I64 say, I64 buyuk, I64 op_mi, I64 *os, I64 *ob)
{
  I64 sat = pv_csat, b = pv_cb, k;
  for (k = 0; k < say; k++) {
    I64 len = pv_len[sat];
    if (len == 0 || b >= len) {
      if (sat + 1 < pv_nsat) {
        sat++;
        b = 0;
        len = pv_len[sat];
        while (b < len && (pv_sat[sat][b] == ' ' || pv_sat[sat][b] == 9)) b++;
      }
    } else {
      I64 c0 = PvSinifTur(PvUtfCoz(pv_sat[sat], len, b), buyuk);
      if (c0 != 0) {
        while (b < len && PvSinifTur(PvUtfCoz(pv_sat[sat], len, b), buyuk) == c0) {
          b += PvUtfLen(pv_sat[sat], len, b);
        }
      }
      while (b < len && (pv_sat[sat][b] == ' ' || pv_sat[sat][b] == 9)) b++;
      if (b >= len) {
        if (op_mi && k == say - 1) {
          b = len;
        } else if (sat + 1 < pv_nsat) {
          sat++;
          b = 0;
          len = pv_len[sat];
          while (b < len && (pv_sat[sat][b] == ' ' || pv_sat[sat][b] == 9)) b++;
        } else if (!op_mi && len > 0) {
          b = PvUtfPrev(pv_sat[sat], len);
        }
      }
    }
  }
  *os = sat;
  *ob = b;
}

// b / B hareketi
U0 PvWordGeri(I64 say, I64 buyuk, I64 *os, I64 *ob)
{
  I64 sat = pv_csat, b = pv_cb, k;
  for (k = 0; k < say; k++) {
    if (b == 0) {
      if (sat == 0) break;
      sat--;
      b = pv_len[sat];
      if (b == 0) {
        // Boş satır duraktır
      } else {
        b = PvUtfPrev(pv_sat[sat], b);
        while (b > 0 && (pv_sat[sat][b] == ' ' || pv_sat[sat][b] == 9)) {
          b = PvUtfPrev(pv_sat[sat], b);
        }
        if (pv_sat[sat][b] == ' ' || pv_sat[sat][b] == 9) {
          // Tümü boşluk olan satırda başa in
        } else {
          I64 cl = PvSinifTur(PvUtfCoz(pv_sat[sat], pv_len[sat], b), buyuk);
          while (b > 0) {
            I64 p = PvUtfPrev(pv_sat[sat], b);
            if (PvSinifTur(PvUtfCoz(pv_sat[sat], pv_len[sat], p), buyuk) != cl) break;
            b = p;
          }
        }
      }
    } else {
      b = PvUtfPrev(pv_sat[sat], b);
      while (b > 0 && (pv_sat[sat][b] == ' ' || pv_sat[sat][b] == 9)) {
        b = PvUtfPrev(pv_sat[sat], b);
      }
      if (b == 0 && (pv_sat[sat][0] == ' ' || pv_sat[sat][0] == 9)) {
        // Satır başına kadar boşluktu; önceki satıra geç
        if (sat > 0) {
          sat--;
          b = pv_len[sat];
          if (b > 0) {
            b = PvUtfPrev(pv_sat[sat], b);
            while (b > 0 && (pv_sat[sat][b] == ' ' || pv_sat[sat][b] == 9)) {
              b = PvUtfPrev(pv_sat[sat], b);
            }
            I64 cl = PvSinifTur(PvUtfCoz(pv_sat[sat], pv_len[sat], b), buyuk);
            if (cl != 0) {
              while (b > 0) {
                I64 p = PvUtfPrev(pv_sat[sat], b);
                if (PvSinifTur(PvUtfCoz(pv_sat[sat], pv_len[sat], p), buyuk) != cl) break;
                b = p;
              }
            }
          }
        }
      } else {
        I64 cl = PvSinifTur(PvUtfCoz(pv_sat[sat], pv_len[sat], b), buyuk);
        while (b > 0) {
          I64 p = PvUtfPrev(pv_sat[sat], b);
          if (PvSinifTur(PvUtfCoz(pv_sat[sat], pv_len[sat], p), buyuk) != cl) break;
          b = p;
        }
      }
    }
  }
  *os = sat;
  *ob = b;
}

// e / E hareketi (kapsayıcı: sözcüğün son karakterine gider)
U0 PvWordSon(I64 say, I64 buyuk, I64 *os, I64 *ob)
{
  I64 sat = pv_csat, b = pv_cb, k;
  for (k = 0; k < say; k++) {
    I64 len = pv_len[sat];
    if (len > 0 && b < len) b += PvUtfLen(pv_sat[sat], len, b);
    // Boşlukları ve satır sonlarını atla
    while (sat < pv_nsat) {
      len = pv_len[sat];
      while (b < len && (pv_sat[sat][b] == ' ' || pv_sat[sat][b] == 9)) b++;
      if (b < len) break;
      if (sat + 1 >= pv_nsat) {
        if (len > 0) b = PvUtfPrev(pv_sat[sat], len);
        *os = sat; *ob = b;
        return;
      }
      sat++;
      b = 0;
    }
    len = pv_len[sat];
    I64 cl = PvSinifTur(PvUtfCoz(pv_sat[sat], len, b), buyuk);
    while (b < len) {
      I64 nb = b + PvUtfLen(pv_sat[sat], len, b);
      if (nb >= len || PvSinifTur(PvUtfCoz(pv_sat[sat], len, nb), buyuk) != cl) break;
      b = nb;
    }
  }
  *os = sat;
  *ob = b;
}

// % eşleşen parantez bulma
I64 PvEslesenParantez(I64 *os, I64 *ob)
{
  I64 sat = pv_csat, len = pv_len[sat], b = pv_cb;
  U8 *s = pv_sat[sat];
  I64 c = 0;
  // Önce imleçte ya da satırda ileride parantez ara
  while (b < len) {
    U8 ch = s[b];
    if (ch == '(' || ch == ')' || ch == '[' || ch == ']' || ch == '{' || ch == '}') {
      c = ch;
      break;
    }
    b++;
  }
  if (!c) return 0;
  I64 es = 0, yon = 1;
  if (c == '(') { es = ')'; yon = 1; }
  else if (c == ')') { es = '('; yon = -1; }
  else if (c == '[') { es = ']'; yon = 1; }
  else if (c == ']') { es = '['; yon = -1; }
  else if (c == '{') { es = '}'; yon = 1; }
  else if (c == '}') { es = '{'; yon = -1; }

  I64 der = 1;
  if (yon == 1) {
    b++;
    while (sat < pv_nsat) {
      s = pv_sat[sat]; len = pv_len[sat];
      while (b < len) {
        if (s[b] == c) der++;
        else if (s[b] == es) {
          der--;
          if (der == 0) { *os = sat; *ob = b; return 1; }
        }
        b++;
      }
      sat++;
      b = 0;
    }
  } else {
    b--;
    while (sat >= 0) {
      s = pv_sat[sat];
      while (b >= 0) {
        if (s[b] == c) der++;
        else if (s[b] == es) {
          der--;
          if (der == 0) { *os = sat; *ob = b; return 1; }
        }
        b--;
      }
      sat--;
      if (sat >= 0) b = pv_len[sat] - 1;
    }
  }
  return 0;
}

// Satır içinde f/F/t/T araması (tur: 5=f 6=F 7=t 8=T). Bulursa 1 döndürür.
I64 PvSatirdaBul(I64 tur, I64 cp, I64 say, I64 *ob)
{
  U8 *s = pv_sat[pv_csat];
  I64 len = pv_len[pv_csat], b = pv_cb, k;
  if (len == 0) return 0;
  if (tur == 5 || tur == 7) {
    // İleri
    I64 p = b + PvUtfLen(s, len, b);
    I64 bul = -1;
    for (k = 0; k < say; k++) {
      I64 bulundu = 0;
      while (p < len) {
        I64 u = PvUtfLen(s, len, p);
        if (PvUtfCoz(s, len, p) == cp) {
          bul = p;
          p += u;
          bulundu = 1;
          break;
        }
        p += u;
      }
      if (!bulundu) return 0;
    }
    if (tur == 7) bul = PvUtfPrev(s, bul);
    *ob = bul;
    return 1;
  } else {
    // Geri
    I64 p = b;
    I64 bul = -1;
    for (k = 0; k < say; k++) {
      I64 bulundu = 0;
      while (p > 0) {
        p = PvUtfPrev(s, p);
        if (PvUtfCoz(s, len, p) == cp) {
          bul = p;
          bulundu = 1;
          break;
        }
      }
      if (!bulundu) return 0;
    }
    if (tur == 8) bul += PvUtfLen(s, len, bul);
    *ob = bul;
    return 1;
  }
}

// Paragraf hareketi: { (yon=-1) ve } (yon=1)
I64 PvParagraf(I64 yon, I64 say)
{
  I64 sat = pv_csat, k;
  for (k = 0; k < say; k++) {
    if (yon < 0) {
      if (sat > 0) sat--;
      while (sat > 0 && pv_len[sat] == 0) sat--;
      while (sat > 0 && pv_len[sat] > 0) sat--;
    } else {
      if (sat + 1 < pv_nsat) sat++;
      while (sat + 1 < pv_nsat && pv_len[sat] == 0) sat++;
      while (sat + 1 < pv_nsat && pv_len[sat] > 0) sat++;
    }
  }
  return sat;
}

// Metin nesnesi aralığı hesaplar: [(s1,b1) .. (s2,b2)) (b2 hariç).
// 1: geçerli aralık, 2: boş iç aralık (ci"" / ci()), 0: bulunamadı.
I64 PvMetinNesne(I64 ic, I64 tur, I64 *s1, I64 *b1, I64 *s2, I64 *b2)
{
  I64 sat = pv_csat, len = pv_len[sat], b = pv_cb;
  U8 *s = pv_sat[sat];
  if (tur == 'w') {
    if (len == 0) return 0;
    I64 cl = PvSinif(PvUtfCoz(s, len, b));
    I64 p1 = b, p2 = b;
    while (p1 > 0) {
      I64 pr = PvUtfPrev(s, p1);
      if (PvSinif(PvUtfCoz(s, len, pr)) != cl) break;
      p1 = pr;
    }
    while (p2 < len) {
      if (PvSinif(PvUtfCoz(s, len, p2)) != cl) break;
      p2 += PvUtfLen(s, len, p2);
    }
    if (!ic) {
      if (cl == 0) {
        if (p2 < len) {
          I64 cl2 = PvSinif(PvUtfCoz(s, len, p2));
          while (p2 < len && PvSinif(PvUtfCoz(s, len, p2)) == cl2) {
            p2 += PvUtfLen(s, len, p2);
          }
        }
      } else {
        I64 t2 = p2;
        while (t2 < len && (s[t2] == ' ' || s[t2] == 9)) t2++;
        if (t2 > p2) {
          p2 = t2;
        } else {
          while (p1 > 0 && (s[p1 - 1] == ' ' || s[p1 - 1] == 9)) p1--;
        }
      }
    }
    *s1 = sat; *b1 = p1; *s2 = sat; *b2 = p2;
    return 1;
  }
  if (tur == '"' || tur == 39) {
    // Tırnak çifti aynı satırda aranır
    I64 i = 0, q1 = -1, q2 = -1;
    while (i < len) {
      if (s[i] == tur) {
        // Kapanış tırnağını bul
        I64 j = i + 1;
        while (j < len && s[j] != tur) {
          if (s[j] == '\\' && j + 1 < len) j += 2;
          else j++;
        }
        if (j < len) {
          if (b >= i && b <= j) {
            q1 = i; q2 = j;
            break;
          }
          if (i > b && q1 < 0) {
            q1 = i; q2 = j;
            break;
          }
          i = j + 1;
        } else {
          break;
        }
      } else {
        i++;
      }
    }
    if (q1 < 0) return 0;
    *s1 = sat; *s2 = sat;
    if (ic) {
      *b1 = q1 + 1;
      *b2 = q2;
      if (*b1 == *b2) return 2;
    } else {
      *b1 = q1;
      *b2 = q2 + 1;
    }
    return 1;
  }
  // Parantez / süslü / köşeli parantez nesneleri (çok satırlı)
  I64 ac = 0, kap = 0;
  if (tur == '(' || tur == ')') { ac = '('; kap = ')'; }
  else if (tur == '{' || tur == '}') { ac = '{'; kap = '}'; }
  else if (tur == '[' || tur == ']') { ac = '['; kap = ']'; }
  if (!ac) return 0;

  I64 as = -1, ab = -1, ks = -1, kb = -1;
  if (len > 0 && s[b] == ac) {
    as = sat; ab = b;
  } else {
    // Geriye doğru eşleşmemiş açılış ara
    I64 ts = sat, tb = b, der = 0;
    if (len > 0 && s[b] == kap) tb = b - 1;
    while (ts >= 0) {
      U8 *ls = pv_sat[ts];
      while (tb >= 0) {
        if (ls[tb] == kap) der++;
        else if (ls[tb] == ac) {
          if (der == 0) { as = ts; ab = tb; break; }
          der--;
        }
        tb--;
      }
      if (as >= 0) break;
      ts--;
      if (ts >= 0) tb = pv_len[ts] - 1;
    }
    // İçinde değilsek satırda ilerideki ilk açılışı dene
    if (as < 0) {
      I64 j;
      for (j = b; j < len; j++) {
        if (s[j] == ac) { as = sat; ab = j; break; }
      }
    }
  }
  if (as < 0) return 0;
  // Eşleşen kapanışı ileriye doğru ara
  I64 ts = as, tb = ab + 1, der = 1;
  while (ts < pv_nsat) {
    U8 *ls = pv_sat[ts];
    I64 ll = pv_len[ts];
    while (tb < ll) {
      if (ls[tb] == ac) der++;
      else if (ls[tb] == kap) {
        der--;
        if (der == 0) { ks = ts; kb = tb; break; }
      }
      tb++;
    }
    if (ks >= 0) break;
    ts++;
    tb = 0;
  }
  if (ks < 0) return 0;
  if (ic) {
    *s1 = as; *b1 = ab + 1;
    *s2 = ks; *b2 = kb;
    if (*s1 == *s2 && *b1 == *b2) return 2;
  } else {
    *s1 = as; *b1 = ab;
    *s2 = ks; *b2 = kb + 1;
  }
  return 1;
}

// ============================================================
// İşleçler (Sil, Kopyala, Girinti, Birleştir, Harf Boyu, Değiştir)
// ============================================================

// Satır aralığını [s1..s2] siler (deg_mi=1 ise ilk satırın girintisiyle boş satır bırakır)
U0 PvSatirlariSil(I64 s1, I64 s2, I64 deg_mi)
{
  if (s1 > s2) { I64 t = s1; s1 = s2; s2 = t; }
  if (s1 < 0) s1 = 0;
  if (s2 >= pv_nsat) s2 = pv_nsat - 1;
  PvRegAlSatir(s1, s2);
  I64 n = s2 - s1 + 1;
  if (deg_mi) {
    // Girintiyi koru, ekleme moduna hazırla
    U8 *ilk = pv_sat[s1];
    I64 gl = 0;
    while (gl < pv_len[s1] && (ilk[gl] == ' ' || ilk[gl] == 9)) gl++;
    I64 cap = 0;
    U8 *ys[1]; I64 yl[1], yc[1]; U8 yr[1];
    ys[0] = PvSatirKopya(ilk, gl, &cap);
    yl[0] = gl; yc[0] = cap; yr[0] = pv_crlf[s1];
    PvDegistir(s1, n, ys, yl, yc, yr, 1, s1, gl);
    return;
  }
  if (n >= pv_nsat) {
    I64 cap = 0;
    U8 *ys[1]; I64 yl[1], yc[1]; U8 yr[1];
    ys[0] = PvSatirKopya(NULL, 0, &cap);
    yl[0] = 0; yc[0] = cap; yr[0] = pv_dos_eol;
    PvDegistir(0, pv_nsat, ys, yl, yc, yr, 1, 0, 0);
  } else {
    I64 asat = s1;
    if (asat >= pv_nsat - n) asat = pv_nsat - n - 1;
    if (asat < 0) asat = 0;
    PvDegistir(s1, n, NULL, NULL, NULL, NULL, 0, asat, 0);
    pv_cb = PvIlkDolu(pv_csat);
  }
}

// Karakter aralığını [(s1,b1) .. (s2,b2)) siler
U0 PvAralikSil(I64 s1, I64 b1, I64 s2, I64 b2, I64 satir_mi, I64 deg_mi)
{
  if (satir_mi) {
    PvSatirlariSil(s1, s2, deg_mi);
    return;
  }
  if (s1 > s2 || (s1 == s2 && b1 > b2)) {
    I64 ts = s1, tb = b1;
    s1 = s2; b1 = b2; s2 = ts; b2 = tb;
  }
  if (b1 > pv_len[s1]) b1 = pv_len[s1];
  if (b2 > pv_len[s2]) b2 = pv_len[s2];
  if (s1 == s2 && b1 == b2) {
    pv_csat = s1; pv_cb = b1;
    return;
  }
  PvRegAlAralik(s1, b1, s2, b2);
  I64 sag = pv_len[s2] - b2;
  I64 nlen = b1 + sag, cap = 0;
  U8 *ns = PvSatirKopya(NULL, nlen, &cap);
  if (b1 > 0) MemCpy(ns, pv_sat[s1], b1);
  if (sag > 0) MemCpy(ns + b1, pv_sat[s2] + b2, sag);
  ns[nlen] = 0;
  U8 *ys[1]; I64 yl[1], yc[1]; U8 yr[1];
  ys[0] = ns; yl[0] = nlen; yc[0] = cap; yr[0] = pv_crlf[s2];
  PvDegistir(s1, s2 - s1 + 1, ys, yl, yc, yr, 1, s1, b1);
  if (!deg_mi) PvImlecDuzelt(0);
}

// Girinti artır (saga=1: >) veya azalt (saga=0: <)
U0 PvGirinti(I64 s1, I64 s2, I64 saga, I64 say)
{
  if (s1 > s2) { I64 t = s1; s1 = s2; s2 = t; }
  if (s1 < 0) s1 = 0;
  if (s2 >= pv_nsat) s2 = pv_nsat - 1;
  I64 n = s2 - s1 + 1, i, k;
  I64 mik = pv_ts * say;
  U8 **ys = MAlloc(n * 8);
  I64 *yl = MAlloc(n * 8);
  I64 *yc = MAlloc(n * 8);
  U8  *yr = MAlloc(n);
  I64 idx = 0;
  try {
    for (i = 0; i < n; i++) {
      I64 sat = s1 + i, len = pv_len[sat], cap = 0;
      if (saga) {
        if (len == 0) {
          ys[idx] = PvSatirKopya(NULL, 0, &cap);
          yl[idx] = 0;
        } else {
          ys[idx] = PvSatirKopya(NULL, len + mik, &cap);
          for (k = 0; k < mik; k++) ys[idx][k] = ' ';
          MemCpy(ys[idx] + mik, pv_sat[sat], len);
          ys[idx][len + mik] = 0;
          yl[idx] = len + mik;
        }
      } else {
        I64 sil = 0, sut = 0;
        while (sil < len && sut < mik) {
          if (pv_sat[sat][sil] == ' ') { sil++; sut++; }
          else if (pv_sat[sat][sil] == 9) { sil++; sut += pv_ts; }
          else break;
        }
        I64 nl = len - sil;
        ys[idx] = PvSatirKopya(pv_sat[sat] + sil, nl, &cap);
        yl[idx] = nl;
      }
      yc[idx] = cap;
      yr[idx] = pv_crlf[sat];
      idx++;
    }
  } catch {
    for (i = 0; i < idx; i++) Free(ys[i]);
    Free(ys); Free(yl); Free(yc); Free(yr);
    Fs->catch_except = FALSE;
    return;
  }
  PvDegistir(s1, n, ys, yl, yc, yr, n, s1, 0);
  Free(ys); Free(yl); Free(yc); Free(yr);
  pv_cb = PvIlkDolu(pv_csat);
  pv_hedef_x = PvSutunX(pv_csat, pv_cb);
}

// Satırları birleştir (J)
U0 PvBirlestir(I64 s1, I64 s2)
{
  if (s1 > s2) { I64 t = s1; s1 = s2; s2 = t; }
  if (s2 >= pv_nsat) s2 = pv_nsat - 1;
  if (s1 >= s2) return;
  I64 i, top = pv_len[s1];
  for (i = s1 + 1; i <= s2; i++) {
    I64 bas = 0;
    while (bas < pv_len[i] && (pv_sat[i][bas] == ' ' || pv_sat[i][bas] == 9)) bas++;
    top += 1 + (pv_len[i] - bas);
  }
  I64 cap = 0;
  U8 *ns = PvSatirKopya(NULL, top, &cap);
  I64 pos = pv_len[s1];
  if (pos > 0) MemCpy(ns, pv_sat[s1], pos);
  I64 acb = pos;
  for (i = s1 + 1; i <= s2; i++) {
    I64 bas = 0;
    while (bas < pv_len[i] && (pv_sat[i][bas] == ' ' || pv_sat[i][bas] == 9)) bas++;
    I64 kal = pv_len[i] - bas;
    acb = pos;
    if (pos > 0 && kal > 0 && ns[pos - 1] != ' ' && ns[pos - 1] != 9) {
      ns[pos++] = ' ';
    }
    if (kal > 0) {
      MemCpy(ns + pos, pv_sat[i] + bas, kal);
      pos += kal;
    }
  }
  ns[pos] = 0;
  U8 *ys[1]; I64 yl[1], yc[1]; U8 yr[1];
  ys[0] = ns; yl[0] = pos; yc[0] = cap; yr[0] = pv_crlf[s2];
  PvDegistir(s1, s2 - s1 + 1, ys, yl, yc, yr, 1, s1, acb);
  PvImlecDuzelt(0);
  pv_hedef_x = PvSutunX(pv_csat, pv_cb);
}

// Harf boyu değiştir: tur=0 (~), tur=1 (küçük), tur=2 (büyük)
U0 PvHarfBoyu(I64 s1, I64 b1, I64 s2, I64 b2, I64 satir_mi, I64 tur)
{
  if (s1 > s2 || (s1 == s2 && b1 > b2)) {
    I64 ts = s1, tb = b1;
    s1 = s2; b1 = b2; s2 = ts; b2 = tb;
  }
  I64 n = s2 - s1 + 1, i;
  U8 **ys = MAlloc(n * 8);
  I64 *yl = MAlloc(n * 8);
  I64 *yc = MAlloc(n * 8);
  U8  *yr = MAlloc(n);
  I64 idx = 0, son_b = b1;
  try {
    for (i = 0; i < n; i++) {
      I64 sat = s1 + i, len = pv_len[sat];
      I64 bas = 0, son = len;
      if (!satir_mi) {
        if (i == 0) bas = b1;
        if (i == n - 1) son = b2;
      }
      if (bas > len) bas = len;
      if (son > len) son = len;
      // Türkçe i->İ ya da I->ı bayt sayısını iki katına çıkarabilir
      I64 cap = len * 2 + 16;
      U8 *ns = MAlloc(cap);
      I64 pos = 0, p = 0;
      if (bas > 0) {
        MemCpy(ns, pv_sat[sat], bas);
        pos = bas;
        p = bas;
      }
      U8 ubuf[4];
      while (p < son) {
        I64 u = PvUtfLen(pv_sat[sat], len, p);
        I64 cp = PvUtfCoz(pv_sat[sat], len, p);
        I64 ncp = cp;
        if (tur == 0) ncp = PvTrDegis(cp);
        else if (tur == 1) ncp = PvTrKucuk(cp);
        else ncp = PvTrBuyuk(cp);
        I64 nu = PvUtfKod(ncp, ubuf);
        MemCpy(ns + pos, ubuf, nu);
        pos += nu;
        p += u;
      }
      if (i == n - 1) son_b = pos;
      I64 sag = len - son;
      if (sag > 0) {
        MemCpy(ns + pos, pv_sat[sat] + son, sag);
        pos += sag;
      }
      ns[pos] = 0;
      ys[idx] = ns; yl[idx] = pos; yc[idx] = cap; yr[idx] = pv_crlf[sat];
      idx++;
    }
  } catch {
    for (i = 0; i < idx; i++) Free(ys[i]);
    Free(ys); Free(yl); Free(yc); Free(yr);
    Fs->catch_except = FALSE;
    return;
  }
  I64 asat = s1, ab = b1;
  if (s1 == s2 && !satir_mi && tur == 0) ab = son_b;
  PvDegistir(s1, n, ys, yl, yc, yr, n, asat, ab);
  Free(ys); Free(yl); Free(yc); Free(yr);
  PvImlecDuzelt(0);
  pv_hedef_x = PvSutunX(pv_csat, pv_cb);
}

// r{c}: imleçten itibaren say karakteri cp ile değiştirir
U0 PvYerineKoy(I64 cp, I64 say)
{
  if (cp == 27) return;
  I64 sat = pv_csat, len = pv_len[sat], b = pv_cb, i;
  if (len == 0) return;
  // Yeterli karakter var mı?
  I64 p = b;
  for (i = 0; i < say; i++) {
    if (p >= len) return;
    p += PvUtfLen(pv_sat[sat], len, p);
  }
  if (cp == 10) {
    // Enter ile değiştirme: satırı böl
    I64 sag = len - p;
    I64 cap1 = 0, cap2 = 0;
    U8 *ys[2]; I64 yl[2], yc[2]; U8 yr[2];
    ys[0] = PvSatirKopya(pv_sat[sat], b, &cap1);
    yl[0] = b; yc[0] = cap1; yr[0] = pv_crlf[sat];
    ys[1] = PvSatirKopya(pv_sat[sat] + p, sag, &cap2);
    yl[1] = sag; yc[1] = cap2; yr[1] = pv_crlf[sat];
    PvDegistir(sat, 1, ys, yl, yc, yr, 2, sat + 1, 0);
    pv_cb = PvIlkDolu(pv_csat);
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    return;
  }
  U8 ubuf[4];
  I64 nu = PvUtfKod(cp, ubuf);
  I64 sag = len - p;
  I64 nlen = b + nu * say + sag, cap = 0;
  U8 *ns = PvSatirKopya(NULL, nlen, &cap);
  if (b > 0) MemCpy(ns, pv_sat[sat], b);
  I64 pos = b;
  for (i = 0; i < say; i++) {
    MemCpy(ns + pos, ubuf, nu);
    pos += nu;
  }
  if (sag > 0) MemCpy(ns + pos, pv_sat[sat] + p, sag);
  ns[nlen] = 0;
  I64 acb = b + nu * (say - 1);
  PvSatirGuncelle(sat, ns, nlen, cap, acb);
  pv_hedef_x = PvSutunX(pv_csat, pv_cb);
}

// o (alt=1) / O (alt=0): otomatik girintiyle yeni satır açar ve ekleme moduna girer
U0 PvSatirAc(I64 alt)
{
  U8 *cur = pv_sat[pv_csat];
  I64 gl = 0;
  while (gl < pv_len[pv_csat] && (cur[gl] == ' ' || cur[gl] == 9)) gl++;
  I64 yer = pv_csat + alt;
  I64 cap = 0;
  U8 *ys[1]; I64 yl[1], yc[1]; U8 yr[1];
  ys[0] = PvSatirKopya(cur, gl, &cap);
  yl[0] = gl; yc[0] = cap; yr[0] = pv_dos_eol;
  PvGrupBasla;
  PvDegistir(yer, 0, ys, yl, yc, yr, 1, yer, gl);
  pv_mod = pv_MOD_EKLE;
  pv_hedef_x = PvSutunX(pv_csat, pv_cb);
}

// ============================================================
// Arama (/ ? n N * #) ve Değiştirme (:s)
// ============================================================

// sat satırında bas konumundan itibaren ara[0..alen) arar; bulursa bayt konumu, yoksa -1.
// tam=1 ise eşleşmenin iki yanı sözcük karakteri olmamalıdır.
I64 PvSatirAraIleri(I64 sat, I64 bas, U8 *ara, I64 alen, I64 tam)
{
  if (alen <= 0) return -1;
  U8 *s = pv_sat[sat];
  I64 len = pv_len[sat];
  if (bas < 0) bas = 0;
  if (bas + alen > len) return -1;
  U8 ilk = ara[0];
  I64 i, j, son = len - alen;
  for (i = bas; i <= son; i++) {
    if (s[i] == ilk) {
      I64 es = 1;
      for (j = 1; j < alen; j++) {
        if (s[i + j] != ara[j]) { es = 0; break; }
      }
      if (es) {
        if (tam) {
          I64 sol_ok = 1, sag_ok = 1;
          if (i > 0) {
            I64 p = PvUtfPrev(s, i);
            if (PvSozcukMu(PvUtfCoz(s, len, p))) sol_ok = 0;
          }
          if (i + alen < len) {
            if (PvSozcukMu(PvUtfCoz(s, len, i + alen))) sag_ok = 0;
          }
          if (sol_ok && sag_ok) return i;
        } else {
          return i;
        }
      }
    }
  }
  return -1;
}

// sat satırında ust (dahil) konumundan geriye doğru ara[0..alen) arar
I64 PvSatirAraGeri(I64 sat, I64 ust, U8 *ara, I64 alen, I64 tam)
{
  if (alen <= 0) return -1;
  U8 *s = pv_sat[sat];
  I64 len = pv_len[sat];
  I64 max_i = len - alen;
  if (max_i < 0) return -1;
  if (ust > max_i) ust = max_i;
  if (ust < 0) return -1;
  U8 ilk = ara[0];
  I64 i, j;
  for (i = ust; i >= 0; i--) {
    if (s[i] == ilk) {
      I64 es = 1;
      for (j = 1; j < alen; j++) {
        if (s[i + j] != ara[j]) { es = 0; break; }
      }
      if (es) {
        if (tam) {
          I64 sol_ok = 1, sag_ok = 1;
          if (i > 0) {
            I64 p = PvUtfPrev(s, i);
            if (PvSozcukMu(PvUtfCoz(s, len, p))) sol_ok = 0;
          }
          if (i + alen < len) {
            if (PvSozcukMu(PvUtfCoz(s, len, i + alen))) sag_ok = 0;
          }
          if (sol_ok && sag_ok) return i;
        } else {
          return i;
        }
      }
    }
  }
  return -1;
}

// Son aramayı yon (1 ileri, -1 geri) yönünde say kez yürütür
I64 PvAraBul(I64 yon, I64 say)
{
  if (pv_ara_n <= 0) {
    PvHata("Önceki arama yok");
    return 0;
  }
  pv_ara_vurg = 1;
  I64 k, sar = 0;
  for (k = 0; k < say; k++) {
    I64 bul_s = -1, bul_b = -1;
    I64 i, pos;
    if (yon > 0) {
      I64 bas = pv_cb + PvUtfLen(pv_sat[pv_csat], pv_len[pv_csat], pv_cb);
      pos = PvSatirAraIleri(pv_csat, bas, pv_ara, pv_ara_n, pv_ara_tam);
      if (pos >= 0) { bul_s = pv_csat; bul_b = pos; }
      if (bul_s < 0) {
        for (i = pv_csat + 1; i < pv_nsat; i++) {
          pos = PvSatirAraIleri(i, 0, pv_ara, pv_ara_n, pv_ara_tam);
          if (pos >= 0) { bul_s = i; bul_b = pos; break; }
        }
      }
      if (bul_s < 0) {
        sar = 1;
        for (i = 0; i <= pv_csat; i++) {
          pos = PvSatirAraIleri(i, 0, pv_ara, pv_ara_n, pv_ara_tam);
          if (pos >= 0) { bul_s = i; bul_b = pos; break; }
        }
      }
    } else {
      if (pv_cb > 0) {
        pos = PvSatirAraGeri(pv_csat, pv_cb - 1, pv_ara, pv_ara_n, pv_ara_tam);
        if (pos >= 0) { bul_s = pv_csat; bul_b = pos; }
      }
      if (bul_s < 0) {
        for (i = pv_csat - 1; i >= 0; i--) {
          pos = PvSatirAraGeri(i, pv_len[i], pv_ara, pv_ara_n, pv_ara_tam);
          if (pos >= 0) { bul_s = i; bul_b = pos; break; }
        }
      }
      if (bul_s < 0) {
        sar = -1;
        for (i = pv_nsat - 1; i >= pv_csat; i--) {
          pos = PvSatirAraGeri(i, pv_len[i], pv_ara, pv_ara_n, pv_ara_tam);
          if (pos >= 0) { bul_s = i; bul_b = pos; break; }
        }
      }
    }
    if (bul_s < 0) {
      PvHata("Bulunamadı");
      return 0;
    }
    pv_csat = bul_s;
    pv_cb = bul_b;
  }
  pv_hedef_x = PvSutunX(pv_csat, pv_cb);
  if (sar > 0) PvIleti("Arama alttan başa döndü");
  else if (sar < 0) PvIleti("Arama üstten sona döndü");
  pv_kirli = 1;
  return 1;
}

// * (yon=1) ve # (yon=-1): imlecin altındaki sözcüğü ara
U0 PvKelimeAra(I64 yon, I64 say)
{
  U8 *s = pv_sat[pv_csat];
  I64 len = pv_len[pv_csat], b = pv_cb;
  if (len == 0) return;
  // İmleç sözcükte değilse satırda ileride ilk sözcüğü bul
  while (b < len && !PvSozcukMu(PvUtfCoz(s, len, b))) {
    b += PvUtfLen(s, len, b);
  }
  if (b >= len) {
    PvHata("İmleçte sözcük yok");
    return;
  }
  I64 p1 = b, p2 = b;
  while (p1 > 0) {
    I64 pr = PvUtfPrev(s, p1);
    if (!PvSozcukMu(PvUtfCoz(s, len, pr))) break;
    p1 = pr;
  }
  while (p2 < len && PvSozcukMu(PvUtfCoz(s, len, p2))) {
    p2 += PvUtfLen(s, len, p2);
  }
  I64 wl = p2 - p1;
  if (wl > 250) wl = 250;
  MemCpy(pv_ara, s + p1, wl);
  pv_ara[wl] = 0;
  pv_ara_n = wl;
  pv_ara_yon = yon;
  pv_ara_tam = 1;
  pv_ara_vurg = 1;
  pv_cb = p1;
  PvAraBul(yon, say);
}

// :[aralık]s/eski/yeni/[g] (düz metin)
U0 PvDegistirKomut(I64 s1, I64 s2, U8 *eski, I64 elen, U8 *yeni, I64 ylen, I64 genel)
{
  if (elen <= 0) {
    if (pv_ara_n > 0) {
      eski = pv_ara;
      elen = pv_ara_n;
    } else {
      PvHata("Arama dizgisi boş");
      return;
    }
  }
  if (s1 < 0) s1 = 0;
  if (s2 >= pv_nsat) s2 = pv_nsat - 1;
  if (s1 > s2) { I64 t = s1; s1 = s2; s2 = t; }

  I64 g = PvGrupBasla;
  I64 sat, top_deg = 0, deg_sat = 0, son_sat = pv_csat;
  for (sat = s1; sat <= s2; sat++) {
    I64 ilk = PvSatirAraIleri(sat, 0, eski, elen, 0);
    if (ilk >= 0) {
      // Bu satırdaki eşleşme sayısını say
      I64 adet = 0, p = ilk;
      while (p >= 0) {
        adet++;
        if (!genel) break;
        p = PvSatirAraIleri(sat, p + elen, eski, elen, 0);
      }
      I64 len = pv_len[sat];
      I64 nlen = len + adet * (ylen - elen);
      I64 cap = 0;
      U8 *ns = PvSatirKopya(NULL, nlen, &cap);
      I64 ok = 0, yz = 0;
      p = ilk;
      while (p >= 0) {
        if (p > ok) {
          MemCpy(ns + yz, pv_sat[sat] + ok, p - ok);
          yz += p - ok;
        }
        if (ylen > 0) {
          MemCpy(ns + yz, yeni, ylen);
          yz += ylen;
        }
        ok = p + elen;
        if (!genel) break;
        p = PvSatirAraIleri(sat, ok, eski, elen, 0);
      }
      if (len > ok) {
        MemCpy(ns + yz, pv_sat[sat] + ok, len - ok);
        yz += len - ok;
      }
      ns[yz] = 0;
      U8 *ys[1]; I64 yl[1], yc[1]; U8 yr[1];
      ys[0] = ns; yl[0] = yz; yc[0] = cap; yr[0] = pv_crlf[sat];
      PvDegistir(sat, 1, ys, yl, yc, yr, 1, sat, 0);
      top_deg += adet;
      deg_sat++;
      son_sat = sat;
    }
  }
  PvGrupBitir(g);
  if (top_deg == 0) {
    PvHata("Eşleşme bulunamadı");
  } else {
    pv_csat = son_sat;
    pv_cb = PvIlkDolu(pv_csat);
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    U8 msg[96], n1[24], n2[24];
    I64 m = 0, k = 0;
    PvSayiYaz(n1, top_deg);
    PvSayiYaz(n2, deg_sat);
    while (n1[k]) msg[m++] = n1[k++];
    U8 *a = " değişiklik ("; k = 0; while (a[k]) msg[m++] = a[k++];
    k = 0; while (n2[k]) msg[m++] = n2[k++];
    U8 *b = " satır)"; k = 0; while (b[k]) msg[m++] = b[k++];
    msg[m] = 0;
    PvIleti(msg);
  }
}

// ============================================================
// Nokta (.) Yineleme Kaydı
// ============================================================

U0 PvKayYer(I64 gerek)
{
  if (gerek <= pv_kay_cap) return;
  I64 nc = pv_kay_cap;
  if (nc < 64) nc = 64;
  while (nc < gerek) nc *= 2;
  I64 *nb = MAlloc(nc * 8);
  if (pv_kay_n > 0) MemCpy(nb, pv_kay_buf, pv_kay_n * 8);
  if (pv_kay_buf) Free(pv_kay_buf);
  pv_kay_buf = nb;
  pv_kay_cap = nc;
}

U0 PvKaySifirla()
{
  pv_kay_n = 0;
  pv_kay_acik = 0;
}

U0 PvKayEkle(I64 tus)
{
  if (pv_dot_calis) return;
  if (pv_kay_n >= 4096) return;
  PvKayYer(pv_kay_n + 1);
  pv_kay_buf[pv_kay_n++] = tus;
}

// Kayıt tamponunu son değişiklik (.) olarak sabitle
U0 PvKaySabitle()
{
  if (pv_dot_calis || pv_kay_n <= 0) return;
  if (pv_kay_n > pv_dot_cap) {
    I64 nc = pv_kay_n + 32;
    I64 *nb = MAlloc(nc * 8);
    if (pv_dot_buf) Free(pv_dot_buf);
    pv_dot_buf = nb;
    pv_dot_cap = nc;
  }
  MemCpy(pv_dot_buf, pv_kay_buf, pv_kay_n * 8);
  pv_dot_n = pv_kay_n;
  pv_kay_n = 0;
  pv_kay_acik = 0;
}

U0 PvNoktaCalis(I64 yeni_say)
{
  if (pv_dot_n <= 0) return;
  pv_dot_calis = 1;
  I64 g = PvGrupBasla;
  I64 i = 0;
  if (yeni_say > 0) {
    // Kaydedilmiş baştaki sayaç rakamlarını atla, yeni sayacı kullan
    while (i < pv_dot_n) {
      I64 k = pv_dot_buf[i] & 0x1FFFFF;
      if (k >= '1' && k <= '9') { i++; }
      else if (k == '0' && i > 0) { i++; }
      else break;
    }
    pv_say = yeni_say;
  }
  while (i < pv_dot_n && !pv_bitti) {
    I64 t = pv_dot_buf[i++];
    if (pv_mod == pv_MOD_NORM) PvTusNormal(t);
    else if (pv_mod == pv_MOD_EKLE) PvTusEkle(t);
    else if (pv_mod == pv_MOD_DEG) PvTusDegistir(t);
    else break;
  }
  PvGrupBitir(g);
  pv_dot_calis = 0;
  PvImlecDuzelt(0);
}

// ============================================================
// Komut Satırı (:) Çözümleme ve Çalıştırma
// ============================================================

// Dizgi öneki eşleşir mi (sonraki karakter 0 veya boşluk)
I64 PvKomEs(U8 *s, U8 *ad)
{
  I64 i = 0;
  while (ad[i]) {
    if (s[i] != ad[i]) return 0;
    i++;
  }
  return s[i] == 0 || s[i] == ' ' || s[i] == 9;
}

U8 *PvBoslukAtla(U8 *s)
{
  while (*s == ' ' || *s == 9) s++;
  return s;
}

// Satır adresi okur (sayı, '.', '$'); okuduysa 1 döndürür
I64 PvAdresOku(U8 *s, I64 *pos, I64 *deger)
{
  I64 p = *pos;
  if (s[p] == '.') {
    *deger = pv_csat;
    *pos = p + 1;
    return 1;
  }
  if (s[p] == '$') {
    *deger = pv_nsat - 1;
    *pos = p + 1;
    return 1;
  }
  if (s[p] >= '0' && s[p] <= '9') {
    I64 v = 0;
    while (s[p] >= '0' && s[p] <= '9') {
      v = v * 10 + (s[p] - '0');
      p++;
    }
    if (v < 1) v = 1;
    if (v > pv_nsat) v = pv_nsat;
    *deger = v - 1;
    *pos = p;
    return 1;
  }
  return 0;
}

// :r dosya - dosyayı şimdiki satırın altına ekler
U0 PvDosyaEkle(U8 *yol)
{
  if (!yol[0]) {
    PvHata("Dosya adı gerekli (:r ad)");
    return;
  }
  if (IsDir(yol)) {
    PvHata("Bu bir klasör");
    return;
  }
  if (!FileExists(yol)) {
    PvHata("Dosya yok");
    return;
  }
  I64 boy = FileSize(yol);
  if (boy < 0) {
    PvHata("Dosya okunamadı");
    return;
  }
  if (boy == 0) {
    PvIleti("0 satır eklendi");
    return;
  }
  U8 *ham = FileRead(yol);
  if (!ham) {
    PvHata("Dosya okunamadı");
    return;
  }
  I64 i, nsat = 1;
  for (i = 0; i < boy; i++) {
    if (ham[i] == 0) {
      Free(ham);
      PvHata("İkili dosya (NUL) okunamaz");
      return;
    }
    if (ham[i] == 10) nsat++;
  }
  I64 son_nl = (ham[boy - 1] == 10);
  if (son_nl) {
    nsat--;
    if (nsat < 1) nsat = 1;
  }
  U8 **ys = MAlloc(nsat * 8);
  I64 *yl = MAlloc(nsat * 8);
  I64 *yc = MAlloc(nsat * 8);
  U8  *yr = MAlloc(nsat);
  I64 bas = 0, idx = 0;
  try {
    for (i = 0; i <= boy; i++) {
      if (i == boy || ham[i] == 10) {
        if (i == boy && son_nl) break;
        I64 son = i, crlf = 0;
        if (son > bas && ham[son - 1] == 13 && i < boy) {
          son--;
          crlf = 1;
        }
        I64 l = son - bas, cap = 0;
        ys[idx] = PvSatirKopya(ham + bas, l, &cap);
        yl[idx] = l; yc[idx] = cap; yr[idx] = crlf;
        idx++;
        bas = i + 1;
      }
    }
  } catch {
    for (i = 0; i < idx; i++) Free(ys[i]);
    Free(ys); Free(yl); Free(yc); Free(yr); Free(ham);
    Fs->catch_except = FALSE;
    return;
  }
  Free(ham);
  I64 yer = pv_csat + 1;
  PvDegistir(yer, 0, ys, yl, yc, yr, idx, yer, 0);
  Free(ys); Free(yl); Free(yc); Free(yr);
  pv_cb = PvIlkDolu(pv_csat);
  pv_hedef_x = PvSutunX(pv_csat, pv_cb);
  U8 msg[64], num[24];
  I64 m = 0, k = 0;
  PvSayiYaz(num, idx);
  while (num[k]) msg[m++] = num[k++];
  U8 *ek = " satır eklendi"; k = 0; while (ek[k]) msg[m++] = ek[k++];
  msg[m] = 0;
  PvIleti(msg);
}

// :set komutları
U0 PvSetKomut(U8 *arg)
{
  arg = PvBoslukAtla(arg);
  if (StrCmp(arg, "nu") == 0 || StrCmp(arg, "number") == 0) {
    pv_numara = 1;
    pv_kirli = 1;
    PvIleti("Satır numaraları açık");
    return;
  }
  if (StrCmp(arg, "nonu") == 0 || StrCmp(arg, "nonumber") == 0) {
    pv_numara = 0;
    pv_kirli = 1;
    PvIleti("Satır numaraları kapalı");
    return;
  }
  if (StrCmp(arg, "nu?") == 0) {
    if (pv_numara) PvIleti("number"); else PvIleti("nonumber");
    return;
  }
  if (StrCmp(arg, "ts?") == 0 || StrCmp(arg, "tabstop?") == 0) {
    U8 msg[32], num[16];
    I64 m = 0, k = 0;
    U8 *on = "ts="; while (on[k]) msg[m++] = on[k++];
    PvSayiYaz(num, pv_ts); k = 0; while (num[k]) msg[m++] = num[k++];
    msg[m] = 0;
    PvIleti(msg);
    return;
  }
  U8 *val = NULL;
  if (arg[0] == 't' && arg[1] == 's' && (arg[2] == '=' || arg[2] == ' ')) {
    val = PvBoslukAtla(arg + 3);
  } else if (arg[0] == 't' && arg[1] == 'a' && arg[2] == 'b' && arg[3] == 's'
             && arg[4] == 't' && arg[5] == 'o' && arg[6] == 'p'
             && (arg[7] == '=' || arg[7] == ' ')) {
    val = PvBoslukAtla(arg + 8);
  }
  if (val && val[0] >= '0' && val[0] <= '9') {
    I64 v = 0, i = 0;
    while (val[i] >= '0' && val[i] <= '9') {
      v = v * 10 + (val[i] - '0');
      i++;
    }
    if (v < 1) v = 1;
    if (v > 16) v = 16;
    pv_ts = v;
    pv_kirli = 1;
    U8 msg[32], num[16];
    I64 m = 0, k = 0;
    U8 *on = "Sekme: "; while (on[k]) msg[m++] = on[k++];
    PvSayiYaz(num, pv_ts); k = 0; while (num[k]) msg[m++] = num[k++];
    msg[m] = 0;
    PvIleti(msg);
    return;
  }
  PvHata("Bilinmeyen ayar");
}

// :[aralık]s/a/b/[g] çözümleyici; s komutu ise 1 döndürür
I64 PvSubCoz(U8 *cmd)
{
  I64 p = 0, s1 = pv_csat, s2 = pv_csat;
  I64 aralik = 0;
  if (cmd[p] == '%') {
    s1 = 0; s2 = pv_nsat - 1;
    p++;
    aralik = 1;
  } else if (PvAdresOku(cmd, &p, &s1)) {
    aralik = 1;
    s2 = s1;
    if (cmd[p] == ',') {
      p++;
      if (!PvAdresOku(cmd, &p, &s2)) return 0;
    }
  }
  if (cmd[p] != 's') return 0;
  p++;
  if (!cmd[p] || cmd[p] == ' ' || cmd[p] == 9 || PvSozcukMu(cmd[p])) return 0;
  U8 ayir = cmd[p++];
  U8 eski[128], yeni[128];
  I64 en = 0, yn = 0, genel = 0;
  while (cmd[p] && cmd[p] != ayir) {
    if (cmd[p] == '\\' && cmd[p + 1] == ayir) p++;
    if (en < 127) eski[en++] = cmd[p];
    p++;
  }
  eski[en] = 0;
  if (cmd[p] == ayir) {
    p++;
    while (cmd[p] && cmd[p] != ayir) {
      if (cmd[p] == '\\' && cmd[p + 1] == ayir) p++;
      if (yn < 127) yeni[yn++] = cmd[p];
      p++;
    }
  }
  yeni[yn] = 0;
  if (cmd[p] == ayir) {
    p++;
    while (cmd[p]) {
      if (cmd[p] == 'g') genel = 1;
      p++;
    }
  }
  PvDegistirKomut(s1, s2, eski, en, yeni, yn, genel);
  return 1;
}

// ---- Tıklanabilir notlar (.DD sayfaları)

I64 PvEkle(U8 *dst, I64 n, U8 *s)
{
  while (*s && n < 1000) dst[n++] = *s++;
  return n;
}

I64 PvDdMi(U8 *s, I64 n)
{
  return n > 3 && s[n - 3] == '.' && (s[n - 2] | 32) == 'd' && (s[n - 1] | 32) == 'd';
}

// :bag hedef [görünen yazı]  imleçten sonra tıklanabilir bağlantı koyar
U0 PvBagEkle(U8 *arg)
{
  U8 b[1024];
  U8 hedef[256];
  I64 h = 0, n = 0;
  while (*arg && *arg != ' ' && *arg != 9) {
    if (*arg == '"' || *arg == ',' || *arg == '\\' || *arg == 36) {
      PvHata("Dosya adında tırnak, virgül, ters bölü ya da dolar olamaz");
      return;
    }
    hedef[h++] = *arg++;
  }
  hedef[h] = 0;
  if (!h) {
    PvHata("Kullanım: :bag dosya.DD görünen yazı");
    return;
  }
  U8 *yazi = PvBoslukAtla(arg);
  if (!*yazi) yazi = hedef;
  b[n++] = 36;
  n = PvEkle(b, n, "LK,\"");
  while (*yazi) {
    if (*yazi == '"' || *yazi == '\\') b[n++] = '\\';
    if (*yazi == 36) b[n++] = 36;
    b[n++] = *yazi++;
  }
  // Belge olmayan dosya editörde açılır.
  if (PvDdMi(hedef, h)) n = PvEkle(b, n, "\",A=\"FI:");
  else n = PvEkle(b, n, "\",A=\"FA:");
  n = PvEkle(b, n, hedef);
  b[n++] = '"';
  b[n++] = 36;
  b[n] = 0;
  I64 ben = PvGrupBasla;
  if (pv_cb < pv_len[pv_csat]) pv_cb += PvUtfLen(pv_sat[pv_csat], pv_len[pv_csat], pv_cb);
  PvEkleBayt(b, n);
  PvGrupBitir(ben);
  PvImlecDuzelt(0);
  pv_kirli = 1;
}

// Kaydeder ve sayfayı tıklanabilir hâliyle açar
U0 PvBak()
{
  if ((PvDegistiMi || pv_yeni) && !PvDosyaYaz("")) return;
  DocOpen(pv_yol);
}

// gf: imleçteki, yoksa satırdaki ilk bağlantının dosyasını düzenlemeye açar
U0 PvBagGit()
{
  U8 *s = pv_sat[pv_csat];
  I64 n = pv_len[pv_csat], i = 0, bas = -1, son = 0;
  while (i + 3 < n) {
    if (s[i] == 36 && s[i + 1] == 'L' && s[i + 2] == 'K' && s[i + 3] == ',') {
      I64 j = i + 4;
      while (j + 5 < n) {
        if (s[j] == 'A' && s[j + 1] == '=' && s[j + 2] == '"' && s[j + 3] == 'F' && s[j + 5] == ':') break;
        j++;
      }
      if (j + 5 >= n) break;
      j += 6;
      I64 k = j;
      while (k < n && s[k] != '"' && s[k] != ',') k++;
      if (bas < 0 || (i <= pv_cb && k > j)) { bas = j; son = k; }
      i = k;
      while (i < n && s[i] != 36) i++;
      if (pv_cb <= i) break;
    }
    i++;
  }
  if (bas < 0 || bas == son) {
    PvHata("Bu satırda dosya bağlantısı yok");
    return;
  }
  if (PvDegistiMi) {
    PvHata("E37: Kaydedilmemiş değişiklik var (önce :w)");
    return;
  }
  // Göreli hedef bu dosyanın klasöründen aranır.
  U8 yol[1024];
  I64 y = 0;
  if (s[bas] != '/') {
    I64 kes = 0;
    for (i = 0; pv_yol[i]; i++) if (pv_yol[i] == '/') kes = i + 1;
    for (i = 0; i < kes; i++) yol[y++] = pv_yol[i];
  }
  while (bas < son && y < 511) yol[y++] = s[bas++];
  yol[y] = 0;
  PvDosyaAc(yol);
}

U0 PvKomutCalistir()
{
  // Baştaki ve sondaki boşlukları temizle
  U8 *s = PvBoslukAtla(pv_girdi);
  I64 n = StrLen(s);
  while (n > 0 && (s[n - 1] == ' ' || s[n - 1] == 9)) n--;
  s[n] = 0;
  if (n == 0) return;

  // Yalnız sayı: :{satır}
  I64 i = 0, sayi_mi = 1;
  while (i < n) {
    if (s[i] < '0' || s[i] > '9') { sayi_mi = 0; break; }
    i++;
  }
  if (sayi_mi) {
    I64 v = 0;
    for (i = 0; i < n; i++) v = v * 10 + (s[i] - '0');
    if (v < 1) v = 1;
    if (v > pv_nsat) v = pv_nsat;
    pv_csat = v - 1;
    pv_cb = PvIlkDolu(pv_csat);
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    pv_kirli = 1;
    return;
  }

  // :s / :%s / :a,bs
  if (PvSubCoz(s)) return;

  if (PvKomEs(s, "q")) {
    if (PvDegistiMi) {
      PvHata("E37: Kaydedilmemiş değişiklik var (:q! ile çık)");
    } else {
      PvKurtarmaSil;
      pv_bitti = 1;
    }
    return;
  }
  if (PvKomEs(s, "q!")) {
    PvKurtarmaSil;
    pv_bitti = 1;
    return;
  }
  if (PvKomEs(s, "w") || PvKomEs(s, "w!")) {
    U8 *arg = s + 1;
    if (*arg == '!') arg++;
    arg = PvBoslukAtla(arg);
    PvDosyaYaz(arg);
    return;
  }
  if (PvKomEs(s, "wq") || PvKomEs(s, "wq!")) {
    U8 *arg = s + 2;
    if (*arg == '!') arg++;
    arg = PvBoslukAtla(arg);
    if (PvDosyaYaz(arg)) pv_bitti = 1;
    return;
  }
  if (PvKomEs(s, "x") || PvKomEs(s, "x!")) {
    if (!PvDegistiMi) {
      PvKurtarmaSil;
      pv_bitti = 1;
    } else if (PvDosyaYaz("")) {
      pv_bitti = 1;
    }
    return;
  }
  if (PvKomEs(s, "e")) {
    U8 *arg = PvBoslukAtla(s + 1);
    if (PvDegistiMi) {
      PvHata("E37: Kaydedilmemiş değişiklik var (:e! ile zorla)");
      return;
    }
    if (!arg[0]) arg = pv_yol;
    PvDosyaAc(arg);
    return;
  }
  if (PvKomEs(s, "e!")) {
    U8 *arg = PvBoslukAtla(s + 2);
    if (!arg[0]) arg = pv_yol;
    PvDosyaAc(arg);
    return;
  }
  if (PvKomEs(s, "set")) {
    PvSetKomut(s + 3);
    return;
  }
  if (PvKomEs(s, "noh") || PvKomEs(s, "nohlsearch")) {
    pv_ara_vurg = 0;
    pv_kirli = 1;
    return;
  }
  if (PvKomEs(s, "help") || PvKomEs(s, "h")) {
    DocOpen("/Doc/Pvim.DD");
    return;
  }
  if (PvKomEs(s, "bag")) {
    PvBagEkle(PvBoslukAtla(s + 3));
    return;
  }
  if (PvKomEs(s, "bak")) {
    PvBak;
    return;
  }
  if (PvKomEs(s, "r")) {
    PvDosyaEkle(PvBoslukAtla(s + 1));
    return;
  }

  U8 msg[256];
  I64 m = 0, k = 0;
  U8 *on = "Bilinmeyen komut: ";
  while (on[k]) msg[m++] = on[k++];
  k = 0;
  while (s[k] && m < 250) msg[m++] = s[k++];
  msg[m] = 0;
  PvHata(msg);
}

// ============================================================
// İşleç + Hareket Birleştirme
// ============================================================

I64 PvToplamSay()
{
  I64 a = pv_say, b = pv_op_say;
  if (a <= 0 && b <= 0) return 1;
  if (a <= 0) return b;
  if (b <= 0) return a;
  I64 r = a * b;
  if (r > 100000) r = 100000;
  return r;
}

U0 PvDurumSifirla()
{
  pv_say = 0;
  pv_op = 0;
  pv_op_say = 0;
  pv_bekle = 0;
}

// İşleci [(s1,b1) .. (s2,b2)) aralığına uygular (satir_mi=1 ise [s1..s2] satırları)
U0 PvIslecUygula(I64 op, I64 s1, I64 b1, I64 s2, I64 b2, I64 satir_mi, I64 say)
{
  if (op == 'y') {
    if (satir_mi) {
      PvRegAlSatir(s1, s2);
      if (s1 > s2) pv_csat = s2; else pv_csat = s1;
    } else {
      PvRegAlAralik(s1, b1, s2, b2);
      if (s1 < s2 || (s1 == s2 && b1 <= b2)) { pv_csat = s1; pv_cb = b1; }
      else { pv_csat = s2; pv_cb = b2; }
    }
    PvImlecDuzelt(0);
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    PvKaySifirla;
    pv_kirli = 1;
    return;
  }
  if (op == 'd') {
    PvAralikSil(s1, b1, s2, b2, satir_mi, 0);
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    PvKaySabitle;
    return;
  }
  if (op == 'c') {
    PvGrupBasla;
    PvAralikSil(s1, b1, s2, b2, satir_mi, 1);
    pv_mod = pv_MOD_EKLE;
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    return;
  }
  if (op == '>') {
    PvGirinti(s1, s2, 1, 1);
    PvKaySabitle;
    return;
  }
  if (op == '<') {
    PvGirinti(s1, s2, 0, 1);
    PvKaySabitle;
    return;
  }
}

// Hareketi uygular: pv_op varsa işleçle birleştirir, yoksa imleci taşır
U0 PvHareketUygula(I64 ts, I64 tb, I64 satir_mi, I64 dahil, I64 hedef_koru)
{
  if (ts < 0) ts = 0;
  if (ts >= pv_nsat) ts = pv_nsat - 1;
  if (tb < 0) tb = 0;
  if (tb > pv_len[ts]) tb = pv_len[ts];

  if (pv_op) {
    I64 op = pv_op;
    I64 s0 = pv_csat, b0 = pv_cb;
    I64 s1 = s0, b1 = b0, s2 = ts, b2 = tb;
    if (!satir_mi) {
      if (s1 > s2 || (s1 == s2 && b1 > b2)) {
        I64 t = s1; s1 = s2; s2 = t;
        t = b1; b1 = b2; b2 = t;
        if (dahil && b2 < pv_len[s2]) b2 += PvUtfLen(pv_sat[s2], pv_len[s2], b2);
      } else {
        if (dahil && b2 < pv_len[s2]) b2 += PvUtfLen(pv_sat[s2], pv_len[s2], b2);
      }
    }
    PvDurumSifirla;
    PvIslecUygula(op, s1, b1, s2, b2, satir_mi, 1);
    return;
  }

  // Yalnız hareket (NORMAL ya da VISUAL)
  pv_csat = ts;
  pv_cb = tb;
  PvImlecDuzelt(0);
  if (!hedef_koru) pv_hedef_x = PvSutunX(pv_csat, pv_cb);
  PvDurumSifirla;
  PvKaySifirla;
  pv_kirli = 1;
}

// Ortak hareket çözümleyici (NORMAL, işleç-bekleyen ve VISUAL için). İşlediyse 1 döndürür.
I64 PvOrtakHareket(I64 kod, I64 ctrl, I64 say, I64 say_verildi)
{
  I64 ts = pv_csat, tb = pv_cb, satir_mi = 0, dahil = 0, hedef_koru = 0;
  I64 op_mi = (pv_op != 0);
  I64 metin_sat = pv_sat_ekr - 2;
  if (metin_sat < 1) metin_sat = 1;

  if (ctrl) {
    I64 adim = metin_sat / 2;
    if (adim < 1) adim = 1;
    if (kod == 'd' || kod == 'D') {
      ts = pv_csat + adim * say;
      if (ts >= pv_nsat) ts = pv_nsat - 1;
      pv_ust += adim * say;
      if (pv_ust > pv_nsat - 1) pv_ust = pv_nsat - 1;
      tb = PvIlkDolu(ts);
      PvHareketUygula(ts, tb, 1, 0, 0);
      return 1;
    }
    if (kod == 'u' || kod == 'U') {
      ts = pv_csat - adim * say;
      if (ts < 0) ts = 0;
      pv_ust -= adim * say;
      if (pv_ust < 0) pv_ust = 0;
      tb = PvIlkDolu(ts);
      PvHareketUygula(ts, tb, 1, 0, 0);
      return 1;
    }
    if (kod == 'f' || kod == 'F') {
      I64 syf = metin_sat - 2; if (syf < 1) syf = 1;
      ts = pv_csat + syf * say;
      if (ts >= pv_nsat) ts = pv_nsat - 1;
      pv_ust += syf * say;
      if (pv_ust > pv_nsat - 1) pv_ust = pv_nsat - 1;
      tb = PvIlkDolu(ts);
      PvHareketUygula(ts, tb, 1, 0, 0);
      return 1;
    }
    if (kod == 'b' || kod == 'B') {
      I64 syf = metin_sat - 2; if (syf < 1) syf = 1;
      ts = pv_csat - syf * say;
      if (ts < 0) ts = 0;
      pv_ust -= syf * say;
      if (pv_ust < 0) pv_ust = 0;
      tb = PvIlkDolu(ts);
      PvHareketUygula(ts, tb, 1, 0, 0);
      return 1;
    }
    return 0;
  }

  if (kod == 'h' || kod == pv_SOL) {
    I64 k;
    for (k = 0; k < say && tb > 0; k++) tb = PvUtfPrev(pv_sat[ts], tb);
    PvHareketUygula(ts, tb, 0, 0, 0);
    return 1;
  }
  if (kod == 'l' || kod == pv_SAG) {
    I64 k, len = pv_len[ts];
    for (k = 0; k < say && tb < len; k++) tb += PvUtfLen(pv_sat[ts], len, tb);
    if (!op_mi && tb >= len && len > 0) tb = PvUtfPrev(pv_sat[ts], len);
    PvHareketUygula(ts, tb, 0, 0, 0);
    return 1;
  }
  if (kod == 'j' || kod == pv_ASAGI) {
    ts = pv_csat + say;
    if (ts >= pv_nsat) ts = pv_nsat - 1;
    tb = PvXSutun(ts, pv_hedef_x, 0);
    PvHareketUygula(ts, tb, 1, 0, 1);
    return 1;
  }
  if (kod == 'k' || kod == pv_YUKARI) {
    ts = pv_csat - say;
    if (ts < 0) ts = 0;
    tb = PvXSutun(ts, pv_hedef_x, 0);
    PvHareketUygula(ts, tb, 1, 0, 1);
    return 1;
  }
  if (kod == '0' || kod == pv_HOME) {
    PvHareketUygula(ts, 0, 0, 0, 0);
    return 1;
  }
  if (kod == '^') {
    PvHareketUygula(ts, PvIlkDolu(ts), 0, 0, 0);
    return 1;
  }
  if (kod == '$' || kod == pv_END) {
    if (say > 1) {
      ts = pv_csat + say - 1;
      if (ts >= pv_nsat) ts = pv_nsat - 1;
    }
    if (op_mi) {
      tb = pv_len[ts];
      dahil = 0;
    } else {
      tb = pv_len[ts];
      if (tb > 0) tb = PvUtfPrev(pv_sat[ts], tb);
      dahil = 1;
    }
    PvHareketUygula(ts, tb, 0, dahil, 0);
    pv_hedef_x = 1000000;
    return 1;
  }
  if (kod == 'w' || kod == 'W') {
    I64 buyuk = (kod == 'W');
    if (pv_op == 'c' && pv_len[ts] > 0 && PvSinifTur(PvUtfCoz(pv_sat[ts], pv_len[ts], tb), buyuk) != 0) {
      PvWordSon(say, buyuk, &ts, &tb);
      PvHareketUygula(ts, tb, 0, 1, 0);
    } else {
      PvWordIleri(say, buyuk, op_mi, &ts, &tb);
      PvHareketUygula(ts, tb, 0, 0, 0);
    }
    return 1;
  }
  if (kod == 'b' || kod == 'B') {
    PvWordGeri(say, kod == 'B', &ts, &tb);
    PvHareketUygula(ts, tb, 0, 0, 0);
    return 1;
  }
  if (kod == 'e' || kod == 'E') {
    PvWordSon(say, kod == 'E', &ts, &tb);
    PvHareketUygula(ts, tb, 0, 1, 0);
    return 1;
  }
  if (kod == 'G') {
    if (say_verildi) {
      ts = say - 1;
      if (ts < 0) ts = 0;
      if (ts >= pv_nsat) ts = pv_nsat - 1;
    } else {
      ts = pv_nsat - 1;
    }
    PvHareketUygula(ts, PvIlkDolu(ts), 1, 0, 0);
    return 1;
  }
  if (kod == pv_PGUP) {
    I64 syf = metin_sat - 2; if (syf < 1) syf = 1;
    ts = pv_csat - syf * say; if (ts < 0) ts = 0;
    pv_ust -= syf * say; if (pv_ust < 0) pv_ust = 0;
    PvHareketUygula(ts, PvIlkDolu(ts), 1, 0, 0);
    return 1;
  }
  if (kod == pv_PGDN) {
    I64 syf = metin_sat - 2; if (syf < 1) syf = 1;
    ts = pv_csat + syf * say; if (ts >= pv_nsat) ts = pv_nsat - 1;
    pv_ust += syf * say; if (pv_ust > pv_nsat - 1) pv_ust = pv_nsat - 1;
    PvHareketUygula(ts, PvIlkDolu(ts), 1, 0, 0);
    return 1;
  }
  if (kod == 'H') {
    if (pv_ust >= pv_nsat) pv_ust = pv_nsat - 1;
    if (pv_ust < 0) pv_ust = 0;
    ts = pv_ust + (say - 1);
    if (ts >= pv_ust + metin_sat) ts = pv_ust + metin_sat - 1;
    if (ts >= pv_nsat) ts = pv_nsat - 1;
    if (ts < 0) ts = 0;
    PvHareketUygula(ts, PvIlkDolu(ts), 1, 0, 0);
    return 1;
  }
  if (kod == 'M') {
    if (pv_ust >= pv_nsat) pv_ust = pv_nsat - 1;
    if (pv_ust < 0) pv_ust = 0;
    I64 gor = pv_nsat - pv_ust;
    if (gor > metin_sat) gor = metin_sat;
    if (gor < 1) gor = 1;
    ts = pv_ust + gor / 2;
    if (ts >= pv_nsat) ts = pv_nsat - 1;
    if (ts < 0) ts = 0;
    PvHareketUygula(ts, PvIlkDolu(ts), 1, 0, 0);
    return 1;
  }
  if (kod == 'L') {
    if (pv_ust >= pv_nsat) pv_ust = pv_nsat - 1;
    if (pv_ust < 0) pv_ust = 0;
    I64 alt = pv_ust + metin_sat - 1;
    if (alt >= pv_nsat) alt = pv_nsat - 1;
    ts = alt - (say - 1);
    if (ts < pv_ust) ts = pv_ust;
    if (ts >= pv_nsat) ts = pv_nsat - 1;
    if (ts < 0) ts = 0;
    PvHareketUygula(ts, PvIlkDolu(ts), 1, 0, 0);
    return 1;
  }
  if (kod == '{') {
    ts = PvParagraf(-1, say);
    PvHareketUygula(ts, 0, 1, 0, 0);
    return 1;
  }
  if (kod == '}') {
    ts = PvParagraf(1, say);
    PvHareketUygula(ts, 0, 1, 0, 0);
    return 1;
  }
  if (kod == '%') {
    if (PvEslesenParantez(&ts, &tb)) {
      PvHareketUygula(ts, tb, 0, 1, 0);
    } else {
      PvDurumSifirla;
      PvKaySifirla;
    }
    return 1;
  }
  if (kod == ';' || kod == ',') {
    if (pv_son_f_tur) {
      I64 tur = pv_son_f_tur;
      if (kod == ',') {
        if (tur == 5) tur = 6;
        else if (tur == 6) tur = 5;
        else if (tur == 7) tur = 8;
        else if (tur == 8) tur = 7;
      }
      if (PvSatirdaBul(tur, pv_son_f_cp, say, &tb)) {
        PvHareketUygula(ts, tb, 0, (tur == 5 || tur == 7), 0);
      } else {
        PvDurumSifirla;
        PvKaySifirla;
      }
    } else {
      PvDurumSifirla;
    }
    return 1;
  }
  return 0;
}

// Bekleyen ikinci karakterleri işler (g, z, Z, r, f/F/t/T, m, ', `, i/a nesneleri)
U0 PvBekleyenIsle(I64 tus)
{
  I64 kod = tus & 0x1FFFFF;
  I64 bek = pv_bekle;
  pv_bekle = 0;
  if (kod == 27) {
    PvDurumSifirla;
    PvKaySifirla;
    return;
  }
  I64 say = PvToplamSay;
  I64 say_v = (pv_say > 0 || pv_op_say > 0);

  if (bek == 1) {
    // g + g
    if (kod == 'g') {
      if (pv_op) PvKayEkle(tus);
      I64 ts = 0;
      if (say_v) {
        ts = say - 1;
        if (ts < 0) ts = 0;
        if (ts >= pv_nsat) ts = pv_nsat - 1;
      }
      PvHareketUygula(ts, PvIlkDolu(ts), 1, 0, 0);
    } else {
      I64 git = kod == 'f' && !pv_op;
      PvDurumSifirla;
      PvKaySifirla;
      if (git) PvBagGit;
    }
    return;
  }
  if (bek == 2) {
    // zz, zt, zb
    I64 metin_sat = pv_sat_ekr - 2;
    if (metin_sat < 1) metin_sat = 1;
    if (kod == 'z') pv_ust = pv_csat - metin_sat / 2;
    else if (kod == 't') pv_ust = pv_csat;
    else if (kod == 'b') pv_ust = pv_csat - metin_sat + 1;
    if (pv_ust < 0) pv_ust = 0;
    PvDurumSifirla;
    PvKaySifirla;
    pv_kirli = 1;
    return;
  }
  if (bek == 3) {
    // ZZ, ZQ
    PvDurumSifirla;
    PvKaySifirla;
    if (kod == 'Z') {
      if (!PvDegistiMi) { PvKurtarmaSil; pv_bitti = 1; }
      else if (PvDosyaYaz("")) pv_bitti = 1;
    } else if (kod == 'Q') {
      PvKurtarmaSil;
      pv_bitti = 1;
    }
    return;
  }
  if (bek == 4) {
    // r{c}
    if (kod < pv_OZEL && (kod >= 32 || kod == 9 || kod == 10)) {
      PvKayEkle(tus);
      PvYerineKoy(kod, say);
      PvKaySabitle;
    } else {
      PvKaySifirla;
    }
    PvDurumSifirla;
    return;
  }
  if (bek >= 5 && bek <= 8) {
    // f/F/t/T + {c}
    if (kod < pv_OZEL && kod >= 32) {
      PvKayEkle(tus);
      pv_son_f_tur = bek;
      pv_son_f_cp = kod;
      I64 tb = pv_cb;
      if (PvSatirdaBul(bek, kod, say, &tb)) {
        PvHareketUygula(pv_csat, tb, 0, (bek == 5 || bek == 7), 0);
      } else {
        PvDurumSifirla;
        PvKaySifirla;
      }
    } else {
      PvDurumSifirla;
      PvKaySifirla;
    }
    return;
  }
  if (bek == 9) {
    // m{a-z}
    if (kod >= 'a' && kod <= 'z') {
      I64 ix = kod - 'a';
      pv_mk_sat[ix] = pv_csat;
      pv_mk_b[ix] = pv_cb;
      pv_mk_var[ix] = 1;
    }
    PvDurumSifirla;
    PvKaySifirla;
    return;
  }
  if (bek == 10 || bek == 11) {
    // '{a-z} ya da `{a-z}
    if (kod >= 'a' && kod <= 'z') {
      I64 ix = kod - 'a';
      if (pv_mk_var[ix]) {
        if (pv_op) PvKayEkle(tus);
        I64 ts = pv_mk_sat[ix];
        if (ts >= pv_nsat) ts = pv_nsat - 1;
        I64 tb = pv_mk_b[ix];
        if (bek == 10) tb = PvIlkDolu(ts);
        else if (tb > pv_len[ts]) tb = pv_len[ts];
        PvHareketUygula(ts, tb, bek == 10, 0, 0);
        return;
      } else {
        PvHata("İşaret tanımlı değil");
      }
    }
    PvDurumSifirla;
    PvKaySifirla;
    return;
  }
  if (bek == 12 || bek == 13) {
    // i/a metin nesnesi
    I64 ic = (bek == 12);
    I64 s1 = 0, b1 = 0, s2 = 0, b2 = 0;
    I64 r = PvMetinNesne(ic, kod, &s1, &b1, &s2, &b2);
    if (r > 0) {
      if (pv_mod == pv_MOD_GOR || pv_mod == pv_MOD_GSAT) {
        pv_mod = pv_MOD_GOR;
        pv_v_sat = s1; pv_v_b = b1;
        pv_csat = s2; pv_cb = b2;
        if (b2 > 0 && (s2 > s1 || b2 > b1)) pv_cb = PvUtfPrev(pv_sat[s2], b2);
        PvImlecDuzelt(0);
        pv_hedef_x = PvSutunX(pv_csat, pv_cb);
        PvDurumSifirla;
        pv_kirli = 1;
        return;
      }
      if (pv_op) {
        PvKayEkle(tus);
        I64 op = pv_op;
        PvDurumSifirla;
        if (r == 2 && op == 'c') {
          pv_csat = s1; pv_cb = b1;
          PvGrupBasla;
          pv_mod = pv_MOD_EKLE;
          pv_kirli = 1;
        } else if (r == 1) {
          PvIslecUygula(op, s1, b1, s2, b2, op == '>' || op == '<', 1);
        } else {
          PvKaySifirla;
        }
        return;
      }
    }
    PvDurumSifirla;
    PvKaySifirla;
  }
}

// ---- NORMAL mod tuş işleyici

U0 PvTusNormal(I64 tus)
{
  I64 kod = tus & 0x1FFFFF;
  I64 ctrl = (tus & pv_CTRL) != 0;

  if (pv_bekle) {
    PvBekleyenIsle(tus);
    return;
  }

  // Esc her bekleyen durumu iptal eder
  if (kod == 27) {
    PvDurumSifirla;
    PvKaySifirla;
    pv_kirli = 1;
    return;
  }

  // Ctrl+R: yinele
  if ((ctrl && (kod == 'r' || kod == 'R')) || kod == 18) {
    I64 say = PvToplamSay;
    PvDurumSifirla;
    PvKaySifirla;
    PvYinele(say);
    return;
  }

  // Sayaç rakamları (0 yalnız sayaç başlamışsa rakamdır)
  if (!ctrl && kod >= '0' && kod <= '9') {
    I64 d = kod - '0';
    if (pv_op) {
      if (d > 0 || pv_op_say > 0) {
        if (pv_op_say < 10000) pv_op_say = pv_op_say * 10 + d;
        PvKayEkle(tus);
        pv_kirli = 1;
        return;
      }
    } else if (d > 0 || pv_say > 0) {
      if (pv_say < 10000) pv_say = pv_say * 10 + d;
      PvKayEkle(tus);
      pv_kirli = 1;
      return;
    }
  }

  I64 say = PvToplamSay;
  I64 say_v = (pv_say > 0 || pv_op_say > 0);

  // Bekleyen işleç varken çift işleç (dd, cc, yy, >>, <<) veya metin nesnesi (i/a)
  if (pv_op) {
    if (!ctrl && kod == pv_op) {
      PvKayEkle(tus);
      I64 op = pv_op;
      I64 s2 = pv_csat + say - 1;
      if (s2 >= pv_nsat) s2 = pv_nsat - 1;
      PvDurumSifirla;
      PvIslecUygula(op, pv_csat, 0, s2, 0, 1, 1);
      return;
    }
    if (!ctrl && (kod == 'i' || kod == 'a')) {
      PvKayEkle(tus);
      if (kod == 'i') pv_bekle = 12; else pv_bekle = 13;
      return;
    }
  }

  // İki tuşlu önekler (işleçle de çalışabilenler)
  if (!ctrl && kod == 'g') { PvKayEkle(tus); pv_bekle = 1; return; }
  if (!ctrl && kod == 'f') { PvKayEkle(tus); pv_bekle = 5; return; }
  if (!ctrl && kod == 'F') { PvKayEkle(tus); pv_bekle = 6; return; }
  if (!ctrl && kod == 't') { PvKayEkle(tus); pv_bekle = 7; return; }
  if (!ctrl && kod == 'T') { PvKayEkle(tus); pv_bekle = 8; return; }
  if (!ctrl && kod == 39)  { PvKayEkle(tus); pv_bekle = 10; return; }
  if (!ctrl && kod == '`') { PvKayEkle(tus); pv_bekle = 11; return; }

  // Ortak hareketler (h j k l, w b e W B E, 0 ^ $, G, Ctrl+D/U/F/B, H M L, { }, %, ; ,)
  if (pv_op) PvKayEkle(tus);
  if (PvOrtakHareket(kod, ctrl, say, say_v)) return;

  // İşleç bekleniyordu ama geçersiz hareket geldi -> iptal
  if (pv_op) {
    PvDurumSifirla;
    PvKaySifirla;
    pv_kirli = 1;
    return;
  }

  if (ctrl) return;

  // İşleçler: d, c, y, >, <
  if (kod == 'd' || kod == 'c' || kod == 'y' || kod == '>' || kod == '<') {
    pv_op = kod;
    PvKayEkle(tus);
    pv_kirli = 1;
    return;
  }

  // İki tuşlu NORMAL komutları: z, Z, r, m
  if (kod == 'z') { pv_bekle = 2; return; }
  if (kod == 'Z') { pv_bekle = 3; return; }
  if (kod == 'r') { PvKayEkle(tus); pv_bekle = 4; return; }
  if (kod == 'm') { pv_bekle = 9; return; }

  // Ekleme moduna girişler: i a I A o O R
  if (kod == 'i') {
    PvKayEkle(tus);
    PvDurumSifirla;
    PvGrupBasla;
    pv_mod = pv_MOD_EKLE;
    pv_kirli = 1;
    return;
  }
  if (kod == 'a') {
    PvKayEkle(tus);
    PvDurumSifirla;
    if (pv_len[pv_csat] > 0) pv_cb += PvUtfLen(pv_sat[pv_csat], pv_len[pv_csat], pv_cb);
    PvGrupBasla;
    pv_mod = pv_MOD_EKLE;
    pv_kirli = 1;
    return;
  }
  if (kod == 'I') {
    PvKayEkle(tus);
    PvDurumSifirla;
    pv_cb = PvIlkDolu(pv_csat);
    PvGrupBasla;
    pv_mod = pv_MOD_EKLE;
    pv_kirli = 1;
    return;
  }
  if (kod == 'A') {
    PvKayEkle(tus);
    PvDurumSifirla;
    pv_cb = pv_len[pv_csat];
    PvGrupBasla;
    pv_mod = pv_MOD_EKLE;
    pv_kirli = 1;
    return;
  }
  if (kod == 'o' || kod == 'O') {
    PvKayEkle(tus);
    PvDurumSifirla;
    PvSatirAc(kod == 'o');
    return;
  }
  if (kod == 'R') {
    PvKayEkle(tus);
    PvDurumSifirla;
    PvGrupBasla;
    pv_mod = pv_MOD_DEG;
    pv_kirli = 1;
    return;
  }

  // Tek tuşlu düzenlemeler: x X s S C D J ~ p P
  if (kod == 'x' || kod == pv_DEL) {
    PvKayEkle(tus);
    PvDurumSifirla;
    I64 len = pv_len[pv_csat], son = pv_cb, k;
    for (k = 0; k < say && son < len; k++) son += PvUtfLen(pv_sat[pv_csat], len, son);
    if (son > pv_cb) {
      PvAralikSil(pv_csat, pv_cb, pv_csat, son, 0, 0);
      pv_hedef_x = PvSutunX(pv_csat, pv_cb);
      PvKaySabitle;
    } else {
      PvKaySifirla;
    }
    return;
  }
  if (kod == 'X') {
    PvKayEkle(tus);
    PvDurumSifirla;
    I64 bas = pv_cb, k;
    for (k = 0; k < say && bas > 0; k++) bas = PvUtfPrev(pv_sat[pv_csat], bas);
    if (bas < pv_cb) {
      PvAralikSil(pv_csat, bas, pv_csat, pv_cb, 0, 0);
      pv_hedef_x = PvSutunX(pv_csat, pv_cb);
      PvKaySabitle;
    } else {
      PvKaySifirla;
    }
    return;
  }
  if (kod == 's') {
    PvKayEkle(tus);
    PvDurumSifirla;
    I64 len = pv_len[pv_csat], son = pv_cb, k;
    for (k = 0; k < say && son < len; k++) son += PvUtfLen(pv_sat[pv_csat], len, son);
    PvGrupBasla;
    if (son > pv_cb) PvAralikSil(pv_csat, pv_cb, pv_csat, son, 0, 1);
    pv_mod = pv_MOD_EKLE;
    pv_kirli = 1;
    return;
  }
  if (kod == 'S') {
    PvKayEkle(tus);
    PvDurumSifirla;
    I64 s2 = pv_csat + say - 1;
    if (s2 >= pv_nsat) s2 = pv_nsat - 1;
    PvGrupBasla;
    PvSatirlariSil(pv_csat, s2, 1);
    pv_mod = pv_MOD_EKLE;
    pv_kirli = 1;
    return;
  }
  if (kod == 'C') {
    PvKayEkle(tus);
    PvDurumSifirla;
    I64 s2 = pv_csat + say - 1;
    if (s2 >= pv_nsat) s2 = pv_nsat - 1;
    PvGrupBasla;
    PvAralikSil(pv_csat, pv_cb, s2, pv_len[s2], 0, 1);
    pv_mod = pv_MOD_EKLE;
    pv_kirli = 1;
    return;
  }
  if (kod == 'D') {
    PvKayEkle(tus);
    PvDurumSifirla;
    I64 s2 = pv_csat + say - 1;
    if (s2 >= pv_nsat) s2 = pv_nsat - 1;
    PvAralikSil(pv_csat, pv_cb, s2, pv_len[s2], 0, 0);
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    PvKaySabitle;
    return;
  }
  if (kod == 'J') {
    PvKayEkle(tus);
    PvDurumSifirla;
    I64 ekl = say - 1;
    if (ekl < 1) ekl = 1;
    PvBirlestir(pv_csat, pv_csat + ekl);
    PvKaySabitle;
    return;
  }
  if (kod == '~') {
    PvKayEkle(tus);
    PvDurumSifirla;
    I64 len = pv_len[pv_csat], son = pv_cb, k;
    for (k = 0; k < say && son < len; k++) son += PvUtfLen(pv_sat[pv_csat], len, son);
    if (son > pv_cb) {
      PvHarfBoyu(pv_csat, pv_cb, pv_csat, son, 0, 0);
      PvKaySabitle;
    } else {
      PvKaySifirla;
    }
    return;
  }
  if (kod == 'p' || kod == 'P') {
    PvKayEkle(tus);
    PvDurumSifirla;
    PvYapistir(kod == 'p', say);
    PvKaySabitle;
    return;
  }

  // Geri alma (u) ve nokta yineleme (.)
  if (kod == 'u') {
    PvDurumSifirla;
    PvKaySifirla;
    PvGeriAl(say);
    return;
  }
  if (kod == '.') {
    I64 ys = pv_say;
    PvDurumSifirla;
    PvKaySifirla;
    PvNoktaCalis(ys);
    return;
  }

  // Görsel mod (v, V)
  if (kod == 'v' || kod == 'V') {
    PvDurumSifirla;
    PvKaySifirla;
    pv_v_sat = pv_csat;
    pv_v_b = pv_cb;
    if (kod == 'v') pv_mod = pv_MOD_GOR; else pv_mod = pv_MOD_GSAT;
    pv_kirli = 1;
    return;
  }

  // Komut satırı ve arama (: / ? n N * #)
  if (kod == ':' || kod == '/' || kod == '?') {
    PvDurumSifirla;
    PvKaySifirla;
    pv_girdi[0] = 0;
    pv_girdi_n = 0;
    pv_girdi_im = 0;
    if (kod == ':') pv_mod = pv_MOD_KOM;
    else if (kod == '/') pv_mod = pv_MOD_ARA;
    else pv_mod = pv_MOD_ARAG;
    pv_kirli = 1;
    return;
  }
  if (kod == 'n' || kod == 'N') {
    PvDurumSifirla;
    PvKaySifirla;
    I64 yon = pv_ara_yon;
    if (yon == 0) yon = 1;
    if (kod == 'N') yon = -yon;
    PvAraBul(yon, say);
    return;
  }
  if (kod == '*' || kod == '#') {
    PvDurumSifirla;
    PvKaySifirla;
    if (kod == '*') PvKelimeAra(1, say); else PvKelimeAra(-1, say);
    return;
  }

  PvDurumSifirla;
  PvKaySifirla;
}

// ---- VISUAL ve VISUAL LINE tuş işleyici

U0 PvGorselAralik(I64 *s1, I64 *b1, I64 *s2, I64 *b2)
{
  I64 a_s = pv_v_sat, a_b = pv_v_b;
  I64 c_s = pv_csat,  c_b = pv_cb;
  if (a_s > c_s || (a_s == c_s && a_b > c_b)) {
    *s1 = c_s; *b1 = c_b;
    *s2 = a_s; *b2 = a_b;
  } else {
    *s1 = a_s; *b1 = a_b;
    *s2 = c_s; *b2 = c_b;
  }
  // Görsel seçim bitiş karakterini kapsar
  if (*b2 < pv_len[*s2]) *b2 += PvUtfLen(pv_sat[*s2], pv_len[*s2], *b2);
}

U0 PvTusGorsel(I64 tus)
{
  I64 kod = tus & 0x1FFFFF;
  I64 ctrl = (tus & pv_CTRL) != 0;

  if (pv_bekle) {
    PvBekleyenIsle(tus);
    return;
  }
  if (kod == 27) {
    PvDurumSifirla;
    pv_mod = pv_MOD_NORM;
    pv_kirli = 1;
    return;
  }
  if (!ctrl && kod == 'v') {
    PvDurumSifirla;
    if (pv_mod == pv_MOD_GOR) pv_mod = pv_MOD_NORM;
    else pv_mod = pv_MOD_GOR;
    pv_kirli = 1;
    return;
  }
  if (!ctrl && kod == 'V') {
    PvDurumSifirla;
    if (pv_mod == pv_MOD_GSAT) pv_mod = pv_MOD_NORM;
    else pv_mod = pv_MOD_GSAT;
    pv_kirli = 1;
    return;
  }
  if (!ctrl && kod == 'o') {
    I64 ts = pv_v_sat, tb = pv_v_b;
    pv_v_sat = pv_csat; pv_v_b = pv_cb;
    pv_csat = ts; pv_cb = tb;
    PvImlecDuzelt(0);
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    pv_kirli = 1;
    return;
  }
  if (!ctrl && kod >= '0' && kod <= '9') {
    I64 d = kod - '0';
    if (d > 0 || pv_say > 0) {
      if (pv_say < 10000) pv_say = pv_say * 10 + d;
      pv_kirli = 1;
      return;
    }
  }
  I64 say = PvToplamSay;
  I64 say_v = (pv_say > 0);

  if (!ctrl && kod == 'g') { pv_bekle = 1; return; }
  if (!ctrl && kod == 'f') { pv_bekle = 5; return; }
  if (!ctrl && kod == 'F') { pv_bekle = 6; return; }
  if (!ctrl && kod == 't') { pv_bekle = 7; return; }
  if (!ctrl && kod == 'T') { pv_bekle = 8; return; }
  if (!ctrl && kod == 39)  { pv_bekle = 10; return; }
  if (!ctrl && kod == '`') { pv_bekle = 11; return; }
  if (!ctrl && kod == 'i') { pv_bekle = 12; return; }
  if (!ctrl && kod == 'a') { pv_bekle = 13; return; }

  if (PvOrtakHareket(kod, ctrl, say, say_v)) return;
  if (ctrl) return;

  I64 s1 = 0, b1 = 0, s2 = 0, b2 = 0;
  I64 sat_mi = (pv_mod == pv_MOD_GSAT);
  PvGorselAralik(&s1, &b1, &s2, &b2);

  if (kod == 'd' || kod == 'x') {
    PvDurumSifirla;
    pv_mod = pv_MOD_NORM;
    PvAralikSil(s1, b1, s2, b2, sat_mi, 0);
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    return;
  }
  if (kod == 'c') {
    PvDurumSifirla;
    PvGrupBasla;
    PvAralikSil(s1, b1, s2, b2, sat_mi, 1);
    pv_mod = pv_MOD_EKLE;
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    return;
  }
  if (kod == 'y') {
    PvDurumSifirla;
    pv_mod = pv_MOD_NORM;
    if (sat_mi) PvRegAlSatir(s1, s2);
    else PvRegAlAralik(s1, b1, s2, b2);
    pv_csat = s1;
    if (sat_mi) pv_cb = PvIlkDolu(s1); else pv_cb = b1;
    PvImlecDuzelt(0);
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    pv_kirli = 1;
    return;
  }
  if (kod == '>' || kod == '<') {
    PvDurumSifirla;
    pv_mod = pv_MOD_NORM;
    PvGirinti(s1, s2, kod == '>', say);
    return;
  }
  if (kod == 'J') {
    PvDurumSifirla;
    pv_mod = pv_MOD_NORM;
    if (s1 == s2) PvBirlestir(s1, s1 + 1);
    else PvBirlestir(s1, s2);
    return;
  }
  if (kod == '~' || kod == 'u' || kod == 'U') {
    PvDurumSifirla;
    pv_mod = pv_MOD_NORM;
    I64 tur = 0;
    if (kod == 'u') tur = 1;
    else if (kod == 'U') tur = 2;
    PvHarfBoyu(s1, b1, s2, b2, sat_mi, tur);
    pv_csat = s1;
    if (!sat_mi) pv_cb = b1;
    PvImlecDuzelt(0);
    return;
  }
  if (kod == 'n' || kod == 'N') {
    PvDurumSifirla;
    I64 yon = pv_ara_yon;
    if (yon == 0) yon = 1;
    if (kod == 'N') yon = -yon;
    PvAraBul(yon, say);
    return;
  }
}

// ---- INSERT mod tuş işleyici

U0 PvEkleBayt(U8 *veri, I64 vlen)
{
  I64 sat = pv_csat, len = pv_len[sat], b = pv_cb;
  I64 nlen = len + vlen, cap = 0;
  U8 *ns = PvSatirKopya(NULL, nlen, &cap);
  if (b > 0) MemCpy(ns, pv_sat[sat], b);
  if (vlen > 0) MemCpy(ns + b, veri, vlen);
  I64 sag = len - b;
  if (sag > 0) MemCpy(ns + b + vlen, pv_sat[sat] + b, sag);
  ns[nlen] = 0;
  PvSatirGuncelle(sat, ns, nlen, cap, b + vlen);
  pv_hedef_x = PvSutunX(pv_csat, pv_cb);
}

U0 PvEkleGeriSil()
{
  I64 sat = pv_csat, b = pv_cb;
  if (b > 0) {
    I64 p = PvUtfPrev(pv_sat[sat], b);
    I64 len = pv_len[sat], sag = len - b;
    I64 nlen = p + sag, cap = 0;
    U8 *ns = PvSatirKopya(NULL, nlen, &cap);
    if (p > 0) MemCpy(ns, pv_sat[sat], p);
    if (sag > 0) MemCpy(ns + p, pv_sat[sat] + b, sag);
    ns[nlen] = 0;
    PvSatirGuncelle(sat, ns, nlen, cap, p);
  } else if (sat > 0) {
    I64 ust_l = pv_len[sat - 1], alt_l = pv_len[sat];
    I64 nlen = ust_l + alt_l, cap = 0;
    U8 *ns = PvSatirKopya(NULL, nlen, &cap);
    if (ust_l > 0) MemCpy(ns, pv_sat[sat - 1], ust_l);
    if (alt_l > 0) MemCpy(ns + ust_l, pv_sat[sat], alt_l);
    ns[nlen] = 0;
    U8 *ys[1]; I64 yl[1], yc[1]; U8 yr[1];
    ys[0] = ns; yl[0] = nlen; yc[0] = cap; yr[0] = pv_crlf[sat];
    PvDegistir(sat - 1, 2, ys, yl, yc, yr, 1, sat - 1, ust_l);
  }
  pv_hedef_x = PvSutunX(pv_csat, pv_cb);
}

U0 PvEkleSil()
{
  I64 sat = pv_csat, b = pv_cb, len = pv_len[sat];
  if (b < len) {
    I64 u = PvUtfLen(pv_sat[sat], len, b);
    I64 sag = len - (b + u);
    I64 nlen = b + sag, cap = 0;
    U8 *ns = PvSatirKopya(NULL, nlen, &cap);
    if (b > 0) MemCpy(ns, pv_sat[sat], b);
    if (sag > 0) MemCpy(ns + b, pv_sat[sat] + b + u, sag);
    ns[nlen] = 0;
    PvSatirGuncelle(sat, ns, nlen, cap, b);
  } else if (sat + 1 < pv_nsat) {
    I64 alt_l = pv_len[sat + 1];
    I64 nlen = len + alt_l, cap = 0;
    U8 *ns = PvSatirKopya(NULL, nlen, &cap);
    if (len > 0) MemCpy(ns, pv_sat[sat], len);
    if (alt_l > 0) MemCpy(ns + len, pv_sat[sat + 1], alt_l);
    ns[nlen] = 0;
    U8 *ys[1]; I64 yl[1], yc[1]; U8 yr[1];
    ys[0] = ns; yl[0] = nlen; yc[0] = cap; yr[0] = pv_crlf[sat + 1];
    PvDegistir(sat, 2, ys, yl, yc, yr, 1, sat, len);
  }
  pv_hedef_x = PvSutunX(pv_csat, pv_cb);
}

U0 PvEkleEnter()
{
  I64 sat = pv_csat, b = pv_cb, len = pv_len[sat];
  U8 *s = pv_sat[sat];
  // Otomatik girinti: satır başındaki boşluk/sekmeyi koru (imlece kadar)
  I64 gl = 0;
  while (gl < b && (s[gl] == ' ' || s[gl] == 9)) gl++;
  I64 sag = len - b;
  I64 cap1 = 0, cap2 = 0;
  U8 *ys[2]; I64 yl[2], yc[2]; U8 yr[2];
  ys[0] = PvSatirKopya(s, b, &cap1);
  yl[0] = b; yc[0] = cap1; yr[0] = pv_crlf[sat];
  ys[1] = PvSatirKopya(NULL, gl + sag, &cap2);
  if (gl > 0) MemCpy(ys[1], s, gl);
  if (sag > 0) MemCpy(ys[1] + gl, s + b, sag);
  ys[1][gl + sag] = 0;
  yl[1] = gl + sag; yc[1] = cap2; yr[1] = pv_crlf[sat];
  PvDegistir(sat, 1, ys, yl, yc, yr, 2, sat + 1, gl);
  pv_hedef_x = PvSutunX(pv_csat, pv_cb);
}

U0 PvEkleCtrlW()
{
  I64 sat = pv_csat, b = pv_cb;
  if (b == 0) {
    PvEkleGeriSil;
    return;
  }
  U8 *s = pv_sat[sat];
  I64 len = pv_len[sat], p = b;
  while (p > 0) {
    I64 pr = PvUtfPrev(s, p);
    I64 cp = PvUtfCoz(s, len, pr);
    if (cp != ' ' && cp != 9) break;
    p = pr;
  }
  if (p > 0) {
    I64 pr = PvUtfPrev(s, p);
    I64 cl = PvSinif(PvUtfCoz(s, len, pr));
    p = pr;
    while (p > 0) {
      pr = PvUtfPrev(s, p);
      if (PvSinif(PvUtfCoz(s, len, pr)) != cl) break;
      p = pr;
    }
  }
  I64 sag = len - b;
  I64 nlen = p + sag, cap = 0;
  U8 *ns = PvSatirKopya(NULL, nlen, &cap);
  if (p > 0) MemCpy(ns, s, p);
  if (sag > 0) MemCpy(ns + p, s + b, sag);
  ns[nlen] = 0;
  PvSatirGuncelle(sat, ns, nlen, cap, p);
  pv_hedef_x = PvSutunX(pv_csat, pv_cb);
}

U0 PvTusEkle(I64 tus)
{
  I64 kod = tus & 0x1FFFFF;
  I64 ctrl = (tus & pv_CTRL) != 0;

  if (kod == 27) {
    PvKayEkle(tus);
    PvKaySabitle;
    pv_etkin_grp = 0;
    pv_mod = pv_MOD_NORM;
    if (pv_cb > 0) pv_cb = PvUtfPrev(pv_sat[pv_csat], pv_cb);
    PvImlecDuzelt(0);
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    pv_kirli = 1;
    return;
  }

  PvKayEkle(tus);

  if ((ctrl && (kod == 'w' || kod == 'W')) || kod == 23) {
    PvEkleCtrlW;
    return;
  }
  if (kod == 8) { PvEkleGeriSil; return; }
  if (kod == pv_DEL) { PvEkleSil; return; }
  if (kod == 10) { PvEkleEnter; return; }
  if (kod == 9) {
    // Sonraki pv_ts katına kadar boşluk ekle
    I64 x = PvSutunX(pv_csat, pv_cb);
    I64 ek = pv_ts - (x % pv_ts);
    U8 bos[16];
    I64 i;
    for (i = 0; i < ek; i++) bos[i] = ' ';
    PvEkleBayt(bos, ek);
    return;
  }
  if (kod == pv_SOL) {
    if (pv_cb > 0) pv_cb = PvUtfPrev(pv_sat[pv_csat], pv_cb);
    else if (pv_csat > 0) { pv_csat--; pv_cb = pv_len[pv_csat]; }
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    pv_kirli = 1;
    return;
  }
  if (kod == pv_SAG) {
    if (pv_cb < pv_len[pv_csat]) pv_cb += PvUtfLen(pv_sat[pv_csat], pv_len[pv_csat], pv_cb);
    else if (pv_csat + 1 < pv_nsat) { pv_csat++; pv_cb = 0; }
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    pv_kirli = 1;
    return;
  }
  if (kod == pv_YUKARI) {
    if (pv_csat > 0) {
      pv_csat--;
      pv_cb = PvXSutun(pv_csat, pv_hedef_x, 1);
      pv_kirli = 1;
    }
    return;
  }
  if (kod == pv_ASAGI) {
    if (pv_csat + 1 < pv_nsat) {
      pv_csat++;
      pv_cb = PvXSutun(pv_csat, pv_hedef_x, 1);
      pv_kirli = 1;
    }
    return;
  }
  if (kod == pv_HOME) { pv_cb = 0; pv_hedef_x = 0; pv_kirli = 1; return; }
  if (kod == pv_END)  { pv_cb = pv_len[pv_csat]; pv_hedef_x = PvSutunX(pv_csat, pv_cb); pv_kirli = 1; return; }

  if (!ctrl && kod >= 32 && kod < pv_OZEL) {
    U8 ubuf[4];
    I64 nu = PvUtfKod(kod, ubuf);
    PvEkleBayt(ubuf, nu);
  }
}

// ---- REPLACE (R) mod tuş işleyici

U0 PvTusDegistir(I64 tus)
{
  I64 kod = tus & 0x1FFFFF;
  I64 ctrl = (tus & pv_CTRL) != 0;

  if (kod == 27) {
    PvKayEkle(tus);
    PvKaySabitle;
    pv_etkin_grp = 0;
    pv_mod = pv_MOD_NORM;
    if (pv_cb > 0) pv_cb = PvUtfPrev(pv_sat[pv_csat], pv_cb);
    PvImlecDuzelt(0);
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    pv_kirli = 1;
    return;
  }
  PvKayEkle(tus);
  if (kod == 8) {
    if (pv_cb > 0) pv_cb = PvUtfPrev(pv_sat[pv_csat], pv_cb);
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    pv_kirli = 1;
    return;
  }
  if (kod == 10) { PvEkleEnter; return; }
  if (!ctrl && kod >= 32 && kod < pv_OZEL) {
    U8 ubuf[4];
    I64 nu = PvUtfKod(kod, ubuf);
    I64 sat = pv_csat, len = pv_len[sat], b = pv_cb;
    if (b >= len) {
      PvEkleBayt(ubuf, nu);
    } else {
      I64 eski_u = PvUtfLen(pv_sat[sat], len, b);
      I64 sag = len - (b + eski_u);
      I64 nlen = b + nu + sag, cap = 0;
      U8 *ns = PvSatirKopya(NULL, nlen, &cap);
      if (b > 0) MemCpy(ns, pv_sat[sat], b);
      MemCpy(ns + b, ubuf, nu);
      if (sag > 0) MemCpy(ns + b + nu, pv_sat[sat] + b + eski_u, sag);
      ns[nlen] = 0;
      PvSatirGuncelle(sat, ns, nlen, cap, b + nu);
      pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    }
  }
}

// ---- Komut (:) ve Arama (/ ?) satırı tuş işleyici

U0 PvTusGirdi(I64 tus)
{
  I64 kod = tus & 0x1FFFFF;
  I64 ctrl = (tus & pv_CTRL) != 0;

  if (kod == 27) {
    pv_mod = pv_MOD_NORM;
    pv_kirli = 1;
    return;
  }
  if (kod == 10) {
    I64 mod = pv_mod;
    pv_mod = pv_MOD_NORM;
    pv_kirli = 1;
    if (mod == pv_MOD_KOM) {
      PvKomutCalistir;
    } else {
      if (pv_girdi_n > 0) {
        MemCpy(pv_ara, pv_girdi, pv_girdi_n + 1);
        pv_ara_n = pv_girdi_n;
        pv_ara_tam = 0;
      }
      if (mod == pv_MOD_ARA) pv_ara_yon = 1; else pv_ara_yon = -1;
      PvAraBul(pv_ara_yon, 1);
    }
    return;
  }
  if (kod == 8) {
    if (pv_girdi_n == 0) {
      pv_mod = pv_MOD_NORM;
      pv_kirli = 1;
      return;
    }
    if (pv_girdi_im > 0) {
      I64 p = PvUtfPrev(pv_girdi, pv_girdi_im);
      I64 sag = pv_girdi_n - pv_girdi_im;
      if (sag > 0) MemCpy(pv_girdi + p, pv_girdi + pv_girdi_im, sag);
      pv_girdi_n = p + sag;
      pv_girdi[pv_girdi_n] = 0;
      pv_girdi_im = p;
      pv_kirli = 1;
    }
    return;
  }
  if (kod == pv_DEL) {
    if (pv_girdi_im < pv_girdi_n) {
      I64 u = PvUtfLen(pv_girdi, pv_girdi_n, pv_girdi_im);
      I64 sag = pv_girdi_n - (pv_girdi_im + u);
      if (sag > 0) MemCpy(pv_girdi + pv_girdi_im, pv_girdi + pv_girdi_im + u, sag);
      pv_girdi_n -= u;
      pv_girdi[pv_girdi_n] = 0;
      pv_kirli = 1;
    }
    return;
  }
  if (kod == pv_SOL) {
    if (pv_girdi_im > 0) pv_girdi_im = PvUtfPrev(pv_girdi, pv_girdi_im);
    pv_kirli = 1;
    return;
  }
  if (kod == pv_SAG) {
    if (pv_girdi_im < pv_girdi_n) pv_girdi_im += PvUtfLen(pv_girdi, pv_girdi_n, pv_girdi_im);
    pv_kirli = 1;
    return;
  }
  if (kod == pv_HOME) { pv_girdi_im = 0; pv_kirli = 1; return; }
  if (kod == pv_END)  { pv_girdi_im = pv_girdi_n; pv_kirli = 1; return; }

  if (!ctrl && kod >= 32 && kod < pv_OZEL) {
    U8 ubuf[4];
    I64 nu = PvUtfKod(kod, ubuf);
    if (pv_girdi_n + nu < 252) {
      I64 sag = pv_girdi_n - pv_girdi_im;
      if (sag > 0) MemCpy(pv_girdi + pv_girdi_im + nu, pv_girdi + pv_girdi_im, sag);
      MemCpy(pv_girdi + pv_girdi_im, ubuf, nu);
      pv_girdi_n += nu;
      pv_girdi[pv_girdi_n] = 0;
      pv_girdi_im += nu;
      pv_kirli = 1;
    }
  }
}

// ---- Kurtarma sorusu tuş işleyici ("Kurtarma dosyası var: E aç, S sil")

U0 PvTusKurtarma(I64 tus)
{
  I64 kod = tus & 0x1FFFFF;
  if (kod == 'e' || kod == 'E' || kod == 10) {
    pv_mod = pv_MOD_NORM;
    if (!PvKurtarmaYukle) PvDosyaAc(pv_acilacak);
    pv_kirli = 1;
    return;
  }
  if (kod == 's' || kod == 'S') {
    Del(pv_kurt_yol);
    pv_kurt_yazildi = 0;
    pv_mod = pv_MOD_NORM;
    PvDosyaAc(pv_acilacak);
    PvIleti("Kurtarma dosyası silindi");
    return;
  }
  if (kod == 27) {
    pv_mod = pv_MOD_NORM;
    PvDosyaAc(pv_acilacak);
    return;
  }
}

// Üst düzey tuş dağıtıcı (OutMem yakalamalı)
U0 PvTusIsle(I64 tus)
{
  pv_ileti[0] = 0;
  pv_ileti_hata = 0;
  try {
    if (pv_mod == pv_MOD_KURT) PvTusKurtarma(tus);
    else if (pv_mod == pv_MOD_NORM) PvTusNormal(tus);
    else if (pv_mod == pv_MOD_EKLE) PvTusEkle(tus);
    else if (pv_mod == pv_MOD_DEG)  PvTusDegistir(tus);
    else if (pv_mod == pv_MOD_GOR || pv_mod == pv_MOD_GSAT) PvTusGorsel(tus);
    else PvTusGirdi(tus);
  } catch {
    pv_etkin_grp = 0;
    pv_dot_calis = 0;
    PvDurumSifirla;
    PvKaySifirla;
    if (pv_mod == pv_MOD_EKLE || pv_mod == pv_MOD_DEG) pv_mod = pv_MOD_NORM;
    PvImlecDuzelt(0);
    PvHata(pv_m_oom);
  }
}

// ============================================================
// Fare Desteği
// ============================================================

I64 PvKenarGen()
{
  if (!pv_numara) return 0;
  I64 bas = PvBasamak(pv_nsat);
  if (bas < 3) bas = 3;
  I64 g = bas + 1;
  if (g > pv_sut - 4) return 0;
  return g;
}

U0 PvFareKonum(I64 mx, I64 my, I64 *os, I64 *ob)
{
  I64 metin_sat = pv_sat_ekr - 2;
  if (metin_sat < 1) metin_sat = 1;
  I64 kenar = PvKenarGen;
  I64 r = my / 8;
  if (r < 0) r = 0;
  if (r >= metin_sat) r = metin_sat - 1;
  I64 sat = pv_ust + r;
  if (sat >= pv_nsat) sat = pv_nsat - 1;
  if (sat < 0) sat = 0;
  I64 sx = mx / 8 - kenar + pv_sol;
  if (sx < 0) sx = 0;
  I64 ekle = (pv_mod == pv_MOD_EKLE || pv_mod == pv_MOD_DEG);
  *os = sat;
  *ob = PvXSutun(sat, sx, ekle);
}

U0 PvFareIsle()
{
  I64 btn = MsBtn;
  I64 mx = MsX, my = MsY, tekerlek = MsWheel;
  I64 sol_bas = (btn & 1) != 0;
  I64 once_bas = (pv_fare_b & 1) != 0;
  pv_fare_b = btn;

  if (pv_mod == pv_MOD_KURT) return;
  I64 metin_sat = pv_sat_ekr - 2;
  if (metin_sat < 1) metin_sat = 1;

  // Tekerlek görünümü kaydırır; dışarıda kalan imleç kenardaki satıra çekilir.
  if (tekerlek) {
    I64 son = pv_nsat - metin_sat;
    if (son < pv_ust) son = pv_ust;
    pv_ust += tekerlek * 3;
    if (pv_ust > son) pv_ust = son;
    if (pv_ust < 0) pv_ust = 0;
    I64 ysat = pv_csat;
    if (ysat < pv_ust) ysat = pv_ust;
    if (ysat >= pv_ust + metin_sat) ysat = pv_ust + metin_sat - 1;
    if (ysat != pv_csat) {
      if (pv_mod == pv_MOD_EKLE || pv_mod == pv_MOD_DEG) pv_etkin_grp = 0;
      pv_csat = ysat;
      pv_cb = PvXSutun(pv_csat, pv_hedef_x, pv_mod == pv_MOD_EKLE || pv_mod == pv_MOD_DEG);
    }
    pv_kirli = 1;
  }

  if (sol_bas && !once_bas) {
    if (my >= metin_sat * 8) return;
    if (pv_mod == pv_MOD_KOM || pv_mod == pv_MOD_ARA || pv_mod == pv_MOD_ARAG) {
      pv_mod = pv_MOD_NORM;
    }
    if (pv_mod == pv_MOD_GOR || pv_mod == pv_MOD_GSAT) {
      pv_mod = pv_MOD_NORM;
    }
    PvDurumSifirla;
    I64 sat = 0, b = 0;
    PvFareKonum(mx, my, &sat, &b);
    pv_csat = sat;
    pv_cb = b;
    pv_fare_s = sat;
    pv_fare_col = b;
    pv_fare_suruk = 1;
    pv_hedef_x = PvSutunX(pv_csat, pv_cb);
    pv_kirli = 1;
    return;
  }

  if (sol_bas && once_bas && pv_fare_suruk) {
    // Kenarda sürüklerken dikey kaydır
    if (my < 8 && pv_ust > 0) pv_ust--;
    else if (my >= (metin_sat - 1) * 8 && pv_ust + metin_sat < pv_nsat) pv_ust++;
    I64 sat = 0, b = 0;
    PvFareKonum(mx, my, &sat, &b);
    if (sat != pv_csat || b != pv_cb) {
      if (pv_mod != pv_MOD_GOR && (sat != pv_fare_s || b != pv_fare_col)) {
        if (pv_mod == pv_MOD_EKLE || pv_mod == pv_MOD_DEG) {
          pv_etkin_grp = 0;
        }
        pv_mod = pv_MOD_GOR;
        pv_v_sat = pv_fare_s;
        pv_v_b = pv_fare_col;
      }
      pv_csat = sat;
      pv_cb = b;
      pv_hedef_x = PvSutunX(pv_csat, pv_cb);
      pv_kirli = 1;
    }
    return;
  }

  if (!sol_bas) pv_fare_suruk = 0;
}

// ============================================================
// .HC Sözdizimi Renklendirme (yalnız görünür satırlar için)
// ============================================================

I64 PvSozEs(U8 *s, I64 n, U8 *w)
{
  I64 i = 0;
  while (i < n && w[i]) {
    if (s[i] != w[i]) return 0;
    i++;
  }
  return i == n && w[i] == 0;
}

I64 PvHcTurMu(U8 *s, I64 n)
{
  if (n == 2) {
    if (s[0] == 'U' && (s[1] == '0' || s[1] == '8')) return 1;
    if (s[0] == 'I' && (s[1] == '0' || s[1] == '8')) return 1;
  } else if (n == 3) {
    if (PvSozEs(s, n, "I16") || PvSozEs(s, n, "U16") || PvSozEs(s, n, "I32")
        || PvSozEs(s, n, "U32") || PvSozEs(s, n, "I64") || PvSozEs(s, n, "U64")
        || PvSozEs(s, n, "F64")) return 1;
  } else if (n == 4) {
    if (PvSozEs(s, n, "Bool") || PvSozEs(s, n, "bool") || PvSozEs(s, n, "char")) return 1;
  }
  return 0;
}

I64 PvHcAnahtarMu(U8 *s, I64 n)
{
  if (n < 2 || n > 8) return 0;
  if (PvSozEs(s, n, "if") || PvSozEs(s, n, "else") || PvSozEs(s, n, "while")
      || PvSozEs(s, n, "for") || PvSozEs(s, n, "do") || PvSozEs(s, n, "switch")
      || PvSozEs(s, n, "case") || PvSozEs(s, n, "default") || PvSozEs(s, n, "break")
      || PvSozEs(s, n, "return") || PvSozEs(s, n, "goto") || PvSozEs(s, n, "class")
      || PvSozEs(s, n, "union") || PvSozEs(s, n, "try") || PvSozEs(s, n, "catch")
      || PvSozEs(s, n, "throw") || PvSozEs(s, n, "sizeof") || PvSozEs(s, n, "TRUE")
      || PvSozEs(s, n, "FALSE") || PvSozEs(s, n, "NULL") || PvSozEs(s, n, "public")
      || PvSozEs(s, n, "extern")) return 1;
  return 0;
}

// Görünür satırın ilk 512 baytı için renk dizisi üretir, *yorum blok yorumunu izler
U0 PvHcSatirRenk(I64 sat, U8 *renk, I64 max_b, I64 *yorum, I64 r_yor)
{
  U8 *s = pv_sat[sat];
  I64 len = pv_len[sat], i = 0, k;
  I64 sinir = len;
  if (sinir > max_b) sinir = max_b;
  for (i = 0; i < sinir; i++) renk[i] = pv_R_YAZI;

  i = 0;
  while (i < len) {
    if (*yorum) {
      I64 bas = i;
      while (i < len) {
        if (s[i] == '*' && i + 1 < len && s[i + 1] == '/') {
          *yorum = 0;
          i += 2;
          break;
        }
        i++;
      }
      for (k = bas; k < i && k < sinir; k++) renk[k] = r_yor;
    } else if (s[i] == '/' && i + 1 < len && s[i + 1] == '/') {
      for (k = i; k < sinir; k++) renk[k] = r_yor;
      break;
    } else if (s[i] == '/' && i + 1 < len && s[i + 1] == '*') {
      *yorum = 1;
      I64 bas = i;
      i += 2;
      while (i < len) {
        if (s[i] == '*' && i + 1 < len && s[i + 1] == '/') {
          *yorum = 0;
          i += 2;
          break;
        }
        i++;
      }
      for (k = bas; k < i && k < sinir; k++) renk[k] = r_yor;
    } else if (s[i] == '"' || s[i] == 39) {
      U8 q = s[i];
      I64 bas = i++;
      while (i < len) {
        if (s[i] == '\\' && i + 1 < len) i += 2;
        else if (s[i] == q) { i++; break; }
        else i++;
      }
      for (k = bas; k < i && k < sinir; k++) renk[k] = pv_R_VURGU;
    } else if (s[i] == '#') {
      I64 bas = i++;
      while (i < len && ((s[i] >= 'a' && s[i] <= 'z') || (s[i] >= 'A' && s[i] <= 'Z') || s[i] == '_')) i++;
      for (k = bas; k < i && k < sinir; k++) renk[k] = pv_R_VURGU;
    } else if (s[i] >= '0' && s[i] <= '9') {
      I64 bas = i++;
      while (i < len && ((s[i] >= '0' && s[i] <= '9') || (s[i] >= 'a' && s[i] <= 'f')
             || (s[i] >= 'A' && s[i] <= 'F') || s[i] == 'x' || s[i] == 'X' || s[i] == '.')) i++;
      for (k = bas; k < i && k < sinir; k++) renk[k] = pv_R_VURGU;
    } else if ((s[i] >= 'a' && s[i] <= 'z') || (s[i] >= 'A' && s[i] <= 'Z') || s[i] == '_') {
      I64 bas = i++;
      while (i < len && ((s[i] >= 'a' && s[i] <= 'z') || (s[i] >= 'A' && s[i] <= 'Z')
             || (s[i] >= '0' && s[i] <= '9') || s[i] == '_')) i++;
      I64 wlen = i - bas;
      U8 r = pv_R_YAZI;
      if (PvHcTurMu(s + bas, wlen)) r = pv_R_BAG;
      else if (PvHcAnahtarMu(s + bas, wlen)) r = pv_R_BASLIK;
      if (r != pv_R_YAZI) {
        for (k = bas; k < i && k < sinir; k++) renk[k] = r;
      }
    } else {
      i++;
    }
  }
}

// ============================================================
// Ekran Çizimi (yalnız görünür satırlar, GrFlip bir kez)
// ============================================================

U0 PvKaydirAyarla()
{
  I64 metin_sat = pv_sat_ekr - 2;
  if (metin_sat < 1) metin_sat = 1;
  I64 kenar = PvKenarGen;
  I64 metin_sut = pv_sut - kenar;
  if (metin_sut < 1) metin_sut = 1;

  if (pv_csat < pv_ust) pv_ust = pv_csat;
  if (pv_csat >= pv_ust + metin_sat) pv_ust = pv_csat - metin_sat + 1;
  if (pv_ust < 0) pv_ust = 0;

  I64 cx = PvSutunX(pv_csat, pv_cb);
  if (cx < pv_sol) {
    if (cx < metin_sut) pv_sol = 0;
    else pv_sol = cx;
  } else if (cx >= pv_sol + metin_sut) {
    pv_sol = cx - metin_sut + 1;
  }
  if (pv_sol < 0) pv_sol = 0;
}

// Görünür satırdaki arama eşleşmelerini pv_sat_vurg[0..sinir) içine işaretler
U0 PvSatirVurguBul(I64 sat, I64 sinir)
{
  I64 i;
  for (i = 0; i < sinir; i++) pv_sat_vurg[i] = 0;
  if (!pv_ara_vurg || pv_ara_n <= 0) return;
  I64 p = PvSatirAraIleri(sat, 0, pv_ara, pv_ara_n, pv_ara_tam);
  while (p >= 0 && p < sinir) {
    I64 k;
    for (k = 0; k < pv_ara_n && p + k < sinir; k++) pv_sat_vurg[p + k] = 1;
    p = PvSatirAraIleri(sat, p + pv_ara_n, pv_ara, pv_ara_n, pv_ara_tam);
  }
}

// Tek bir görünür satırı çizer
U0 PvSatirCiz(I64 sat, I64 r, I64 kenar, I64 metin_sut, I64 *yorum, I64 r_yor,
              I64 vs1, I64 vb1, I64 vs2, I64 vb2, I64 v_aktif, I64 v_satir)
{
  I64 py = r * 8;
  // Satır numarası
  if (kenar > 0) {
    I64 dg = kenar - 1;
    U8 num[24];
    I64 nl = PvSayiYaz(num, sat + 1);
    I64 i, bos = dg - nl;
    I64 k = 0;
    for (i = 0; i < bos; i++) pv_num_s[k++] = ' ';
    for (i = 0; i < nl; i++) pv_num_s[k++] = num[i];
    pv_num_s[k++] = ' ';
    pv_num_s[k] = 0;
    I64 nr = pv_R_BASLIK;
    if (sat == pv_csat) nr = pv_R_VURGU;
    GrPrint(0, py, pv_num_s, nr);
  }

  U8 *s = pv_sat[sat];
  I64 len = pv_len[sat];
  I64 sinir = len;
  if (sinir > 512) sinir = 512;

  if (pv_hc) PvHcSatirRenk(sat, pv_renk_buf, 512, yorum, r_yor);
  PvSatirVurguBul(sat, sinir);

  I64 sol = pv_sol, sag = pv_sol + metin_sut;
  I64 i = 0, x = 0;
  I64 run_x = 0, run_n = 0, run_sut = 0, run_fg = pv_R_YAZI, run_bg = pv_R_ZEMIN;

  while (i < len && x < sag) {
    I64 u = PvUtfLen(s, len, i);
    U8 b0 = s[i];
    I64 gen = PvCharGen(b0, x);
    if (x + gen <= sol) {
      x += gen;
      i += u;
    } else {
      // Renk seçimi: önce sözdizimi, sonra arama vurgusu, en üstte görsel seçim
      I64 fg = pv_R_YAZI, bg = pv_R_ZEMIN;
      if (pv_hc && i < sinir) fg = pv_renk_buf[i];
      if (b0 == 9) fg = pv_R_BASLIK;
      else if (b0 < 32 || b0 == 127) fg = pv_R_VURGU;
      if (i < sinir && pv_sat_vurg[i]) {
        bg = pv_R_VURGU;
        fg = pv_R_ZEMIN;
      }
      if (v_aktif && sat >= vs1 && sat <= vs2) {
        I64 sec = 0;
        if (v_satir) sec = 1;
        else {
          I64 sol_ok = (sat > vs1) || (i >= vb1);
          I64 sag_ok = (sat < vs2) || (i < vb2);
          if (sol_ok && sag_ok) sec = 1;
        }
        if (sec) {
          bg = pv_R_CUBUK;
          fg = pv_R_CYAZI;
        }
      }

      // Sekme ve denetim karakterleri tek tek çizilir, düz metin gruplanır
      if (b0 == 9 || b0 < 32 || b0 == 127) {
        if (run_n > 0) {
          pv_ciz_s[run_n] = 0;
          if (run_bg != pv_R_ZEMIN) GrRect((kenar + run_x - sol) * 8, py, run_sut * 8, 8, run_bg);
          GrPrint((kenar + run_x - sol) * 8, py, pv_ciz_s, run_fg);
          run_n = 0; run_sut = 0;
        }
        if (b0 == 9) {
          // Sekmeyi » (UTF-8: 0xC2 0xBB) ve boşluklarla göster
          I64 k;
          for (k = 0; k < gen; k++) {
            I64 sx = x + k;
            if (sx >= sol && sx < sag) {
              I64 px = (kenar + sx - sol) * 8;
              if (bg != pv_R_ZEMIN) GrRect(px, py, 8, 8, bg);
              if (k == 0) {
                U8 tb[3]; tb[0] = 0xC2; tb[1] = 0xBB; tb[2] = 0;
                GrPrint(px, py, tb, fg);
              }
            }
          }
        } else {
          // Denetim baytı: ^A .. ^_ veya ^?
          U8 cb[3];
          cb[0] = '^';
          if (b0 == 127) cb[1] = '?'; else cb[1] = b0 + 64;
          cb[2] = 0;
          I64 k;
          for (k = 0; k < 2; k++) {
            I64 sx = x + k;
            if (sx >= sol && sx < sag) {
              I64 px = (kenar + sx - sol) * 8;
              if (bg != pv_R_ZEMIN) GrRect(px, py, 8, 8, bg);
              U8 t1[2]; t1[0] = cb[k]; t1[1] = 0;
              GrPrint(px, py, t1, fg);
            }
          }
        }
      } else {
        if (run_n > 0 && (fg != run_fg || bg != run_bg || run_n + u >= 240)) {
          pv_ciz_s[run_n] = 0;
          if (run_bg != pv_R_ZEMIN) GrRect((kenar + run_x - sol) * 8, py, run_sut * 8, 8, run_bg);
          GrPrint((kenar + run_x - sol) * 8, py, pv_ciz_s, run_fg);
          run_n = 0; run_sut = 0;
        }
        if (run_n == 0) {
          run_x = x;
          run_fg = fg;
          run_bg = bg;
        }
        I64 k;
        for (k = 0; k < u; k++) pv_ciz_s[run_n++] = s[i + k];
        run_sut++;
      }
      x += gen;
      i += u;
    }
  }
  if (run_n > 0) {
    pv_ciz_s[run_n] = 0;
    if (run_bg != pv_R_ZEMIN) GrRect((kenar + run_x - sol) * 8, py, run_sut * 8, 8, run_bg);
    GrPrint((kenar + run_x - sol) * 8, py, pv_ciz_s, run_fg);
  }
  // Satır bazlı görsel seçimde boş satır sonunu da vurgula
  if (v_aktif && v_satir && sat >= vs1 && sat <= vs2 && x < sag) {
    I64 vx = x;
    if (vx < sol) vx = sol;
    GrRect((kenar + vx - sol) * 8, py, (sag - vx) * 8, 8, pv_R_CUBUK);
  }

  // Metin imleci
  if (sat == pv_csat && pv_mod != pv_MOD_KOM && pv_mod != pv_MOD_ARA
      && pv_mod != pv_MOD_ARAG && pv_mod != pv_MOD_KURT) {
    I64 cx = PvSutunX(sat, pv_cb);
    if (cx >= sol && cx < sag) {
      I64 px = (kenar + cx - sol) * 8;
      if (pv_mod == pv_MOD_EKLE) {
        GrRect(px, py, 2, 8, pv_R_VURGU);
      } else {
        // Blok imleç
        GrRect(px, py, 8, 8, pv_R_YAZI);
        if (pv_cb < len) {
          U8 b0 = s[pv_cb];
          if (b0 == 9) {
            U8 tb[3]; tb[0] = 0xC2; tb[1] = 0xBB; tb[2] = 0;
            GrPrint(px, py, tb, pv_R_ZEMIN);
          } else if (b0 < 32 || b0 == 127) {
            U8 tb[2]; tb[0] = '^'; tb[1] = 0;
            GrPrint(px, py, tb, pv_R_ZEMIN);
          } else {
            I64 u = PvUtfLen(s, len, pv_cb), k;
            U8 ch[5];
            for (k = 0; k < u; k++) ch[k] = s[pv_cb + k];
            ch[u] = 0;
            GrPrint(px, py, ch, pv_R_ZEMIN);
          }
        }
      }
    }
  }
}

// Durum çubuğu ve komut/ileti satırını çizer
U0 PvDurumCiz()
{
  if (pv_sat_ekr < 2) return;
  I64 dy = (pv_sat_ekr - 2) * 8;
  GrRect(0, dy, pv_ekr_w, 8, pv_R_CUBUK);

  // Sol: mod + dosya adı + [+]
  U8 *mad = " NORMAL ";
  if (pv_mod == pv_MOD_EKLE) mad = " INSERT ";
  else if (pv_mod == pv_MOD_GOR) mad = " VISUAL ";
  else if (pv_mod == pv_MOD_GSAT) mad = " V-LINE ";
  else if (pv_mod == pv_MOD_DEG) mad = " REPLACE ";
  else if (pv_mod == pv_MOD_KOM) mad = " KOMUT ";
  else if (pv_mod == pv_MOD_ARA || pv_mod == pv_MOD_ARAG) mad = " ARA ";

  I64 p = 0, k = 0;
  while (mad[k] && p < 200) pv_durum_s[p++] = mad[k++];
  U8 *ad = pv_yol;
  if (!ad[0]) ad = "[Yeni]";
  k = 0;
  while (ad[k] && p < 200) pv_durum_s[p++] = ad[k++];
  if (PvDegistiMi) {
    U8 *dg = " [+]";
    k = 0;
    while (dg[k] && p < 200) pv_durum_s[p++] = dg[k++];
  }
  pv_durum_s[p] = 0;
  GrPrint(0, dy, pv_durum_s, pv_R_CYAZI);

  // Sağ: bekleyen işleç/sayaç + satır,sütun
  U8 sag[64], n1[24], n2[24];
  I64 sp = 0;
  if (pv_say > 0) {
    PvSayiYaz(n1, pv_say);
    k = 0; while (n1[k]) sag[sp++] = n1[k++];
  }
  if (pv_op) sag[sp++] = pv_op;
  if (pv_op_say > 0) {
    PvSayiYaz(n1, pv_op_say);
    k = 0; while (n1[k]) sag[sp++] = n1[k++];
  }
  if (sp > 0) sag[sp++] = ' ';
  PvSayiYaz(n1, pv_csat + 1);
  PvSayiYaz(n2, PvSutunX(pv_csat, pv_cb) + 1);
  k = 0; while (n1[k]) sag[sp++] = n1[k++];
  sag[sp++] = ',';
  k = 0; while (n2[k]) sag[sp++] = n2[k++];
  sag[sp++] = ' ';
  sag[sp] = 0;
  I64 sx = (pv_sut - sp) * 8;
  if (sx < 0) sx = 0;
  GrRect(sx, dy, sp * 8, 8, pv_R_CUBUK);
  GrPrint(sx, dy, sag, pv_R_CYAZI);

  // Alt satır: kurtarma / komut / arama / ileti
  I64 ay = (pv_sat_ekr - 1) * 8;
  if (pv_mod == pv_MOD_KURT) {
    GrRect(0, ay, pv_ekr_w, 8, pv_R_VURGU);
    GrPrint(0, ay, "Kurtarma dosyası var: E aç, S sil", pv_R_ZEMIN);
    return;
  }
  if (pv_mod == pv_MOD_KOM || pv_mod == pv_MOD_ARA || pv_mod == pv_MOD_ARAG) {
    U8 on[2];
    if (pv_mod == pv_MOD_KOM) on[0] = ':';
    else if (pv_mod == pv_MOD_ARA) on[0] = '/';
    else on[0] = '?';
    on[1] = 0;
    GrPrint(0, ay, on, pv_R_BASLIK);
    if (pv_girdi_n > 0) GrPrint(8, ay, pv_girdi, pv_R_YAZI);
    // İmleç sütunu (UTF-8 karakter sayısı)
    I64 ci = 0, cx = 1;
    while (ci < pv_girdi_im && ci < pv_girdi_n) {
      ci += PvUtfLen(pv_girdi, pv_girdi_n, ci);
      cx++;
    }
    if (cx < pv_sut) GrRect(cx * 8, ay, 2, 8, pv_R_VURGU);
    return;
  }
  if (pv_ileti[0]) {
    if (pv_ileti_hata) {
      GrRect(0, ay, pv_ekr_w, 8, pv_R_VURGU);
      GrPrint(0, ay, pv_ileti, pv_R_ZEMIN);
    } else {
      GrPrint(0, ay, pv_ileti, pv_R_YAZI);
    }
  }
}

U0 PvCiz()
{
  PvKaydirAyarla;
  I64 metin_sat = pv_sat_ekr - 2;
  if (metin_sat < 1) metin_sat = 1;
  I64 kenar = PvKenarGen;
  I64 metin_sut = pv_sut - kenar;
  if (metin_sut < 1) metin_sut = 1;

  GrRect(0, 0, pv_ekr_w, pv_ekr_h, pv_R_ZEMIN);

  // Koyu temada yorum rengi açık gri (7), açık temada koyu gri (8)
  I64 r_yor = 8;
  if (CfgGet("tema") == 1) r_yor = 7;

  // .HC blok yorum durumunu görünür bölgeden biraz geriden hesapla
  I64 yorum = 0;
  if (pv_hc) {
    I64 tar = pv_ust - 200;
    if (tar < 0) tar = 0;
    I64 t;
    for (t = tar; t < pv_ust; t++) {
      U8 *ls = pv_sat[t];
      I64 ll = pv_len[t], j = 0;
      while (j < ll) {
        if (yorum) {
          if (ls[j] == '*' && j + 1 < ll && ls[j + 1] == '/') { yorum = 0; j += 2; }
          else j++;
        } else if (ls[j] == '/' && j + 1 < ll && ls[j + 1] == '/') {
          break;
        } else if (ls[j] == '/' && j + 1 < ll && ls[j + 1] == '*') {
          yorum = 1; j += 2;
        } else if (ls[j] == '"' || ls[j] == 39) {
          U8 q = ls[j++];
          while (j < ll) {
            if (ls[j] == '\\' && j + 1 < ll) j += 2;
            else if (ls[j] == q) { j++; break; }
            else j++;
          }
        } else {
          j++;
        }
      }
    }
  }

  I64 vs1 = 0, vb1 = 0, vs2 = 0, vb2 = 0;
  I64 v_aktif = (pv_mod == pv_MOD_GOR || pv_mod == pv_MOD_GSAT);
  I64 v_satir = (pv_mod == pv_MOD_GSAT);
  if (v_aktif) PvGorselAralik(&vs1, &vb1, &vs2, &vb2);

  I64 r;
  for (r = 0; r < metin_sat; r++) {
    I64 sat = pv_ust + r;
    if (sat < pv_nsat) {
      PvSatirCiz(sat, r, kenar, metin_sut, &yorum, r_yor, vs1, vb1, vs2, vb2, v_aktif, v_satir);
    } else {
      GrPrint(kenar * 8, r * 8, "~", pv_R_BASLIK);
    }
  }
  PvDurumCiz;
  GrFlip;
}

// ============================================================
// Başlatma, Ana Döngü ve Bellek Temizliği
// ============================================================

U0 PvTemizle()
{
  PvTamponBosalt;
  PvRegTemizle;
  if (pv_sat)  { Free(pv_sat);  pv_sat = NULL; }
  if (pv_len)  { Free(pv_len);  pv_len = NULL; }
  if (pv_cap)  { Free(pv_cap);  pv_cap = NULL; }
  if (pv_crlf) { Free(pv_crlf); pv_crlf = NULL; }
  pv_sat_cap = 0;

  if (pv_reg_s) { Free(pv_reg_s); pv_reg_s = NULL; }
  if (pv_reg_l) { Free(pv_reg_l); pv_reg_l = NULL; }
  pv_reg_cap = 0;

  if (pv_u_grp)  { Free(pv_u_grp);  pv_u_grp = NULL; }
  if (pv_u_sat)  { Free(pv_u_sat);  pv_u_sat = NULL; }
  if (pv_u_on)   { Free(pv_u_on);   pv_u_on = NULL; }
  if (pv_u_nn)   { Free(pv_u_nn);   pv_u_nn = NULL; }
  if (pv_u_cs)   { Free(pv_u_cs);   pv_u_cs = NULL; }
  if (pv_u_cb)   { Free(pv_u_cb);   pv_u_cb = NULL; }
  if (pv_u_as)   { Free(pv_u_as);   pv_u_as = NULL; }
  if (pv_u_ab)   { Free(pv_u_ab);   pv_u_ab = NULL; }
  if (pv_u_osnl) { Free(pv_u_osnl); pv_u_osnl = NULL; }
  if (pv_u_nsnl) { Free(pv_u_nsnl); pv_u_nsnl = NULL; }
  if (pv_u_veri) { Free(pv_u_veri); pv_u_veri = NULL; }
  pv_u_cap = 0;

  if (pv_r_grp)  { Free(pv_r_grp);  pv_r_grp = NULL; }
  if (pv_r_sat)  { Free(pv_r_sat);  pv_r_sat = NULL; }
  if (pv_r_on)   { Free(pv_r_on);   pv_r_on = NULL; }
  if (pv_r_nn)   { Free(pv_r_nn);   pv_r_nn = NULL; }
  if (pv_r_cs)   { Free(pv_r_cs);   pv_r_cs = NULL; }
  if (pv_r_cb)   { Free(pv_r_cb);   pv_r_cb = NULL; }
  if (pv_r_as)   { Free(pv_r_as);   pv_r_as = NULL; }
  if (pv_r_ab)   { Free(pv_r_ab);   pv_r_ab = NULL; }
  if (pv_r_osnl) { Free(pv_r_osnl); pv_r_osnl = NULL; }
  if (pv_r_nsnl) { Free(pv_r_nsnl); pv_r_nsnl = NULL; }
  if (pv_r_veri) { Free(pv_r_veri); pv_r_veri = NULL; }
  pv_r_cap = 0;

  if (pv_dot_buf) { Free(pv_dot_buf); pv_dot_buf = NULL; }
  pv_dot_n = 0; pv_dot_cap = 0;
  if (pv_kay_buf) { Free(pv_kay_buf); pv_kay_buf = NULL; }
  pv_kay_n = 0; pv_kay_cap = 0;
}

// `pencerede`: kendi penceresinde açıldı, tam pencereye geçer.
U0 PvBaslat(U8 *dosya = "", I64 pencerede = 0)
{
  I64 i;
  pv_sat = NULL; pv_len = NULL; pv_cap = NULL; pv_crlf = NULL;
  pv_nsat = 0; pv_sat_cap = 0;
  pv_reg_s = NULL; pv_reg_l = NULL; pv_reg_n = 0; pv_reg_cap = 0; pv_reg_sat = 0;
  pv_u_grp = NULL; pv_u_sat = NULL; pv_u_on = NULL; pv_u_nn = NULL;
  pv_u_cs = NULL; pv_u_cb = NULL; pv_u_as = NULL; pv_u_ab = NULL;
  pv_u_osnl = NULL; pv_u_nsnl = NULL; pv_u_veri = NULL; pv_u_n = 0; pv_u_cap = 0;
  pv_r_grp = NULL; pv_r_sat = NULL; pv_r_on = NULL; pv_r_nn = NULL;
  pv_r_cs = NULL; pv_r_cb = NULL; pv_r_as = NULL; pv_r_ab = NULL;
  pv_r_osnl = NULL; pv_r_nsnl = NULL; pv_r_veri = NULL; pv_r_n = 0; pv_r_cap = 0;
  pv_dot_buf = NULL; pv_dot_n = 0; pv_dot_cap = 0;
  pv_kay_buf = NULL; pv_kay_n = 0; pv_kay_cap = 0; pv_kay_acik = 0; pv_dot_calis = 0;
  pv_grp_sayac = 0; pv_etkin_grp = 0; pv_kayit_u = 0; pv_u_kapali = 0;

  pv_numara = 1;
  pv_ts = 2;
  pv_mod = pv_MOD_NORM;
  pv_bitti = 0;
  pv_kirli = 1;
  pv_ileti[0] = 0;
  pv_ileti_hata = 0;
  pv_ara[0] = 0; pv_ara_n = 0; pv_ara_yon = 1; pv_ara_tam = 0; pv_ara_vurg = 0;
  pv_son_f_tur = 0; pv_son_f_cp = 0;
  pv_fare_b = MsBtn; pv_fare_suruk = 0;
  pv_kurt_zaman = Ticks; pv_kurt_deg = 0; pv_kurt_yazildi = 0;
  PvDurumSifirla;

  if (pencerede) WinMax(1);

  pv_ekr_w = WinW;
  pv_ekr_h = WinH;
  if (pv_ekr_w < 64) pv_ekr_w = 64;
  if (pv_ekr_h < 24) pv_ekr_h = 24;
  pv_sut = pv_ekr_w / 8;
  pv_sat_ekr = pv_ekr_h / 8;

  if (!dosya) dosya = "";
  i = 0;
  while (dosya[i] && i < 511) { pv_acilacak[i] = dosya[i]; i++; }
  pv_acilacak[i] = 0;

  PvBosTamponKur;
  if (FileExists(pv_kurt_yol)) {
    PvYolAyarla(dosya);
    pv_mod = pv_MOD_KURT;
  } else {
    if (!PvDosyaAc(dosya)) {
      PvYolAyarla("");
      pv_yeni = 1;
    }
  }

  PvCiz;
  pv_kirli = 0;

  while (!pv_bitti) {
    I64 w = WinW, h = WinH;
    if (w != pv_ekr_w || h != pv_ekr_h) {
      pv_ekr_w = w; pv_ekr_h = h;
      if (pv_ekr_w < 64) pv_ekr_w = 64;
      if (pv_ekr_h < 24) pv_ekr_h = 24;
      pv_sut = pv_ekr_w / 8;
      pv_sat_ekr = pv_ekr_h / 8;
      pv_kirli = 1;
    }

    I64 islem = 0, tus;
    while (!pv_bitti && (tus = KeyScan) != 0) {
      PvTusIsle(tus);
      islem = 1;
    }
    if (pv_bitti) break;

    I64 once_kirli = pv_kirli;
    PvFareIsle;
    if (pv_kirli != once_kirli) islem = 1;

    if (PvDegistiMi && pv_kurt_deg && Ticks - pv_kurt_zaman >= 20000) {
      PvKurtarmaYaz;
    }

    if (pv_kirli) {
      PvCiz;
      pv_kirli = 0;
    }
    if (!islem) Sleep(16);
  }

  PvTemizle;
  GrCls;
}
