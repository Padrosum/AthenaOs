// Tarayıcı sabitleri, tampon yardımcıları ve ortak durum.

// ---- Tuş kodları (kernel/src/kbd.rs ile aynı)
I64 TR_MOD_SHIFT = 0x1000000;
I64 TR_MOD_CTRL  = 0x2000000;
I64 TR_MOD_ALT   = 0x4000000;
I64 TR_TUS_MASKE = 0x1FFFFF;

I64 TR_TUS_YUKARI = 0x1F0048;
I64 TR_TUS_ASAGI  = 0x1F0050;
I64 TR_TUS_SOL    = 0x1F004B;
I64 TR_TUS_SAG    = 0x1F004D;
I64 TR_TUS_HOME   = 0x1F0047;
I64 TR_TUS_END    = 0x1F004F;
I64 TR_TUS_PGUP   = 0x1F0049;
I64 TR_TUS_PGDN   = 0x1F0051;
I64 TR_TUS_DEL    = 0x1F0053;
I64 TR_TUS_F3     = 0x1F003D;
I64 TR_TUS_F5     = 0x1F003F;
I64 TR_TUS_F6     = 0x1F0040;

// ---- Renkler: 16-22 sistem temasının renkleridir, Ayarlar'dan değişir
I64 TR_RK_ZEMIN    = 17;
I64 TR_RK_YAZI     = 16;
I64 TR_RK_BASLIK1  = 18; // h1-h2
I64 TR_RK_BASLIK2  = 19; // h3-h6
I64 TR_RK_KALIN    = 19; // b/strong
I64 TR_RK_BAG      = 20; // ziyaret edilmemiş bağlantı
I64 TR_RK_CUBUK    = 22; // üst/alt çubuk ve form alanı zemini
I64 TR_RK_CUBUK_Y  = 21;
I64 TR_RK_DUGME    = 21; // çubuktaki düğme zemini
I64 TR_RK_DUGME_Y  = 22;
I64 TR_RK_ODAK     = 14; // sarı odak vurgusu
I64 TR_RK_ODAK_Y   = 0;
I64 TR_RK_HATA     = 14; // çubukta hata
// Temanın açık ya da koyu oluşuna göre (TrRenkSec)
I64 TR_RK_EGIK, TR_RK_KOD, TR_RK_BAG_ZIY, TR_RK_SOLUK, TR_RK_BUL;
I64 tr_tema = -1;

// Tema değiştiyse renkleri seçip 1 döndürür.
I64 TrRenkSec()
{
  I64 t = CfgGet("tema");
  if (t == tr_tema) return 0;
  tr_tema = t;
  if (t == 1) { // koyu
    TR_RK_EGIK = 10; TR_RK_KOD = 11; TR_RK_BAG_ZIY = 13; TR_RK_SOLUK = 7; TR_RK_BUL = 2;
  } else {
    TR_RK_EGIK = 2; TR_RK_KOD = 3; TR_RK_BAG_ZIY = 5; TR_RK_SOLUK = 8; TR_RK_BUL = 10;
  }
  return 1;
}
TrRenkSec;

// ---- Arayüz boyutları (piksel)
I64 TR_UST_H  = 16;
I64 TR_ALT_H  = 14;
I64 TR_SAT_H  = 10;
I64 TR_KAY_W  = 10;
I64 TR_SOL_X  = 4;

// ---- IR türleri
I64 TR_IR_METIN     = 1;
I64 TR_IR_PARAGRAF  = 2;
I64 TR_IR_BR        = 3;
I64 TR_IR_HR        = 4;
I64 TR_IR_BASLIK    = 5;
I64 TR_IR_LI        = 6;
I64 TR_IR_ALINTI    = 7;
I64 TR_IR_PRE_BAS   = 8;
I64 TR_IR_PRE_SON   = 9;
I64 TR_IR_TABLO_BAS = 10;
I64 TR_IR_TABLO_SON = 11;
I64 TR_IR_TR_BAS    = 12;
I64 TR_IR_TR_SON    = 13;
I64 TR_IR_TD_BAS    = 14;
I64 TR_IR_TD_SON    = 15;
I64 TR_IR_CAPA      = 16;
I64 TR_IR_FORM      = 17;

// ---- Metin stil bayrakları (IR c'nin alt 16 biti)
I64 TR_ST_KALIN   = 1;
I64 TR_ST_EGIK    = 2;
I64 TR_ST_KOD     = 4;
I64 TR_ST_PRE     = 8;
I64 TR_ST_BASLIK1 = 16;
I64 TR_ST_BASLIK2 = 32;
I64 TR_ST_ALINTI  = 64;
I64 TR_ST_RESIM   = 128;

// ---- Form denetim türleri
I64 TR_FM_METIN  = 1;
I64 TR_FM_ARA    = 2;
I64 TR_FM_SIFRE  = 3;
I64 TR_FM_GIZLI  = 4;
I64 TR_FM_ONAY   = 5;
I64 TR_FM_RADYO  = 6;
I64 TR_FM_SEC    = 7;
I64 TR_FM_ALAN   = 8;
I64 TR_FM_GONDER = 9;
I64 TR_FM_DUGME  = 10;

// ---- Arayüz kipleri
I64 TR_KIP_SAYFA  = 0;
I64 TR_KIP_ADRES  = 1;
I64 TR_KIP_ARA    = 2;
I64 TR_KIP_KAYDET = 3;

// ---- Sınırlar
I64 TR_MAX_ALAN     = 512;
I64 TR_MAX_GECMIS   = 64;
I64 TR_MAX_ONBELLEK = 5;
I64 TR_MAX_ONB_BAYT = 524288; // önbellekte en çok 512 KB ham gövde
I64 TR_MAX_ZIYARET  = 256;

// ---- Dinamik bayt ve tamsayı tamponları (<= 24 bayt)
class TrBuf {
  U8 *veri;
  I64 boy;
  I64 kap;
};

class TrI64 {
  I64 *veri;
  I64 boy;
  I64 kap;
};

U0 TrBufAc(TrBuf *b, I64 ilk)
{
  if (ilk < 32) ilk = 32;
  b->veri = MAlloc(ilk);
  b->boy = 0;
  b->kap = ilk;
  b->veri[0] = 0;
}

U0 TrBufKapat(TrBuf *b)
{
  if (b->veri) Free(b->veri);
  b->veri = NULL;
  b->boy = 0;
  b->kap = 0;
}

U0 TrBufTemizle(TrBuf *b)
{
  b->boy = 0;
  if (b->veri) b->veri[0] = 0;
}

U0 TrBufYerAc(TrBuf *b, I64 ek)
{
  I64 gerek = b->boy + ek + 1;
  if (b->veri && gerek <= b->kap) return;
  I64 yeni_kap = b->kap;
  if (yeni_kap < 64) yeni_kap = 64;
  while (yeni_kap < gerek) yeni_kap *= 2;
  U8 *yeni = MAlloc(yeni_kap);
  if (b->veri) {
    if (b->boy > 0) MemCpy(yeni, b->veri, b->boy);
    Free(b->veri);
  }
  yeni[b->boy] = 0;
  b->veri = yeni;
  b->kap = yeni_kap;
}

U0 TrBufBayt(TrBuf *b, U8 c)
{
  if (!b->veri || b->boy + 2 > b->kap) TrBufYerAc(b, 1);
  b->veri[b->boy++] = c;
  b->veri[b->boy] = 0;
}

U0 TrBufEkle(TrBuf *b, U8 *s, I64 n)
{
  if (!s || n <= 0) return;
  TrBufYerAc(b, n);
  MemCpy(b->veri + b->boy, s, n);
  b->boy += n;
  b->veri[b->boy] = 0;
}

I64 TrUzun(U8 *s)
{
  if (!s) return 0;
  I64 i = 0;
  while (s[i]) i++;
  return i;
}

U0 TrBufYazi(TrBuf *b, U8 *s)
{
  if (!s) return;
  I64 n = TrUzun(s);
  if (n > 0) TrBufEkle(b, s, n);
}

U0 TrBufSayi(TrBuf *b, I64 v)
{
  U8 tmp[32];
  I64 n = 0;
  if (v < 0) {
    TrBufBayt(b, '-');
    v = -v;
  }
  if (v == 0) {
    TrBufBayt(b, '0');
    return;
  }
  while (v > 0 && n < 30) {
    tmp[n++] = '0' + v % 10;
    v /= 10;
  }
  TrBufYerAc(b, n);
  while (n > 0) b->veri[b->boy++] = tmp[--n];
  b->veri[b->boy] = 0;
}

// Unicode kod noktasını ekranda okunaklı UTF-8'e çevirip ekler.
U0 TrBufUtf8(TrBuf *b, I64 cp)
{
  if (cp <= 0 || cp > 0x10FFFF) return;
  // Windows-1252 (0x80..0x9F) düzeltmeleri
  if (cp == 0x80) cp = 0x20AC;
  if (cp == 0x85) cp = 0x2026;
  if (cp == 0x91 || cp == 0x92) cp = '\'';
  if (cp == 0x93 || cp == 0x94) cp = '"';
  if (cp == 0x95) cp = 0x2022;
  if (cp == 0x96 || cp == 0x97) cp = '-';
  // Yazı tipinde olmayan yaygın tipografi karakterlerini yaklaştır.
  if (cp == 0xA0 || cp == 0x2002 || cp == 0x2003 || cp == 0x2009) {
    TrBufBayt(b, ' ');
    return;
  }
  if (cp == 0xAD || cp == 0x200B || cp == 0x200C || cp == 0x200D
      || cp == 0x200E || cp == 0x200F || cp == 0xFEFF) return;
  if (cp == 0x2018 || cp == 0x2019 || cp == 0x2032) { TrBufBayt(b, '\''); return; }
  if (cp == 0x201C || cp == 0x201D || cp == 0x2033) { TrBufBayt(b, '"'); return; }
  if (cp == 0x2013 || cp == 0x2014 || cp == 0x2212) { TrBufBayt(b, '-'); return; }
  if (cp == 0x2026) { TrBufEkle(b, "...", 3); return; }
  if (cp == 0x2022) { TrBufBayt(b, '*'); return; }
  if (cp == 0x20AC) { TrBufEkle(b, "EUR", 3); return; }
  if (cp == 0x2122) { TrBufEkle(b, "TM", 2); return; }
  if (cp == 0x00A9) { TrBufEkle(b, "(c)", 3); return; }
  if (cp == 0x00AE) { TrBufEkle(b, "(R)", 3); return; }
  if (cp == 0x00D7) { TrBufBayt(b, 'x'); return; }
  if (cp == 0x2190) { TrBufEkle(b, "<-", 2); return; }
  if (cp == 0x2192) { TrBufEkle(b, "->", 2); return; }
  if (cp < 0x20) {
    if (cp == '\n' || cp == '\t') TrBufBayt(b, cp);
    return;
  }
  if (cp == 0x7F) return;
  if (cp < 0x80) {
    TrBufBayt(b, cp);
    return;
  }
  if (cp < 0x800) {
    TrBufYerAc(b, 2);
    b->veri[b->boy++] = 0xC0 | (cp >> 6);
    b->veri[b->boy++] = 0x80 | (cp & 0x3F);
    b->veri[b->boy] = 0;
    return;
  }
  if (cp < 0x10000) {
    TrBufYerAc(b, 3);
    b->veri[b->boy++] = 0xE0 | (cp >> 12);
    b->veri[b->boy++] = 0x80 | ((cp >> 6) & 0x3F);
    b->veri[b->boy++] = 0x80 | (cp & 0x3F);
    b->veri[b->boy] = 0;
    return;
  }
  TrBufYerAc(b, 4);
  b->veri[b->boy++] = 0xF0 | (cp >> 18);
  b->veri[b->boy++] = 0x80 | ((cp >> 12) & 0x3F);
  b->veri[b->boy++] = 0x80 | ((cp >> 6) & 0x3F);
  b->veri[b->boy++] = 0x80 | (cp & 0x3F);
  b->veri[b->boy] = 0;
}

U0 TrI64Ac(TrI64 *a, I64 ilk)
{
  if (ilk < 16) ilk = 16;
  a->veri = MAlloc(ilk * 8);
  a->boy = 0;
  a->kap = ilk;
}

U0 TrI64Kapat(TrI64 *a)
{
  if (a->veri) Free(a->veri);
  a->veri = NULL;
  a->boy = 0;
  a->kap = 0;
}

U0 TrI64Ekle(TrI64 *a, I64 v)
{
  if (!a->veri || a->boy >= a->kap) {
    I64 yeni_kap = a->kap * 2;
    if (yeni_kap < 32) yeni_kap = 32;
    I64 *yeni = MAlloc(yeni_kap * 8);
    if (a->veri) {
      if (a->boy > 0) MemCpy(yeni, a->veri, a->boy * 8);
      Free(a->veri);
    }
    a->veri = yeni;
    a->kap = yeni_kap;
  }
  a->veri[a->boy++] = v;
}

// ---- Dizgi yardımcıları

I64 TrKucuk(I64 c)
{
  if (c >= 'A' && c <= 'Z') return c + 32;
  return c;
}

Bool TrEsit(U8 *a, U8 *b)
{
  if (!a || !b) return a == b;
  I64 i = 0;
  while (a[i] && a[i] == b[i]) i++;
  return a[i] == b[i];
}

Bool TrEsitK(U8 *a, U8 *b)
{
  if (!a || !b) return a == b;
  I64 i = 0;
  while (a[i] && TrKucuk(a[i]) == TrKucuk(b[i])) i++;
  return TrKucuk(a[i]) == TrKucuk(b[i]);
}

Bool TrEsitN(U8 *a, I64 an, U8 *b)
{
  I64 i = 0;
  while (i < an && b[i] && a[i] == b[i]) i++;
  return i == an && b[i] == 0;
}

Bool TrEsitKN(U8 *a, I64 an, U8 *b)
{
  I64 i = 0;
  while (i < an && b[i] && TrKucuk(a[i]) == TrKucuk(b[i])) i++;
  return i == an && b[i] == 0;
}

Bool TrBaslarK(U8 *s, U8 *onek)
{
  if (!s || !onek) return FALSE;
  I64 i = 0;
  while (onek[i]) {
    if (TrKucuk(s[i]) != TrKucuk(onek[i])) return FALSE;
    i++;
  }
  return TRUE;
}

I64 TrIcerirK(U8 *s, I64 slen, U8 *ara, I64 alen)
{
  if (!s || !ara || alen <= 0 || alen > slen) return -1;
  I64 i, j, son = slen - alen;
  I64 ilk = TrKucuk(ara[0]);
  for (i = 0; i <= son; i++) {
    if (TrKucuk(s[i]) != ilk) goto sonraki;
    for (j = 1; j < alen; j++) {
      if (TrKucuk(s[i + j]) != TrKucuk(ara[j])) goto sonraki;
    }
    return i;
  sonraki:
  }
  return -1;
}

U8 *TrKopyalaN(U8 *s, I64 n)
{
  if (n < 0) n = 0;
  U8 *p = MAlloc(n + 1);
  if (s && n > 0) MemCpy(p, s, n);
  p[n] = 0;
  return p;
}

U8 *TrKopyala(U8 *s)
{
  if (!s) return TrKopyalaN("", 0);
  return TrKopyalaN(s, TrUzun(s));
}

// UTF-8 dizgisindeki ekran karakteri sayısı.
I64 TrUtf8Say(U8 *s, I64 n)
{
  I64 i, c = 0;
  for (i = 0; i < n; i++) {
    if ((s[i] & 0xC0) != 0x80) c++;
  }
  return c;
}

// UTF-8 karakterinin bayt uzunluğu (en az 1).
I64 TrUtf8Adim(U8 *s, I64 i, I64 n)
{
  if (i >= n) return 0;
  U8 b = s[i];
  I64 k = 1;
  if ((b & 0xE0) == 0xC0) k = 2;
  else if ((b & 0xF0) == 0xE0) k = 3;
  else if ((b & 0xF8) == 0xF0) k = 4;
  if (i + k > n) k = n - i;
  return k;
}

// Denetim karakterlerini temizler (WinTitle ve dosya güvenliği için).
U0 TrTemizBaslik(U8 *hedef, I64 kap, U8 *kaynak, I64 kboy)
{
  I64 i, j = 0;
  for (i = 0; i < kboy && j + 1 < kap; i++) {
    U8 c = kaynak[i];
    if (c < 0x20 || c == 0x7F) c = ' ';
    if (c == ' ' && (j == 0 || hedef[j - 1] == ' ')) goto atla;
    hedef[j++] = c;
  atla:
  }
  while (j > 0 && hedef[j - 1] == ' ') j--;
  hedef[j] = 0;
}

// ---- Ortak tarayıcı durumu

// Belge (IR + havuz + bağlantılar + formlar)
TrBuf tr_metin;
TrBuf tr_havuz;
TrI64 tr_ir_tur, tr_ir_a, tr_ir_b, tr_ir_c;
TrI64 tr_bag_off, tr_bag_boy, tr_bag_ziy;
TrI64 tr_capa_off, tr_capa_boy, tr_capa_sat;
TrI64 tr_frm_eylem_off, tr_frm_eylem_boy, tr_frm_yontem;
TrI64 tr_fm_form, tr_fm_tur, tr_fm_ad_off, tr_fm_ad_boy;
TrI64 tr_fm_etiket_off, tr_fm_etiket_boy, tr_fm_secili;
TrI64 tr_fm_sec_ilk, tr_fm_sec_say, tr_fm_kapali;
TrI64 tr_opt_val_off, tr_opt_val_boy, tr_opt_txt_off, tr_opt_txt_boy;
U8 *tr_fm_deger[512];
I64 tr_fm_dboy[512];
I64 tr_fm_dkap[512];
I64 tr_fm_say = 0;
U8  tr_baslik[128];
U8  tr_taban_url[1024];

// Yerleşim (satırlar + parçalar + odaklanabilir öğeler)
TrBuf tr_yl_metin;
TrI64 tr_sat_ilk, tr_sat_say, tr_sat_bayrak, tr_sat_girinti;
TrI64 tr_sp_sutun, tr_sp_gen, tr_sp_kaynak, tr_sp_off, tr_sp_boy;
TrI64 tr_sp_renk, tr_sp_bayrak, tr_sp_ref;
TrI64 tr_odak_tur, tr_odak_ref, tr_odak_sat;
I64   tr_satir_say = 0;

// Gezinme, geçmiş, önbellek ve ziyaret edilenler
U8  tr_url[1024];
I64 tr_durum_kodu = 0;
I64 tr_kaydir = 0;
I64 tr_odak = -1;
I64 tr_sayfa_duz = 0; // 1 ise düz metin

U8 *tr_gec_url[64];
I64 tr_gec_kay[64];
I64 tr_gec_say = 0;
I64 tr_gec_yer = -1;

U8 *tr_onb_url[5];
U8 *tr_onb_govde[5];
I64 tr_onb_boy[5];
I64 tr_onb_html[5];
I64 tr_onb_kod[5];
I64 tr_onb_say = 0;
I64 tr_onb_top_bayt = 0;

U8 *tr_ziy_url[256];
I64 tr_ziy_say = 0;
I64 tr_ziy_yaz = 0;

// Ağ yükleme durumu
I64 tr_istek_id = -1;
I64 tr_son_bayt = -1;
U8  tr_istek_url[1024];
U8  tr_hedef_capa[128];
I64 tr_hedef_kaydir = 0;
I64 tr_gecmise_ekle = 1;

// İndirilen ikili dosya (kullanıcı onaylayınca kaydedilir)
U8 *tr_ind_veri = NULL;
I64 tr_ind_boy = 0;
U8  tr_ind_yol[256];

// Arayüz durumu
I64 tr_win_w = 640, tr_win_h = 480;
I64 tr_sutun = 78, tr_gor_sat = 45;
I64 tr_kip = 0; // TR_KIP_*
I64 tr_ciz_gerek = 1;
I64 tr_cikis = 0;

U8  tr_adres_buf[1024];
I64 tr_adres_boy = 0;
I64 tr_adres_hepsi = 0;

U8  tr_ara_buf[128];
I64 tr_ara_boy = 0;
I64 tr_ara_sat = -1;
I64 tr_ara_sut = -1;

U8  tr_durum_msj[256];
I64 tr_durum_hata = 0;
I64 tr_fare_bag = -1;
I64 tr_once_btn = 0;
I64 tr_kay_surukle = 0;

// Satır çizimi için yeniden kullanılan geçici tampon
U8  tr_ciz_buf[256];

// Üst çubuk düğme koordinatları (her çizimde güncellenir)
I64 tr_b_geri_x0, tr_b_geri_x1;
I64 tr_b_ileri_x0, tr_b_ileri_x1;
I64 tr_b_yen_x0, tr_b_yen_x1;
I64 tr_b_ev_x0, tr_b_ev_x1;
I64 tr_b_adr_x0, tr_b_adr_x1;
