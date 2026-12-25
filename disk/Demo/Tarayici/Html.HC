// Özyinelemesiz HTML ayrıştırıcı (tag-soup) ve varlık çözücü.

// ---- Varlık çözücü (&amp;, &#123;, &#x1F; ...)

I64 TrVarlikAd(U8 *ad, I64 n)
{
  if (n <= 0 || n > 10) return -1;
  // İlk harfe göre dağıtım (HolyP switch yalnız sayısal sabit kabul eder).
  U8 ilk = ad[0];
  if (ilk == 'a') {
    if (TrEsitN(ad, n, "amp")) return '&';
    if (TrEsitN(ad, n, "apos")) return '\'';
    if (TrEsitN(ad, n, "auml")) return 0xE4;
    if (TrEsitN(ad, n, "aacute")) return 0xE1;
    if (TrEsitN(ad, n, "agrave")) return 0xE0;
    if (TrEsitN(ad, n, "acirc")) return 0xE2;
    if (TrEsitN(ad, n, "aring")) return 0xE5;
    if (TrEsitN(ad, n, "aelig")) return 0xE6;
    return -1;
  }
  if (ilk == 'A') {
    if (TrEsitN(ad, n, "AMP")) return '&';
    if (TrEsitN(ad, n, "Auml")) return 0xC4;
    if (TrEsitN(ad, n, "Aring")) return 0xC5;
    if (TrEsitN(ad, n, "AElig")) return 0xC6;
    return -1;
  }
  if (ilk == 'b') { if (TrEsitN(ad, n, "bull")) return 0x2022; return -1; }
  if (ilk == 'c') {
    if (TrEsitN(ad, n, "copy")) return 0xA9;
    if (TrEsitN(ad, n, "ccedil")) return 0xE7;
    if (TrEsitN(ad, n, "cent")) return 0xA2;
    return -1;
  }
  if (ilk == 'C') { if (TrEsitN(ad, n, "Ccedil")) return 0xC7; return -1; }
  if (ilk == 'd') {
    if (TrEsitN(ad, n, "deg")) return 0xB0;
    if (TrEsitN(ad, n, "divide")) return 0xF7;
    return -1;
  }
  if (ilk == 'e') {
    if (TrEsitN(ad, n, "euro")) return 0x20AC;
    if (TrEsitN(ad, n, "eacute")) return 0xE9;
    if (TrEsitN(ad, n, "egrave")) return 0xE8;
    if (TrEsitN(ad, n, "ecirc")) return 0xEA;
    if (TrEsitN(ad, n, "euml")) return 0xEB;
    if (TrEsitN(ad, n, "ensp")) return ' ';
    if (TrEsitN(ad, n, "emsp")) return ' ';
    return -1;
  }
  if (ilk == 'E') { if (TrEsitN(ad, n, "Eacute")) return 0xC9; return -1; }
  if (ilk == 'f') {
    if (TrEsitN(ad, n, "frac12")) return 0xBD;
    if (TrEsitN(ad, n, "frac14")) return 0xBC;
    return -1;
  }
  if (ilk == 'g') {
    if (TrEsitN(ad, n, "gt")) return '>';
    if (TrEsitN(ad, n, "gbreve")) return 0x11F;
    return -1;
  }
  if (ilk == 'G') {
    if (TrEsitN(ad, n, "GT")) return '>';
    if (TrEsitN(ad, n, "Gbreve")) return 0x11E;
    return -1;
  }
  if (ilk == 'h') { if (TrEsitN(ad, n, "hellip")) return 0x2026; return -1; }
  if (ilk == 'i') {
    if (TrEsitN(ad, n, "inodot")) return 0x131;
    if (TrEsitN(ad, n, "iuml")) return 0xEF;
    if (TrEsitN(ad, n, "icirc")) return 0xEE;
    if (TrEsitN(ad, n, "igrave")) return 0xEC;
    if (TrEsitN(ad, n, "iexcl")) return 0xA1;
    if (TrEsitN(ad, n, "iquest")) return 0xBF;
    return -1;
  }
  if (ilk == 'I') { if (TrEsitN(ad, n, "Idot")) return 0x130; return -1; }
  if (ilk == 'l') {
    if (TrEsitN(ad, n, "lt")) return '<';
    if (TrEsitN(ad, n, "laquo")) return 0xAB;
    if (TrEsitN(ad, n, "lsquo")) return 0x2018;
    if (TrEsitN(ad, n, "ldquo")) return 0x201C;
    if (TrEsitN(ad, n, "larr")) return 0x2190;
    if (TrEsitN(ad, n, "lrm")) return 0x200E;
    return -1;
  }
  if (ilk == 'L') { if (TrEsitN(ad, n, "LT")) return '<'; return -1; }
  if (ilk == 'm') {
    if (TrEsitN(ad, n, "mdash")) return 0x2014;
    if (TrEsitN(ad, n, "middot")) return 0xB7;
    if (TrEsitN(ad, n, "minus")) return 0x2212;
    return -1;
  }
  if (ilk == 'n') {
    if (TrEsitN(ad, n, "nbsp")) return 0xA0;
    if (TrEsitN(ad, n, "ndash")) return 0x2013;
    return -1;
  }
  if (ilk == 'o') {
    if (TrEsitN(ad, n, "ouml")) return 0xF6;
    if (TrEsitN(ad, n, "ocirc")) return 0xF4;
    if (TrEsitN(ad, n, "ograve")) return 0xF2;
    return -1;
  }
  if (ilk == 'O') { if (TrEsitN(ad, n, "Ouml")) return 0xD6; return -1; }
  if (ilk == 'p') {
    if (TrEsitN(ad, n, "pound")) return 0xA3;
    if (TrEsitN(ad, n, "plusmn")) return 0xB1;
    return -1;
  }
  if (ilk == 'q') { if (TrEsitN(ad, n, "quot")) return '"'; return -1; }
  if (ilk == 'Q') { if (TrEsitN(ad, n, "QUOT")) return '"'; return -1; }
  if (ilk == 'r') {
    if (TrEsitN(ad, n, "raquo")) return 0xBB;
    if (TrEsitN(ad, n, "rsquo")) return 0x2019;
    if (TrEsitN(ad, n, "rdquo")) return 0x201D;
    if (TrEsitN(ad, n, "reg")) return 0xAE;
    if (TrEsitN(ad, n, "rarr")) return 0x2192;
    if (TrEsitN(ad, n, "rlm")) return 0x200F;
    return -1;
  }
  if (ilk == 's') {
    if (TrEsitN(ad, n, "scedil")) return 0x15F;
    if (TrEsitN(ad, n, "szlig")) return 0xDF;
    if (TrEsitN(ad, n, "shy")) return 0xAD;
    return -1;
  }
  if (ilk == 'S') { if (TrEsitN(ad, n, "Scedil")) return 0x15E; return -1; }
  if (ilk == 't') {
    if (TrEsitN(ad, n, "times")) return 0xD7;
    if (TrEsitN(ad, n, "trade")) return 0x2122;
    if (TrEsitN(ad, n, "thinsp")) return ' ';
    return -1;
  }
  if (ilk == 'u') {
    if (TrEsitN(ad, n, "uuml")) return 0xFC;
    if (TrEsitN(ad, n, "ucirc")) return 0xFB;
    if (TrEsitN(ad, n, "ugrave")) return 0xF9;
    return -1;
  }
  if (ilk == 'U') { if (TrEsitN(ad, n, "Uuml")) return 0xDC; return -1; }
  if (ilk == 'y') {
    if (TrEsitN(ad, n, "yen")) return 0xA5;
    if (TrEsitN(ad, n, "yuml")) return 0xFF;
    return -1;
  }
  if (ilk == 'z') {
    if (TrEsitN(ad, n, "zwj")) return 0x200D;
    if (TrEsitN(ad, n, "zwnj")) return 0x200C;
    return -1;
  }
  return -1;
}

// `src[pos]` '&' iken varlığı çözer, hedef tampona ekler, yeni pos döndürür.
I64 TrVarlikCoz(U8 *src, I64 pos, I64 slen, TrBuf *out)
{
  I64 p = pos + 1;
  if (p >= slen) {
    TrBufBayt(out, '&');
    return p;
  }
  if (src[p] == '#') {
    p++;
    I64 hex = 0, cp = 0, hane = 0;
    if (p < slen && (src[p] == 'x' || src[p] == 'X')) {
      hex = 1;
      p++;
    }
    while (p < slen && hane < 8) {
      U8 c = src[p];
      I64 d = -1;
      if (c >= '0' && c <= '9') d = c - '0';
      else if (hex && c >= 'a' && c <= 'f') d = 10 + c - 'a';
      else if (hex && c >= 'A' && c <= 'F') d = 10 + c - 'A';
      if (d < 0) break;
      cp = cp * (hex ? 16 : 10) + d;
      if (cp > 0x10FFFF) cp = 0x10FFFF;
      hane++;
      p++;
    }
    if (hane > 0) {
      if (p < slen && src[p] == ';') p++;
      TrBufUtf8(out, cp);
      return p;
    }
    TrBufBayt(out, '&');
    return pos + 1;
  }
  I64 bas = p;
  while (p < slen && p - bas < 12) {
    U8 c = src[p];
    if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9'))
      p++;
    else
      break;
  }
  I64 n = p - bas;
  I64 cp = TrVarlikAd(src + bas, n);
  if (cp >= 0) {
    if (p < slen && src[p] == ';') {
      p++;
      TrBufUtf8(out, cp);
      return p;
    }
    // Noktalı virgülsüz varlıklar URL sorgu parametrelerini (=) bozmamalı.
    if (p >= slen || src[p] != '=') {
      TrBufUtf8(out, cp);
      return p;
    }
  }
  TrBufBayt(out, '&');
  return pos + 1;
}

// ---- Havuz ve belge yardımcıları

I64 TrHavuzEkle(U8 *s, I64 n)
{
  I64 off = tr_havuz.boy;
  if (n > 0) TrBufEkle(&tr_havuz, s, n);
  TrBufBayt(&tr_havuz, 0);
  return off;
}

U0 TrIrEkle(I64 tur, I64 a, I64 b, I64 c)
{
  I64 n = tr_ir_tur.boy;
  if (n >= tr_ir_tur.kap) {
    TrI64Ekle(&tr_ir_tur, tur);
    TrI64Ekle(&tr_ir_a, a);
    TrI64Ekle(&tr_ir_b, b);
    TrI64Ekle(&tr_ir_c, c);
    return;
  }
  tr_ir_tur.veri[n] = tur; tr_ir_tur.boy = n + 1;
  tr_ir_a.veri[n]   = a;   tr_ir_a.boy   = n + 1;
  tr_ir_b.veri[n]   = b;   tr_ir_b.boy   = n + 1;
  tr_ir_c.veri[n]   = c;   tr_ir_c.boy   = n + 1;
}

// Mevcut belgenin tüm belleğini serbest bırakır.
U0 TrBelgeBosalt()
{
  I64 i;
  TrBufKapat(&tr_metin);
  TrBufKapat(&tr_havuz);
  TrI64Kapat(&tr_ir_tur);
  TrI64Kapat(&tr_ir_a);
  TrI64Kapat(&tr_ir_b);
  TrI64Kapat(&tr_ir_c);
  TrI64Kapat(&tr_bag_off);
  TrI64Kapat(&tr_bag_boy);
  TrI64Kapat(&tr_bag_ziy);
  TrI64Kapat(&tr_capa_off);
  TrI64Kapat(&tr_capa_boy);
  TrI64Kapat(&tr_capa_sat);
  TrI64Kapat(&tr_frm_eylem_off);
  TrI64Kapat(&tr_frm_eylem_boy);
  TrI64Kapat(&tr_frm_yontem);
  TrI64Kapat(&tr_fm_form);
  TrI64Kapat(&tr_fm_tur);
  TrI64Kapat(&tr_fm_ad_off);
  TrI64Kapat(&tr_fm_ad_boy);
  TrI64Kapat(&tr_fm_etiket_off);
  TrI64Kapat(&tr_fm_etiket_boy);
  TrI64Kapat(&tr_fm_secili);
  TrI64Kapat(&tr_fm_sec_ilk);
  TrI64Kapat(&tr_fm_sec_say);
  TrI64Kapat(&tr_fm_kapali);
  TrI64Kapat(&tr_opt_val_off);
  TrI64Kapat(&tr_opt_val_boy);
  TrI64Kapat(&tr_opt_txt_off);
  TrI64Kapat(&tr_opt_txt_boy);
  for (i = 0; i < tr_fm_say; i++) {
    if (tr_fm_deger[i]) Free(tr_fm_deger[i]);
    tr_fm_deger[i] = NULL;
    tr_fm_dboy[i] = 0;
    tr_fm_dkap[i] = 0;
  }
  tr_fm_say = 0;
  tr_baslik[0] = 0;
}

U0 TrBelgeHazirla()
{
  TrBelgeBosalt;
  TrBufAc(&tr_metin, 4096);
  TrBufAc(&tr_havuz, 2048);
  TrI64Ac(&tr_ir_tur, 256);
  TrI64Ac(&tr_ir_a, 256);
  TrI64Ac(&tr_ir_b, 256);
  TrI64Ac(&tr_ir_c, 256);
  TrI64Ac(&tr_bag_off, 64);
  TrI64Ac(&tr_bag_boy, 64);
  TrI64Ac(&tr_bag_ziy, 64);
  TrI64Ac(&tr_capa_off, 32);
  TrI64Ac(&tr_capa_boy, 32);
  TrI64Ac(&tr_capa_sat, 32);
  TrI64Ac(&tr_frm_eylem_off, 8);
  TrI64Ac(&tr_frm_eylem_boy, 8);
  TrI64Ac(&tr_frm_yontem, 8);
  TrI64Ac(&tr_fm_form, 16);
  TrI64Ac(&tr_fm_tur, 16);
  TrI64Ac(&tr_fm_ad_off, 16);
  TrI64Ac(&tr_fm_ad_boy, 16);
  TrI64Ac(&tr_fm_etiket_off, 16);
  TrI64Ac(&tr_fm_etiket_boy, 16);
  TrI64Ac(&tr_fm_secili, 16);
  TrI64Ac(&tr_fm_sec_ilk, 16);
  TrI64Ac(&tr_fm_sec_say, 16);
  TrI64Ac(&tr_fm_kapali, 16);
  TrI64Ac(&tr_opt_val_off, 16);
  TrI64Ac(&tr_opt_val_boy, 16);
  TrI64Ac(&tr_opt_txt_off, 16);
  TrI64Ac(&tr_opt_txt_boy, 16);
  StrCpy(tr_taban_url, tr_url);
}

// ---- Etiket kimlikleri

I64 TR_TG_BILINMEZ   = 0;
I64 TR_TG_HEAD       = 1;
I64 TR_TG_BODY       = 2;
I64 TR_TG_TITLE      = 3;
I64 TR_TG_BASE       = 4;
I64 TR_TG_SCRIPT     = 5;
I64 TR_TG_STYLE      = 6;
I64 TR_TG_NOSCRIPT   = 7;
I64 TR_TG_TEMPLATE   = 8;
I64 TR_TG_SVG        = 9;
I64 TR_TG_H1         = 10;
I64 TR_TG_H2         = 11;
I64 TR_TG_H3         = 12;
I64 TR_TG_H4         = 13;
I64 TR_TG_H5         = 14;
I64 TR_TG_H6         = 15;
I64 TR_TG_P          = 16;
I64 TR_TG_DIV        = 17;
I64 TR_TG_BR         = 18;
I64 TR_TG_HR         = 19;
I64 TR_TG_UL         = 20;
I64 TR_TG_OL         = 21;
I64 TR_TG_DL         = 22;
I64 TR_TG_LI         = 23;
I64 TR_TG_DT         = 24;
I64 TR_TG_DD         = 25;
I64 TR_TG_BLOCKQUOTE = 26;
I64 TR_TG_PRE        = 27;
I64 TR_TG_CODE       = 28;
I64 TR_TG_B          = 29;
I64 TR_TG_I          = 30;
I64 TR_TG_A          = 31;
I64 TR_TG_IMG        = 32;
I64 TR_TG_TABLE      = 33;
I64 TR_TG_TR         = 34;
I64 TR_TG_TD         = 35;
I64 TR_TG_TH         = 36;
I64 TR_TG_FORM       = 37;
I64 TR_TG_INPUT      = 38;
I64 TR_TG_SELECT     = 39;
I64 TR_TG_OPTION     = 40;
I64 TR_TG_TEXTAREA   = 41;
I64 TR_TG_BUTTON     = 42;
I64 TR_TG_VOID       = 43; // meta, link, area, col, source, param, wbr

I64 TrEtiketKimlik(U8 *ad)
{
  U8 ilk = ad[0];
  if (!ilk) return TR_TG_BILINMEZ;
  if (ilk == 'a') {
    if (!ad[1]) return TR_TG_A;
    if (TrEsit(ad, "article") || TrEsit(ad, "aside") || TrEsit(ad, "address")) return TR_TG_DIV;
    if (TrEsit(ad, "area")) return TR_TG_VOID;
    return TR_TG_BILINMEZ;
  }
  if (ilk == 'b') {
    if (!ad[1]) return TR_TG_B;
    if (TrEsit(ad, "br")) return TR_TG_BR;
    if (TrEsit(ad, "body")) return TR_TG_BODY;
    if (TrEsit(ad, "blockquote")) return TR_TG_BLOCKQUOTE;
    if (TrEsit(ad, "button")) return TR_TG_BUTTON;
    if (TrEsit(ad, "base")) return TR_TG_BASE;
    return TR_TG_BILINMEZ;
  }
  if (ilk == 'c') {
    if (TrEsit(ad, "code")) return TR_TG_CODE;
    if (TrEsit(ad, "cite")) return TR_TG_I;
    if (TrEsit(ad, "caption") || TrEsit(ad, "center")) return TR_TG_DIV;
    if (TrEsit(ad, "col")) return TR_TG_VOID;
    return TR_TG_BILINMEZ;
  }
  if (ilk == 'd') {
    if (TrEsit(ad, "div") || TrEsit(ad, "details")) return TR_TG_DIV;
    if (TrEsit(ad, "dl")) return TR_TG_DL;
    if (TrEsit(ad, "dt")) return TR_TG_DT;
    if (TrEsit(ad, "dd")) return TR_TG_DD;
    return TR_TG_BILINMEZ;
  }
  if (ilk == 'e') { if (TrEsit(ad, "em")) return TR_TG_I; return TR_TG_BILINMEZ; }
  if (ilk == 'f') {
    if (TrEsit(ad, "form")) return TR_TG_FORM;
    if (TrEsit(ad, "footer") || TrEsit(ad, "figure") || TrEsit(ad, "figcaption")
        || TrEsit(ad, "fieldset")) return TR_TG_DIV;
    return TR_TG_BILINMEZ;
  }
  if (ilk == 'h') {
    if (TrEsit(ad, "h1")) return TR_TG_H1;
    if (TrEsit(ad, "h2")) return TR_TG_H2;
    if (TrEsit(ad, "h3")) return TR_TG_H3;
    if (TrEsit(ad, "h4")) return TR_TG_H4;
    if (TrEsit(ad, "h5")) return TR_TG_H5;
    if (TrEsit(ad, "h6")) return TR_TG_H6;
    if (TrEsit(ad, "hr")) return TR_TG_HR;
    if (TrEsit(ad, "head")) return TR_TG_HEAD;
    if (TrEsit(ad, "header") || TrEsit(ad, "hgroup")) return TR_TG_DIV;
    return TR_TG_BILINMEZ;
  }
  if (ilk == 'i') {
    if (!ad[1]) return TR_TG_I;
    if (TrEsit(ad, "img")) return TR_TG_IMG;
    if (TrEsit(ad, "input")) return TR_TG_INPUT;
    if (TrEsit(ad, "iframe")) return TR_TG_SCRIPT;
    return TR_TG_BILINMEZ;
  }
  if (ilk == 'k') { if (TrEsit(ad, "kbd")) return TR_TG_CODE; return TR_TG_BILINMEZ; }
  if (ilk == 'l') {
    if (TrEsit(ad, "li")) return TR_TG_LI;
    if (TrEsit(ad, "link")) return TR_TG_VOID;
    if (TrEsit(ad, "legend")) return TR_TG_DIV;
    return TR_TG_BILINMEZ;
  }
  if (ilk == 'm') {
    if (TrEsit(ad, "main")) return TR_TG_DIV;
    if (TrEsit(ad, "meta")) return TR_TG_VOID;
    return TR_TG_BILINMEZ;
  }
  if (ilk == 'n') {
    if (TrEsit(ad, "noscript")) return TR_TG_NOSCRIPT;
    if (TrEsit(ad, "nav")) return TR_TG_DIV;
    return TR_TG_BILINMEZ;
  }
  if (ilk == 'o') {
    if (TrEsit(ad, "ol")) return TR_TG_OL;
    if (TrEsit(ad, "option")) return TR_TG_OPTION;
    if (TrEsit(ad, "object")) return TR_TG_SCRIPT;
    return TR_TG_BILINMEZ;
  }
  if (ilk == 'p') {
    if (!ad[1]) return TR_TG_P;
    if (TrEsit(ad, "pre")) return TR_TG_PRE;
    if (TrEsit(ad, "param")) return TR_TG_VOID;
    return TR_TG_BILINMEZ;
  }
  if (ilk == 's') {
    if (TrEsit(ad, "script")) return TR_TG_SCRIPT;
    if (TrEsit(ad, "style")) return TR_TG_STYLE;
    if (TrEsit(ad, "svg")) return TR_TG_SVG;
    if (TrEsit(ad, "strong")) return TR_TG_B;
    if (TrEsit(ad, "select")) return TR_TG_SELECT;
    if (TrEsit(ad, "section") || TrEsit(ad, "summary")) return TR_TG_DIV;
    if (TrEsit(ad, "samp")) return TR_TG_CODE;
    if (TrEsit(ad, "source")) return TR_TG_VOID;
    return TR_TG_BILINMEZ;
  }
  if (ilk == 't') {
    if (TrEsit(ad, "title")) return TR_TG_TITLE;
    if (TrEsit(ad, "template")) return TR_TG_TEMPLATE;
    if (TrEsit(ad, "table")) return TR_TG_TABLE;
    if (TrEsit(ad, "tr")) return TR_TG_TR;
    if (TrEsit(ad, "td")) return TR_TG_TD;
    if (TrEsit(ad, "th")) return TR_TG_TH;
    if (TrEsit(ad, "textarea")) return TR_TG_TEXTAREA;
    if (TrEsit(ad, "tt")) return TR_TG_CODE;
    return TR_TG_BILINMEZ;
  }
  if (ilk == 'u') { if (TrEsit(ad, "ul")) return TR_TG_UL; return TR_TG_BILINMEZ; }
  if (ilk == 'v') { if (TrEsit(ad, "var")) return TR_TG_I; return TR_TG_BILINMEZ; }
  if (ilk == 'w') { if (TrEsit(ad, "wbr")) return TR_TG_VOID; return TR_TG_BILINMEZ; }
  return TR_TG_BILINMEZ;
}

Bool TrBosEtiketMi(I64 tg)
{
  return tg == TR_TG_BR || tg == TR_TG_HR || tg == TR_TG_IMG
      || tg == TR_TG_INPUT || tg == TR_TG_BASE || tg == TR_TG_VOID;
}

// `style` içinde `display:none` var mı?
Bool TrStyleGizliMi(U8 *s, I64 n)
{
  I64 i = 0;
  while (i + 10 <= n) {
    I64 p = TrIcerirK(s + i, n - i, "display", 7);
    if (p < 0) return FALSE;
    i += p + 7;
    while (i < n && (s[i] == ' ' || s[i] == '\t' || s[i] == '\n' || s[i] == '\r')) i++;
    if (i < n && s[i] == ':') {
      i++;
      while (i < n && (s[i] == ' ' || s[i] == '\t' || s[i] == '\n' || s[i] == '\r')) i++;
      if (i + 4 <= n && TrEsitKN(s + i, 4, "none")) {
        if (i + 4 == n || s[i + 4] == ';' || s[i + 4] == ' '
            || s[i + 4] == '\t' || s[i + 4] == '!' || s[i + 4] == '\n')
          return TRUE;
      }
    }
  }
  return FALSE;
}

// `<script>` / `<style>` / `<svg>` / `<template>` / `<textarea>` bitiş etiketine atlar.
I64 TrHamAtla(U8 *src, I64 pos, I64 slen, U8 *etiket, I64 ic_ice)
{
  I64 elen = TrUzun(etiket);
  I64 derin = 1;
  while (pos < slen) {
    if (src[pos] != '<') {
      pos++;
      goto devam;
    }
    if (pos + 2 + elen <= slen && src[pos + 1] == '/') {
      if (TrEsitKN(src + pos + 2, elen, etiket)) {
        I64 son = pos + 2 + elen;
        if (son >= slen || src[son] == '>' || src[son] == ' '
            || src[son] == '\t' || src[son] == '\n' || src[son] == '\r' || src[son] == '/') {
          while (son < slen && src[son] != '>') son++;
          if (son < slen) son++;
          derin--;
          if (derin <= 0) return son;
          pos = son;
          goto devam;
        }
      }
    } else if (ic_ice && pos + 1 + elen <= slen) {
      if (TrEsitKN(src + pos + 1, elen, etiket)) {
        I64 son = pos + 1 + elen;
        if (son < slen && (src[son] == '>' || src[son] == ' '
            || src[son] == '\t' || src[son] == '\n' || src[son] == '\r')) {
          derin++;
          pos = son;
          goto devam;
        }
      }
    }
    pos++;
  devam:
  }
  return slen;
}

// Etiket özniteliklerini tek geçişte toplamak için sabit tamponlar.
U8  tr_a_href[2048];   I64 tr_a_href_n;
U8  tr_a_alt[256];     I64 tr_a_alt_n;
U8  tr_a_id[128];      I64 tr_a_id_n;
U8  tr_a_name[128];    I64 tr_a_name_n;
U8  tr_a_val[1024];    I64 tr_a_val_n;  I64 tr_a_has_val;
U8  tr_a_type[32];     I64 tr_a_type_n;
U8  tr_a_action[1024]; I64 tr_a_action_n;
U8  tr_a_method[16];   I64 tr_a_method_n;
U8  tr_a_place[128];   I64 tr_a_place_n;
I64 tr_a_gizli, tr_a_secili, tr_a_kapali;

U0 TrOznitelikSifirla()
{
  tr_a_href[0] = 0;   tr_a_href_n = 0;
  tr_a_alt[0] = 0;    tr_a_alt_n = 0;
  tr_a_id[0] = 0;     tr_a_id_n = 0;
  tr_a_name[0] = 0;   tr_a_name_n = 0;
  tr_a_val[0] = 0;    tr_a_val_n = 0;  tr_a_has_val = 0;
  tr_a_type[0] = 0;   tr_a_type_n = 0;
  tr_a_action[0] = 0; tr_a_action_n = 0;
  tr_a_method[0] = 0; tr_a_method_n = 0;
  tr_a_place[0] = 0;  tr_a_place_n = 0;
  tr_a_gizli = 0;
  tr_a_secili = 0;
  tr_a_kapali = 0;
}

// Öznitelik değerini (varlıkları çözerek) doğrudan hedef tampona yazar.
U0 TrOznDegerCoz(U8 *src, I64 bas, I64 son, U8 *hedef, I64 kap, I64 *boy_out)
{
  I64 p = bas, out = 0, lim = kap - 1;
  while (p < son && out < lim) {
    U8 c = src[p];
    if (c == '&') {
      TrBuf tmp;
      TrBufAc(&tmp, 16);
      p = TrVarlikCoz(src, p, son, &tmp);
      I64 k;
      for (k = 0; k < tmp.boy && out < lim; k++) hedef[out++] = tmp.veri[k];
      TrBufKapat(&tmp);
    } else if (c < 0x20 || c == 0x7F) {
      if (c == '\t' || c == '\n' || c == '\r') hedef[out++] = ' ';
      p++;
    } else {
      hedef[out++] = c;
      p++;
    }
  }
  hedef[out] = 0;
  *boy_out = out;
}

// Form denetimi ekler, dizinini döndürür (limit dolduysa -1).
I64 TrFormAlaniEkle(I64 frm, I64 tur, U8 *ad, I64 ad_n, U8 *deger, I64 deg_n,
                    U8 *etiket, I64 etk_n, I64 secili, I64 kapali)
{
  if (tr_fm_say >= TR_MAX_ALAN) return -1;
  I64 idx = tr_fm_say++;
  TrI64Ekle(&tr_fm_form, frm);
  TrI64Ekle(&tr_fm_tur, tur);
  TrI64Ekle(&tr_fm_ad_off, TrHavuzEkle(ad, ad_n));
  TrI64Ekle(&tr_fm_ad_boy, ad_n);
  TrI64Ekle(&tr_fm_etiket_off, TrHavuzEkle(etiket, etk_n));
  TrI64Ekle(&tr_fm_etiket_boy, etk_n);
  TrI64Ekle(&tr_fm_secili, secili);
  TrI64Ekle(&tr_fm_sec_ilk, 0);
  TrI64Ekle(&tr_fm_sec_say, 0);
  TrI64Ekle(&tr_fm_kapali, kapali);

  I64 kap = deg_n + 64;
  if (kap < 64) kap = 64;
  U8 *buf = MAlloc(kap);
  if (deg_n > 0) MemCpy(buf, deger, deg_n);
  buf[deg_n] = 0;
  tr_fm_deger[idx] = buf;
  tr_fm_dboy[idx] = deg_n;
  tr_fm_dkap[idx] = kap;
  return idx;
}

// Metin parçasını `tr_metin` havuzuna işleyip IR'ye ekler.
// Sıcak döngü: yerel gösterici ve uzunlukla çalışır, bayt başına çağrı yapmaz.
U0 TrMetinIsle(U8 *src, I64 bas, I64 son, I64 stil, I64 bag_no, I64 pre, I64 *son_bos)
{
  if (bas >= son) return;
  TrBufYerAc(&tr_metin, son - bas + 16);
  U8 *dst = tr_metin.veri;
  I64 dl = tr_metin.boy;
  I64 ilk_off = dl;
  I64 p = bas;
  I64 sb = *son_bos;
  while (p < son) {
    U8 c = src[p];
    if (c == '&') {
      tr_metin.boy = dl;
      I64 once = dl;
      p = TrVarlikCoz(src, p, son, &tr_metin);
      dl = tr_metin.boy;
      if (dl > once) {
        if (!pre && dl == once + 1 && tr_metin.veri[once] == ' ') {
          if (sb) {
            dl = once;
            tr_metin.boy = once;
          } else {
            sb = 1;
          }
        } else {
          sb = 0;
        }
      }
      TrBufYerAc(&tr_metin, son - p + 16);
      dst = tr_metin.veri;
      goto devam_m;
    }
    if (pre) {
      if (c == '\r') {
        p++;
      } else if (c == '\t') {
        tr_metin.boy = dl;
        TrBufYerAc(&tr_metin, son - p + 8);
        dst = tr_metin.veri;
        dst[dl++] = ' '; dst[dl++] = ' '; dst[dl++] = ' '; dst[dl++] = ' ';
        p++;
      } else if (c == '\n' || (c >= 0x20 && c != 0x7F)) {
        if (c == 0xE2 && p + 2 < son && src[p + 1] == 0x80) {
          U8 c3 = src[p + 2];
          if (c3 == 0x98 || c3 == 0x99) { dst[dl++] = '\''; p += 3; goto devam_m; }
          if (c3 == 0x9C || c3 == 0x9D) { dst[dl++] = '"';  p += 3; goto devam_m; }
          if (c3 == 0x93 || c3 == 0x94) { dst[dl++] = '-';  p += 3; goto devam_m; }
          if (c3 == 0xA6) { dst[dl++] = '.'; dst[dl++] = '.'; dst[dl++] = '.'; p += 3; goto devam_m; }
          if (c3 == 0xA2) { dst[dl++] = '*'; p += 3; goto devam_m; }
        }
        dst[dl++] = c;
        p++;
      } else {
        p++;
      }
    } else {
      if (c > ' ' && c < 0x7F) {
        dst[dl++] = c;
        sb = 0;
        p++;
      } else if (c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\f') {
        if (!sb) {
          dst[dl++] = ' ';
          sb = 1;
        }
        p++;
      } else if (c < 0x20 || c == 0x7F) {
        p++;
      } else if (c == 0xC2 && p + 1 < son && src[p + 1] == 0xA0) {
        if (!sb) {
          dst[dl++] = ' ';
          sb = 1;
        }
        p += 2;
      } else if (c == 0xE2 && p + 2 < son && src[p + 1] == 0x80) {
        U8 c3 = src[p + 2];
        if (c3 == 0x98 || c3 == 0x99) { dst[dl++] = '\''; sb = 0; p += 3; goto devam_m; }
        if (c3 == 0x9C || c3 == 0x9D) { dst[dl++] = '"';  sb = 0; p += 3; goto devam_m; }
        if (c3 == 0x93 || c3 == 0x94) { dst[dl++] = '-';  sb = 0; p += 3; goto devam_m; }
        if (c3 == 0xA6) { dst[dl++] = '.'; dst[dl++] = '.'; dst[dl++] = '.'; sb = 0; p += 3; goto devam_m; }
        if (c3 == 0xA2) { dst[dl++] = '*'; sb = 0; p += 3; goto devam_m; }
        if (c3 == 0x8B || c3 == 0x8C || c3 == 0x8D || c3 == 0x8E || c3 == 0x8F) { p += 3; goto devam_m; }
        dst[dl++] = c;
        sb = 0;
        p++;
      } else {
        dst[dl++] = c;
        sb = 0;
        p++;
      }
    }
  devam_m:
  }
  dst[dl] = 0;
  tr_metin.boy = dl;
  *son_bos = sb;
  I64 eklenen = dl - ilk_off;
  if (eklenen > 0) {
    I64 bayrak = stil | ((bag_no + 1) << 16);
    TrIrEkle(TR_IR_METIN, ilk_off, eklenen, bayrak);
  }
}

// Ziyaret edilmiş mi? (Form.HC'de tanımlanır)
Bool TrZiyaretEdildiMi(U8 *u);

// Ana HTML ayrıştırıcısı: her türlü bayt dizisinde güvenli, özyinelemesiz.
U0 TrHtmlAyristir(U8 *src, I64 slen)
{
  TrBelgeHazirla;
  tr_sayfa_duz = 0;
  if (!src || slen <= 0) return;

  I64 pos = 0;
  // UTF-8 BOM atla
  if (slen >= 3 && src[0] == 0xEF && src[1] == 0xBB && src[2] == 0xBF) pos = 3;

  // Stil ve yapı durumları (özyineleme yok, derinlik sınırlı)
  I64 d_head = 0, d_title = 0;
  I64 d_b = 0, d_i = 0, d_code = 0, d_pre = 0, d_bq = 0, d_h = 0;
  I64 bag_no = -1;
  I64 gizli_yigin[32];
  I64 gizli_derin = 0;
  I64 gizli_tasan = 0;
  I64 liste_tur[16];
  I64 liste_say[16];
  I64 liste_derin = 0;
  I64 tablo_derin = 0;
  I64 aktif_form = -1;
  I64 aktif_sec = -1;
  I64 aktif_opt = 0;
  I64 opt_has_val = 0;
  I64 opt_sel = 0;
  U8  opt_val_buf[256];
  I64 opt_val_n = 0;
  TrBuf opt_txt;
  TrBufAc(&opt_txt, 64);

  I64 aktif_dugme = -1;
  TrBuf dugme_txt;
  TrBufAc(&dugme_txt, 64);

  TrBuf baslik_buf;
  TrBufAc(&baslik_buf, 128);

  I64 son_bos = 1;

  while (pos < slen) {
    // 1) Düz metin parçasını '<' görene dek tara.
    if (src[pos] != '<') {
      I64 bas = pos;
      while (pos < slen && src[pos] != '<') pos++;
      if (d_title) {
        if (baslik_buf.boy < 120) {
          I64 p = bas;
          while (p < pos && baslik_buf.boy < 120) {
            if (src[p] == '&') p = TrVarlikCoz(src, p, pos, &baslik_buf);
            else { TrBufBayt(&baslik_buf, src[p]); p++; }
          }
        }
      } else if (aktif_opt) {
        I64 p = bas;
        while (p < pos && opt_txt.boy < 120) {
          if (src[p] == '&') p = TrVarlikCoz(src, p, pos, &opt_txt);
          else { TrBufBayt(&opt_txt, src[p]); p++; }
        }
      } else if (aktif_dugme >= 0) {
        I64 p = bas;
        while (p < pos && dugme_txt.boy < 120) {
          if (src[p] == '&') p = TrVarlikCoz(src, p, pos, &dugme_txt);
          else { TrBufBayt(&dugme_txt, src[p]); p++; }
        }
      } else if (!d_head && gizli_derin == 0 && gizli_tasan == 0 && aktif_sec < 0) {
        I64 stil = 0;
        if (d_b > 0) stil |= TR_ST_KALIN;
        if (d_i > 0) stil |= TR_ST_EGIK;
        if (d_code > 0) stil |= TR_ST_KOD;
        if (d_pre > 0) stil |= TR_ST_PRE;
        if (d_h == 1 || d_h == 2) stil |= TR_ST_BASLIK1;
        else if (d_h >= 3) stil |= TR_ST_BASLIK2;
        if (d_bq > 0) stil |= TR_ST_ALINTI;
        TrMetinIsle(src, bas, pos, stil, bag_no, d_pre > 0, &son_bos);
      }
      goto dongu_son;
    }

    // 2) '<' ile başlayan yapılar: yorum, CDATA, DOCTYPE, etiket.
    // Yorum: <!-- ... --> (kısa kapanan <!--> ve <!---> dahil)
    if (pos + 3 < slen && src[pos + 1] == '!' && src[pos + 2] == '-' && src[pos + 3] == '-') {
      pos += 4;
      if (pos < slen && src[pos] == '>') { pos++; goto dongu_son; }
      if (pos + 1 < slen && src[pos] == '-' && src[pos + 1] == '>') { pos += 2; goto dongu_son; }
      while (pos + 2 < slen) {
        if (src[pos] == '-' && src[pos + 1] == '-' && src[pos + 2] == '>') {
          pos += 3;
          goto dongu_son;
        }
        pos++;
      }
      pos = slen;
      goto dongu_son;
    }
    // CDATA: <![CDATA[ ... ]]>
    if (pos + 8 < slen && src[pos + 1] == '!' && src[pos + 2] == '['
        && TrEsitKN(src + pos + 3, 6, "cdata[")) {
      pos += 9;
      I64 cbas = pos;
      while (pos + 2 < slen) {
        if (src[pos] == ']' && src[pos + 1] == ']' && src[pos + 2] == '>') break;
        pos++;
      }
      I64 cson = pos;
      if (pos + 2 < slen) pos += 3; else pos = slen;
      if (!d_head && gizli_derin == 0 && gizli_tasan == 0) {
        I64 stil = d_pre > 0 ? TR_ST_PRE : 0;
        TrMetinIsle(src, cbas, cson, stil, bag_no, d_pre > 0, &son_bos);
      }
      goto dongu_son;
    }
    // DOCTYPE veya <? ... >
    if (pos + 1 < slen && (src[pos + 1] == '!' || src[pos + 1] == '?')) {
      pos += 2;
      while (pos < slen && src[pos] != '>') pos++;
      if (pos < slen) pos++;
      goto dongu_son;
    }

    // Etiket adı oku
    I64 tpos = pos + 1;
    I64 kapama = 0;
    if (tpos < slen && src[tpos] == '/') {
      kapama = 1;
      tpos++;
    }
    U8 tad[32];
    I64 tn = 0;
    while (tpos < slen) {
      U8 c = src[tpos];
      if (c >= 'a' && c <= 'z') {
        if (tn < 31) tad[tn++] = c;
        tpos++;
      } else if (c >= 'A' && c <= 'Z') {
        if (tn < 31) tad[tn++] = c + 32;
        tpos++;
      } else if ((c >= '0' && c <= '9') || c == '-' || c == ':') {
        if (tn < 31) tad[tn++] = c;
        tpos++;
      } else {
        break;
      }
    }
    tad[tn] = 0;
    if (tn == 0) {
      // Etiket değil, çıplak '<' karakteri.
      if (!d_head && !d_title && gizli_derin == 0 && gizli_tasan == 0 && aktif_sec < 0) {
        TrBufBayt(&tr_metin, '<');
        I64 bayrak = (bag_no + 1) << 16;
        TrIrEkle(TR_IR_METIN, tr_metin.boy - 1, 1, bayrak);
        son_bos = 0;
      }
      pos++;
      goto dongu_son;
    }

    // Öznitelikleri oku (kapanış etiketinde veya '>' hemen geliyorsa hızlı geç)
    I64 kendinden_kapali = 0;
    I64 ozn_var = 0;
    if (kapama || (tpos < slen && src[tpos] == '>')) {
      while (tpos < slen && src[tpos] != '>') tpos++;
    } else {
      TrOznitelikSifirla;
      ozn_var = 1;
      while (tpos < slen && src[tpos] != '>') {
        while (tpos < slen && (src[tpos] == ' ' || src[tpos] == '\t'
               || src[tpos] == '\n' || src[tpos] == '\r')) tpos++;
        if (tpos >= slen || src[tpos] == '>') break;
        if (src[tpos] == '/') {
          kendinden_kapali = 1;
          tpos++;
          goto ozn_son;
        }
        U8 oad[32];
        I64 on = 0;
        while (tpos < slen) {
          U8 c = src[tpos];
          if (c == '=' || c == '>' || c == '/' || c == ' ' || c == '\t'
              || c == '\n' || c == '\r') break;
          if (c >= 'A' && c <= 'Z') c += 32;
          if (on < 31) oad[on++] = c;
          tpos++;
        }
        oad[on] = 0;
        while (tpos < slen && (src[tpos] == ' ' || src[tpos] == '\t'
               || src[tpos] == '\n' || src[tpos] == '\r')) tpos++;
        I64 vbas = tpos, vson = tpos, var_deg = 0;
        if (tpos < slen && src[tpos] == '=') {
          var_deg = 1;
          tpos++;
          while (tpos < slen && (src[tpos] == ' ' || src[tpos] == '\t'
                 || src[tpos] == '\n' || src[tpos] == '\r')) tpos++;
          if (tpos < slen && (src[tpos] == '"' || src[tpos] == '\'')) {
            U8 q = src[tpos++];
            vbas = tpos;
            while (tpos < slen && src[tpos] != q) tpos++;
            vson = tpos;
            if (tpos < slen) tpos++;
          } else {
            vbas = tpos;
            while (tpos < slen && src[tpos] != '>' && src[tpos] != ' '
                   && src[tpos] != '\t' && src[tpos] != '\n' && src[tpos] != '\r') tpos++;
            vson = tpos;
          }
        }
        if (on > 0) {
          U8 oc = oad[0];
          if (oc == 'h') {
            if (TrEsit(oad, "href")) TrOznDegerCoz(src, vbas, vson, tr_a_href, 2048, &tr_a_href_n);
            else if (TrEsit(oad, "hidden")) tr_a_gizli = 1;
          } else if (oc == 'a') {
            if (TrEsit(oad, "alt")) TrOznDegerCoz(src, vbas, vson, tr_a_alt, 256, &tr_a_alt_n);
            else if (TrEsit(oad, "action")) TrOznDegerCoz(src, vbas, vson, tr_a_action, 1024, &tr_a_action_n);
          } else if (oc == 'i') {
            if (TrEsit(oad, "id")) TrOznDegerCoz(src, vbas, vson, tr_a_id, 128, &tr_a_id_n);
          } else if (oc == 'n') {
            if (TrEsit(oad, "name")) TrOznDegerCoz(src, vbas, vson, tr_a_name, 128, &tr_a_name_n);
          } else if (oc == 'v') {
            if (TrEsit(oad, "value")) { tr_a_has_val = 1; TrOznDegerCoz(src, vbas, vson, tr_a_val, 1024, &tr_a_val_n); }
          } else if (oc == 't') {
            if (TrEsit(oad, "type")) TrOznDegerCoz(src, vbas, vson, tr_a_type, 32, &tr_a_type_n);
          } else if (oc == 'm') {
            if (TrEsit(oad, "method")) TrOznDegerCoz(src, vbas, vson, tr_a_method, 16, &tr_a_method_n);
          } else if (oc == 'p') {
            if (TrEsit(oad, "placeholder")) TrOznDegerCoz(src, vbas, vson, tr_a_place, 128, &tr_a_place_n);
          } else if (oc == 'c') {
            if (TrEsit(oad, "checked")) tr_a_secili = 1;
          } else if (oc == 'd') {
            if (TrEsit(oad, "disabled")) tr_a_kapali = 1;
          } else if (oc == 's') {
            if (TrEsit(oad, "selected")) tr_a_secili = 1;
            else if (TrEsit(oad, "style") && var_deg && vson > vbas) {
              I64 sn = vson - vbas;
              if (sn > 512) sn = 512;
              if (TrStyleGizliMi(src + vbas, sn)) tr_a_gizli = 1;
            }
          }
        }
      ozn_son:
      }
    }
    if (!ozn_var) {
      tr_a_href_n = 0; tr_a_alt_n = 0; tr_a_id_n = 0; tr_a_name_n = 0;
      tr_a_val_n = 0; tr_a_has_val = 0; tr_a_type_n = 0; tr_a_action_n = 0;
      tr_a_method_n = 0; tr_a_place_n = 0; tr_a_gizli = 0; tr_a_secili = 0; tr_a_kapali = 0;
    }
    if (tpos < slen && src[tpos] == '>') tpos++;
    pos = tpos;

    I64 tg = TrEtiketKimlik(tad);

    // <title> kapatma
    if (kapama && tg == TR_TG_TITLE) {
      d_title = 0;
      if (!tr_baslik[0] && baslik_buf.boy > 0)
        TrTemizBaslik(tr_baslik, 128, baslik_buf.veri, baslik_buf.boy);
      goto dongu_son;
    }

    // Gizli alt ağaç kapatma
    if (kapama && (gizli_derin > 0 || gizli_tasan > 0)) {
      if (gizli_tasan > 0) {
        gizli_tasan--;
        goto dongu_son;
      }
      if (gizli_yigin[gizli_derin - 1] == tg) {
        gizli_derin--;
        goto dongu_son;
      }
    }

    // Ham atlanan etiketler (gizliyken bile <script> içi atlanmalı!)
    if (!kapama && !kendinden_kapali) {
      if (tg == TR_TG_SCRIPT || tg == TR_TG_STYLE || tg == TR_TG_NOSCRIPT) {
        pos = TrHamAtla(src, pos, slen, tad, 0);
        goto dongu_son;
      }
      if (tg == TR_TG_TEMPLATE || tg == TR_TG_SVG) {
        pos = TrHamAtla(src, pos, slen, tad, 1);
        goto dongu_son;
      }
    }

    // Gizli öznitelik veya display:none ile yeni gizli alt ağaç açma
    if (!kapama && tr_a_gizli) {
      if (kendinden_kapali || TrBosEtiketMi(tg)) goto dongu_son;
      if (gizli_derin < 32) gizli_yigin[gizli_derin++] = tg;
      else gizli_tasan++;
      goto dongu_son;
    }
    if (gizli_derin > 0 || gizli_tasan > 0) goto dongu_son;

    // Gövde etiketi görünce <head> otomatik kapanır (tag-soup güvenliği).
    if (!kapama && d_head && tg != TR_TG_HEAD && tg != TR_TG_TITLE
        && tg != TR_TG_BASE && tg != TR_TG_VOID && tg != TR_TG_BILINMEZ) {
      d_head = 0;
    }

    // Çapa kaydı (id="..." veya <a name="...">)
    if (!kapama && !d_head) {
      if (tr_a_id_n > 0) {
        I64 co = TrHavuzEkle(tr_a_id, tr_a_id_n);
        TrIrEkle(TR_IR_CAPA, co, tr_a_id_n, 0);
      } else if (tg == TR_TG_A && tr_a_name_n > 0) {
        I64 co = TrHavuzEkle(tr_a_name, tr_a_name_n);
        TrIrEkle(TR_IR_CAPA, co, tr_a_name_n, 0);
      }
      if (TrEsit(tad, "main")) TrIrEkle(TR_IR_CAPA, TrHavuzEkle("main", 4), 4, 0);
    }

    // Açık <option> sonlandırma
    if (aktif_opt && ((kapama && (tg == TR_TG_OPTION || tg == TR_TG_SELECT))
        || (!kapama && (tg == TR_TG_OPTION || tg == TR_TG_SELECT)))) {
      U8 *ot = opt_txt.veri;
      I64 on2 = opt_txt.boy;
      // Kenar boşluklarını kırp
      I64 ob = 0;
      while (ob < on2 && (ot[ob] == ' ' || ot[ob] == '\t' || ot[ob] == '\n' || ot[ob] == '\r')) ob++;
      while (on2 > ob && (ot[on2 - 1] == ' ' || ot[on2 - 1] == '\t'
             || ot[on2 - 1] == '\n' || ot[on2 - 1] == '\r')) on2--;
      I64 tlen = on2 - ob;
      I64 toff = TrHavuzEkle(ot + ob, tlen);
      I64 voff, vlen;
      if (opt_has_val) {
        voff = TrHavuzEkle(opt_val_buf, opt_val_n);
        vlen = opt_val_n;
      } else {
        voff = toff;
        vlen = tlen;
      }
      if (aktif_sec >= 0) {
        I64 s_idx = tr_fm_sec_say.veri[aktif_sec];
        TrI64Ekle(&tr_opt_val_off, voff);
        TrI64Ekle(&tr_opt_val_boy, vlen);
        TrI64Ekle(&tr_opt_txt_off, toff);
        TrI64Ekle(&tr_opt_txt_boy, tlen);
        tr_fm_sec_say.veri[aktif_sec] = s_idx + 1;
        if (opt_sel) tr_fm_secili.veri[aktif_sec] = s_idx;
      }
      aktif_opt = 0;
      TrBufTemizle(&opt_txt);
    }

    // Açık <button> kapatma
    if (kapama && tg == TR_TG_BUTTON && aktif_dugme >= 0) {
      U8 *bt = dugme_txt.veri;
      I64 bn = dugme_txt.boy;
      I64 bb = 0;
      while (bb < bn && (bt[bb] == ' ' || bt[bb] == '\t' || bt[bb] == '\n' || bt[bb] == '\r')) bb++;
      while (bn > bb && (bt[bn - 1] == ' ' || bt[bn - 1] == '\t'
             || bt[bn - 1] == '\n' || bt[bn - 1] == '\r')) bn--;
      if (bn > bb) {
        tr_fm_etiket_off.veri[aktif_dugme] = TrHavuzEkle(bt + bb, bn - bb);
        tr_fm_etiket_boy.veri[aktif_dugme] = bn - bb;
      }
      aktif_dugme = -1;
      TrBufTemizle(&dugme_txt);
      goto dongu_son;
    }

    // Etikete göre işlem (HolyP switch yalnız tamsayı sabitleri kabul eder)
    switch (tg) {
      case 1: // TR_TG_HEAD
        d_head = !kapama;
        break;
      case 2: // TR_TG_BODY
        if (!kapama) d_head = 0;
        break;
      case 3: // TR_TG_TITLE
        if (!kapama && !kendinden_kapali) {
          d_title = 1;
          TrBufTemizle(&baslik_buf);
        }
        break;
      case 4: // TR_TG_BASE
        if (!kapama && tr_a_href_n > 0) {
          U8 *j = UrlJoin(tr_taban_url, tr_a_href);
          if (j && j[0]) {
            I64 jn = TrUzun(j);
            if (jn < 1023) StrCpy(tr_taban_url, j);
          }
          if (j) Free(j);
        }
        break;
      case 10: case 11: case 12:
      case 13: case 14: case 15: // TR_TG_H1..H6
        if (!kapama) {
          d_h = tg - TR_TG_H1 + 1;
          TrIrEkle(TR_IR_PARAGRAF, 1, 0, 0);
          TrIrEkle(TR_IR_BASLIK, d_h, 0, 0);
          son_bos = 1;
        } else {
          d_h = 0;
          TrIrEkle(TR_IR_BASLIK, 0, 0, 0);
          TrIrEkle(TR_IR_PARAGRAF, 1, 0, 0);
          son_bos = 1;
        }
        break;
      case 16: // TR_TG_P
        TrIrEkle(TR_IR_PARAGRAF, 1, 0, 0);
        son_bos = 1;
        break;
      case 17: // TR_TG_DIV
        TrIrEkle(TR_IR_PARAGRAF, 0, 0, 0);
        son_bos = 1;
        break;
      case 18: // TR_TG_BR
        if (!kapama) {
          TrIrEkle(TR_IR_BR, 0, 0, 0);
          son_bos = 1;
        }
        break;
      case 19: // TR_TG_HR
        if (!kapama) {
          TrIrEkle(TR_IR_HR, 0, 0, 0);
          son_bos = 1;
        }
        break;
      case 29: // TR_TG_B
        if (!kapama) d_b++; else if (d_b > 0) d_b--;
        break;
      case 30: // TR_TG_I
        if (!kapama) d_i++; else if (d_i > 0) d_i--;
        break;
      case 28: // TR_TG_CODE
        if (!kapama) d_code++; else if (d_code > 0) d_code--;
        break;
      case 27: // TR_TG_PRE
        if (!kapama) {
          d_pre++;
          TrIrEkle(TR_IR_PRE_BAS, 0, 0, 0);
          son_bos = 1;
        } else {
          if (d_pre > 0) d_pre--;
          TrIrEkle(TR_IR_PRE_SON, 0, 0, 0);
          son_bos = 1;
        }
        break;
      case 26: // TR_TG_BLOCKQUOTE
        if (!kapama) {
          if (d_bq < 8) d_bq++;
          TrIrEkle(TR_IR_PARAGRAF, 1, 0, 0);
          TrIrEkle(TR_IR_ALINTI, d_bq, 0, 0);
          son_bos = 1;
        } else {
          if (d_bq > 0) d_bq--;
          TrIrEkle(TR_IR_PARAGRAF, 1, 0, 0);
          TrIrEkle(TR_IR_ALINTI, d_bq, 0, 0);
          son_bos = 1;
        }
        break;
      case 20: // TR_TG_UL
      case 21: // TR_TG_OL
      case 22: // TR_TG_DL
        if (!kapama) {
          if (liste_derin < 16) {
            I64 lt = 0;
            if (tg == TR_TG_OL) lt = 1;
            else if (tg == TR_TG_DL) lt = 2;
            liste_tur[liste_derin] = lt;
            liste_say[liste_derin] = 0;
            liste_derin++;
          }
          TrIrEkle(TR_IR_PARAGRAF, liste_derin == 1 ? 1 : 0, 0, 0);
          son_bos = 1;
        } else {
          if (liste_derin > 0) liste_derin--;
          TrIrEkle(TR_IR_PARAGRAF, liste_derin == 0 ? 1 : 0, 0, 0);
          son_bos = 1;
        }
        break;
      case 23: // TR_TG_LI
        if (!kapama) {
          I64 der = liste_derin;
          if (der < 1) der = 1;
          I64 lt = liste_derin > 0 ? liste_tur[liste_derin - 1] : 0;
          TrBuf isaret;
          TrBufAc(&isaret, 16);
          if (lt == 1 && liste_derin > 0) {
            liste_say[liste_derin - 1]++;
            TrBufSayi(&isaret, liste_say[liste_derin - 1]);
            TrBufYazi(&isaret, ". ");
          } else {
            if ((der - 1) % 3 == 0) TrBufYazi(&isaret, "* ");
            else if ((der - 1) % 3 == 1) TrBufYazi(&isaret, "- ");
            else TrBufYazi(&isaret, "+ ");
          }
          I64 ioff = tr_metin.boy;
          TrBufEkle(&tr_metin, isaret.veri, isaret.boy);
          TrIrEkle(TR_IR_LI, der * 2, ioff, isaret.boy);
          TrBufKapat(&isaret);
          son_bos = 1;
        } else {
          TrIrEkle(TR_IR_PARAGRAF, 0, 0, 0);
          son_bos = 1;
        }
        break;
      case 24: // TR_TG_DT
        if (!kapama) {
          I64 der = liste_derin > 0 ? liste_derin * 2 : 2;
          TrIrEkle(TR_IR_LI, der, 0, 0);
          d_b++;
          son_bos = 1;
        } else {
          if (d_b > 0) d_b--;
        }
        break;
      case 25: // TR_TG_DD
        if (!kapama) {
          I64 der = liste_derin > 0 ? liste_derin * 2 + 2 : 4;
          TrIrEkle(TR_IR_LI, der, 0, 0);
          son_bos = 1;
        } else {
          TrIrEkle(TR_IR_PARAGRAF, 0, 0, 0);
          son_bos = 1;
        }
        break;
      case 31: // TR_TG_A
        if (!kapama) {
          bag_no = -1;
          if (tr_a_href_n > 0) {
            U8 *coz = NULL;
            I64 coz_n = 0;
            if (tr_a_href[0] == '#') {
              coz = TrKopyalaN(tr_a_href, tr_a_href_n);
              coz_n = tr_a_href_n;
            } else {
              coz = UrlJoin(tr_taban_url, tr_a_href);
              coz_n = TrUzun(coz);
            }
            if (coz && coz_n > 0) {
              bag_no = tr_bag_off.boy;
              TrI64Ekle(&tr_bag_off, TrHavuzEkle(coz, coz_n));
              TrI64Ekle(&tr_bag_boy, coz_n);
              TrI64Ekle(&tr_bag_ziy, TrZiyaretEdildiMi(coz) ? 1 : 0);
            }
            if (coz) Free(coz);
          }
        } else {
          bag_no = -1;
        }
        break;
      case 32: // TR_TG_IMG
        if (!kapama) {
          I64 ioff = tr_metin.boy;
          if (tr_a_alt_n > 0) {
            TrBufYazi(&tr_metin, "[resim: ");
            TrBufEkle(&tr_metin, tr_a_alt, tr_a_alt_n);
            TrBufBayt(&tr_metin, ']');
          } else {
            TrBufYazi(&tr_metin, "[resim]");
          }
          I64 bayrak = TR_ST_RESIM | ((bag_no + 1) << 16);
          TrIrEkle(TR_IR_METIN, ioff, tr_metin.boy - ioff, bayrak);
          son_bos = 0;
        }
        break;
      case 33: // TR_TG_TABLE
        if (!kapama) {
          tablo_derin++;
          TrIrEkle(TR_IR_PARAGRAF, 1, 0, 0);
          TrIrEkle(TR_IR_TABLO_BAS, tablo_derin, 0, 0);
          son_bos = 1;
        } else {
          if (tablo_derin > 0) tablo_derin--;
          TrIrEkle(TR_IR_TABLO_SON, tablo_derin, 0, 0);
          TrIrEkle(TR_IR_PARAGRAF, 1, 0, 0);
          son_bos = 1;
        }
        break;
      case 34: // TR_TG_TR
        if (!kapama) {
          TrIrEkle(TR_IR_TR_BAS, 0, 0, 0);
          son_bos = 1;
        } else {
          TrIrEkle(TR_IR_TR_SON, 0, 0, 0);
          son_bos = 1;
        }
        break;
      case 35: // TR_TG_TD
      case 36: // TR_TG_TH
        if (!kapama) {
          TrIrEkle(TR_IR_TD_BAS, tg == TR_TG_TH ? 1 : 0, 0, 0);
          if (tg == TR_TG_TH) d_b++;
          son_bos = 1;
        } else {
          if (tg == TR_TG_TH && d_b > 0) d_b--;
          TrIrEkle(TR_IR_TD_SON, 0, 0, 0);
          son_bos = 1;
        }
        break;
      case 37: // TR_TG_FORM
        if (!kapama) {
          aktif_form = tr_frm_eylem_off.boy;
          I64 eo = TrHavuzEkle(tr_a_action, tr_a_action_n);
          TrI64Ekle(&tr_frm_eylem_off, eo);
          TrI64Ekle(&tr_frm_eylem_boy, tr_a_action_n);
          TrI64Ekle(&tr_frm_yontem, TrEsitK(tr_a_method, "post") ? 1 : 0);
          TrIrEkle(TR_IR_PARAGRAF, 0, 0, 0);
          son_bos = 1;
        } else {
          aktif_form = -1;
          TrIrEkle(TR_IR_PARAGRAF, 0, 0, 0);
          son_bos = 1;
        }
        break;
      case 38: // TR_TG_INPUT
        if (!kapama) {
          I64 ftur = TR_FM_METIN;
          if (TrEsitK(tr_a_type, "search")) ftur = TR_FM_ARA;
          else if (TrEsitK(tr_a_type, "password")) ftur = TR_FM_SIFRE;
          else if (TrEsitK(tr_a_type, "hidden")) ftur = TR_FM_GIZLI;
          else if (TrEsitK(tr_a_type, "checkbox")) ftur = TR_FM_ONAY;
          else if (TrEsitK(tr_a_type, "radio")) ftur = TR_FM_RADYO;
          else if (TrEsitK(tr_a_type, "submit")) ftur = TR_FM_GONDER;
          else if (TrEsitK(tr_a_type, "button") || TrEsitK(tr_a_type, "reset")) ftur = TR_FM_DUGME;

          U8 *etk = tr_a_place;
          I64 etk_n = tr_a_place_n;
          if (ftur == TR_FM_GONDER || ftur == TR_FM_DUGME) {
            if (tr_a_val_n > 0) {
              etk = tr_a_val;
              etk_n = tr_a_val_n;
            } else if (ftur == TR_FM_GONDER) {
              etk = "Gönder";
              etk_n = TrUzun(etk);
            } else {
              etk = "Düğme";
              etk_n = TrUzun(etk);
            }
          }
          I64 fi = TrFormAlaniEkle(aktif_form, ftur, tr_a_name, tr_a_name_n,
                                   tr_a_val, tr_a_val_n, etk, etk_n,
                                   tr_a_secili, tr_a_kapali);
          if (fi >= 0 && ftur != TR_FM_GIZLI) {
            TrIrEkle(TR_IR_FORM, fi, 0, 0);
            son_bos = 0;
          }
        }
        break;
      case 39: // TR_TG_SELECT
        if (!kapama) {
          I64 fi = TrFormAlaniEkle(aktif_form, TR_FM_SEC, tr_a_name, tr_a_name_n,
                                   "", 0, "", 0, 0, tr_a_kapali);
          if (fi >= 0) {
            tr_fm_sec_ilk.veri[fi] = tr_opt_val_off.boy;
            tr_fm_sec_say.veri[fi] = 0;
            aktif_sec = fi;
            TrIrEkle(TR_IR_FORM, fi, 0, 0);
            son_bos = 0;
          }
        } else {
          aktif_sec = -1;
        }
        break;
      case 40: // TR_TG_OPTION
        if (!kapama && aktif_sec >= 0) {
          aktif_opt = 1;
          opt_has_val = tr_a_has_val;
          opt_sel = tr_a_secili;
          opt_val_n = tr_a_val_n;
          if (opt_val_n > 255) opt_val_n = 255;
          if (opt_val_n > 0) MemCpy(opt_val_buf, tr_a_val, opt_val_n);
          opt_val_buf[opt_val_n] = 0;
          TrBufTemizle(&opt_txt);
        }
        break;
      case 41: // TR_TG_TEXTAREA
        if (!kapama && !kendinden_kapali) {
          I64 son_ta = TrHamAtla(src, pos, slen, "textarea", 0);
          I64 ic_son = son_ta;
          while (ic_son > pos && src[ic_son - 1] != '<') ic_son--;
          if (ic_son > pos && src[ic_son - 1] == '<') ic_son--;
          else ic_son = son_ta;
          U8 ta_val[512];
          I64 ta_n = 0;
          TrOznDegerCoz(src, pos, ic_son, ta_val, 512, &ta_n);
          I64 fi = TrFormAlaniEkle(aktif_form, TR_FM_ALAN, tr_a_name, tr_a_name_n,
                                   ta_val, ta_n, tr_a_place, tr_a_place_n,
                                   0, tr_a_kapali);
          if (fi >= 0) {
            TrIrEkle(TR_IR_FORM, fi, 0, 0);
            son_bos = 0;
          }
          pos = son_ta;
        }
        break;
      case 42: // TR_TG_BUTTON
        if (!kapama) {
          I64 ftur = TR_FM_GONDER;
          if (TrEsitK(tr_a_type, "button") || TrEsitK(tr_a_type, "reset"))
            ftur = TR_FM_DUGME;
          U8 *etk = tr_a_val_n > 0 ? tr_a_val : "Gönder";
          I64 fi = TrFormAlaniEkle(aktif_form, ftur, tr_a_name, tr_a_name_n,
                                   tr_a_val, tr_a_val_n, etk, TrUzun(etk),
                                   0, tr_a_kapali);
          if (fi >= 0) {
            TrIrEkle(TR_IR_FORM, fi, 0, 0);
            son_bos = 0;
            if (!kendinden_kapali) {
              aktif_dugme = fi;
              TrBufTemizle(&dugme_txt);
            }
          }
        }
        break;
    }
  dongu_son:
  }

  TrBufKapat(&opt_txt);
  TrBufKapat(&dugme_txt);
  TrBufKapat(&baslik_buf);
}

// HTML dışı düz metin sayfalarını <pre> gibi tek geçişte belgeye alır.
U0 TrDuzMetinYukle(U8 *src, I64 slen)
{
  TrBelgeHazirla;
  tr_sayfa_duz = 1;
  if (!src || slen <= 0) return;
  TrIrEkle(TR_IR_PRE_BAS, 0, 0, 0);
  I64 sb = 0;
  TrBufYerAc(&tr_metin, slen + 8);
  I64 ilk = tr_metin.boy;
  I64 p;
  for (p = 0; p < slen; p++) {
    U8 c = src[p];
    if (c == '\r') goto d_atla;
    if (c == '\t') {
      TrBufYerAc(&tr_metin, 4);
      tr_metin.veri[tr_metin.boy++] = ' ';
      tr_metin.veri[tr_metin.boy++] = ' ';
      tr_metin.veri[tr_metin.boy++] = ' ';
      tr_metin.veri[tr_metin.boy++] = ' ';
    } else if (c == '\n' || (c >= 0x20 && c != 0x7F)) {
      TrBufYerAc(&tr_metin, 1);
      tr_metin.veri[tr_metin.boy++] = c;
    }
  d_atla:
  }
  tr_metin.veri[tr_metin.boy] = 0;
  if (tr_metin.boy > ilk)
    TrIrEkle(TR_IR_METIN, ilk, tr_metin.boy - ilk, TR_ST_PRE);
  TrIrEkle(TR_IR_PRE_SON, 0, 0, 0);
  sb = sb;
}
