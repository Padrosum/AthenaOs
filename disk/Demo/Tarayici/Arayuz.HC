// Arayüz çizimi (yalnız görünen satırlar), klavye ve fare denetimi.

// ---- Yardımcılar

U0 TrBoyutGuncelle()
{
  I64 w = WinW, h = WinH;
  if (w < 160) w = 160;
  if (h < 80) h = 80;
  tr_win_w = w;
  tr_win_h = h;
  tr_sutun = (w - TR_SOL_X - TR_KAY_W - 2) / 8;
  if (tr_sutun < 12) tr_sutun = 12;
  tr_gor_sat = (h - TR_UST_H - TR_ALT_H) / TR_SAT_H;
  if (tr_gor_sat < 2) tr_gor_sat = 2;
}

U0 TrKaydirSinirla()
{
  I64 max_k = tr_satir_say - tr_gor_sat;
  if (max_k < 0) max_k = 0;
  if (tr_kaydir < 0) tr_kaydir = 0;
  if (tr_kaydir > max_k) tr_kaydir = max_k;
}

U0 TrSatirGorunurYap(I64 sat)
{
  if (sat < 0) return;
  if (sat < tr_kaydir) tr_kaydir = sat;
  else if (sat >= tr_kaydir + tr_gor_sat) tr_kaydir = sat - tr_gor_sat + 1;
  TrKaydirSinirla;
}

// `s[0..n]` dizgisini `tr_ciz_buf` içine en çok `max_sut` ekran karakteri olarak kopyalar.
// `sondan == 1` ise sondaki karakterleri gösterir (düzenlenen alanlar için).
U0 TrCizMetinHazirla(U8 *s, I64 n, I64 max_sut, I64 sondan)
{
  if (!s || n <= 0 || max_sut <= 0) {
    tr_ciz_buf[0] = 0;
    return;
  }
  I64 bas = 0;
  if (sondan) {
    I64 top = TrUtf8Say(s, n);
    if (top > max_sut) {
      I64 atla = top - max_sut;
      I64 k = 0;
      while (bas < n && k < atla) {
        bas += TrUtf8Adim(s, bas, n);
        k++;
      }
    }
  }
  I64 p = bas, sut = 0, out = 0;
  while (p < n && sut < max_sut) {
    I64 adim = TrUtf8Adim(s, p, n);
    if (out + adim >= 254) break;
    I64 j;
    for (j = 0; j < adim; j++) tr_ciz_buf[out++] = s[p + j];
    p += adim;
    sut++;
  }
  tr_ciz_buf[out] = 0;
}

// Form denetiminin güncel görünümünü `tr_ciz_buf`'a yazar (bellek ayırmaz).
U0 TrFormGorunumHazirla(I64 fi, I64 gen, I64 odakli)
{
  I64 tur = tr_fm_tur.veri[fi];
  if (tur == TR_FM_ONAY) {
    StrCpy(tr_ciz_buf, tr_fm_secili.veri[fi] ? "[x]" : "[ ]");
    return;
  }
  if (tur == TR_FM_RADYO) {
    StrCpy(tr_ciz_buf, tr_fm_secili.veri[fi] ? "(*)" : "( )");
    return;
  }
  if (tur == TR_FM_GONDER || tur == TR_FM_DUGME) {
    I64 eo = tr_fm_etiket_off.veri[fi];
    I64 eb = tr_fm_etiket_boy.veri[fi];
    I64 ic = gen - 4;
    if (ic < 1) ic = 1;
    tr_ciz_buf[0] = '[';
    tr_ciz_buf[1] = ' ';
    I64 p = 0, sut = 0, out = 2;
    U8 *et = tr_havuz.veri + eo;
    while (p < eb && sut < ic) {
      I64 ad = TrUtf8Adim(et, p, eb);
      if (out + ad >= 250) break;
      I64 j;
      for (j = 0; j < ad; j++) tr_ciz_buf[out++] = et[p + j];
      p += ad;
      sut++;
    }
    tr_ciz_buf[out++] = ' ';
    tr_ciz_buf[out++] = ']';
    tr_ciz_buf[out] = 0;
    return;
  }
  if (tur == TR_FM_SEC) {
    I64 say = tr_fm_sec_say.veri[fi];
    I64 sec = tr_fm_secili.veri[fi];
    U8 *ot = "";
    I64 ob = 0;
    if (say > 0) {
      if (sec < 0 || sec >= say) sec = 0;
      I64 oi = tr_fm_sec_ilk.veri[fi] + sec;
      ot = tr_havuz.veri + tr_opt_txt_off.veri[oi];
      ob = tr_opt_txt_boy.veri[oi];
    }
    I64 ic = gen - 4;
    if (ic < 1) ic = 1;
    tr_ciz_buf[0] = '[';
    I64 p = 0, sut = 0, out = 1;
    while (p < ob && sut < ic) {
      I64 ad = TrUtf8Adim(ot, p, ob);
      if (out + ad >= 248) break;
      I64 j;
      for (j = 0; j < ad; j++) tr_ciz_buf[out++] = ot[p + j];
      p += ad;
      sut++;
    }
    while (sut < ic && out < 248) { tr_ciz_buf[out++] = ' '; sut++; }
    tr_ciz_buf[out++] = ' ';
    tr_ciz_buf[out++] = 'v';
    tr_ciz_buf[out++] = ']';
    tr_ciz_buf[out] = 0;
    return;
  }
  // Metin / arama / şifre / textarea
  I64 ic = gen - 2;
  if (ic < 1) ic = 1;
  I64 dboy = tr_fm_dboy[fi];
  U8 *deg = tr_fm_deger[fi];
  I64 out = 0, sut = 0;
  tr_ciz_buf[out++] = '[';
  if (tur == TR_FM_SIFRE && dboy > 0) {
    I64 yildiz = TrUtf8Say(deg, dboy);
    if (yildiz > ic - (odakli ? 1 : 0)) yildiz = ic - (odakli ? 1 : 0);
    if (yildiz < 0) yildiz = 0;
    while (sut < yildiz && out < 250) { tr_ciz_buf[out++] = '*'; sut++; }
  } else if (dboy > 0) {
    I64 limit = ic - (odakli ? 1 : 0);
    if (limit < 1) limit = 1;
    I64 top = TrUtf8Say(deg, dboy);
    I64 p = 0;
    if (top > limit) {
      I64 atla = top - limit;
      I64 k = 0;
      while (p < dboy && k < atla) { p += TrUtf8Adim(deg, p, dboy); k++; }
    }
    while (p < dboy && sut < limit) {
      I64 ad = TrUtf8Adim(deg, p, dboy);
      if (out + ad >= 250) break;
      I64 j;
      for (j = 0; j < ad; j++) tr_ciz_buf[out++] = deg[p + j];
      p += ad;
      sut++;
    }
  } else if (!odakli && tr_fm_etiket_boy.veri[fi] > 0) {
    // Boş alanda yer tutucu (placeholder) göster
    U8 *pl = tr_havuz.veri + tr_fm_etiket_off.veri[fi];
    I64 plb = tr_fm_etiket_boy.veri[fi];
    I64 p = 0;
    while (p < plb && sut < ic) {
      I64 ad = TrUtf8Adim(pl, p, plb);
      if (out + ad >= 250) break;
      I64 j;
      for (j = 0; j < ad; j++) tr_ciz_buf[out++] = pl[p + j];
      p += ad;
      sut++;
    }
  }
  if (odakli && sut < ic && out < 250) { tr_ciz_buf[out++] = '_'; sut++; }
  while (sut < ic && out < 250) { tr_ciz_buf[out++] = ' '; sut++; }
  tr_ciz_buf[out++] = ']';
  tr_ciz_buf[out] = 0;
}

// ---- Çizim (yalnız görünen satırlar + üst/alt çubuk + kaydırma çubuğu)

U0 TrUstCubukCiz()
{
  GrRect(0, 0, tr_win_w, TR_UST_H, TR_RK_CUBUK);
  I64 dar = tr_win_w < 380;
  U8 *b_geri  = "[<]";
  U8 *b_ileri = "[>]";
  U8 *b_yen   = tr_istek_id >= 0 ? (dar ? "[X]" : "[Dur]") : (dar ? "[Y]" : "[Yenile]");
  U8 *b_ev    = dar ? "[E]" : "[Ev]";

  I64 x = 2;
  I64 w = TrUtf8Say(b_geri, TrUzun(b_geri)) * 8;
  tr_b_geri_x0 = x; tr_b_geri_x1 = x + w;
  GrRect(x, 2, w, 12, TR_RK_DUGME);
  GrPrint(x, 4, b_geri, tr_gec_yer > 0 ? TR_RK_DUGME_Y : TR_RK_SOLUK);
  x += w + 4;

  w = TrUtf8Say(b_ileri, TrUzun(b_ileri)) * 8;
  tr_b_ileri_x0 = x; tr_b_ileri_x1 = x + w;
  GrRect(x, 2, w, 12, TR_RK_DUGME);
  GrPrint(x, 4, b_ileri, tr_gec_yer + 1 < tr_gec_say ? TR_RK_DUGME_Y : TR_RK_SOLUK);
  x += w + 4;

  w = TrUtf8Say(b_yen, TrUzun(b_yen)) * 8;
  tr_b_yen_x0 = x; tr_b_yen_x1 = x + w;
  GrRect(x, 2, w, 12, TR_RK_DUGME);
  GrPrint(x, 4, b_yen, TR_RK_DUGME_Y);
  x += w + 4;

  w = TrUtf8Say(b_ev, TrUzun(b_ev)) * 8;
  tr_b_ev_x0 = x; tr_b_ev_x1 = x + w;
  GrRect(x, 2, w, 12, TR_RK_DUGME);
  GrPrint(x, 4, b_ev, TR_RK_DUGME_Y);
  x += w + 4;

  // Adres çubuğu
  I64 aw = tr_win_w - x - 4;
  if (aw < 16) aw = 16;
  tr_b_adr_x0 = x; tr_b_adr_x1 = x + aw;
  I64 azemin = tr_kip == TR_KIP_ADRES ? TR_RK_ODAK : TR_RK_ZEMIN;
  GrRect(x, 2, aw, 12, azemin);
  I64 asut = (aw - 4) / 8;
  if (asut < 1) asut = 1;
  if (tr_kip == TR_KIP_ADRES) {
    TrCizMetinHazirla(tr_adres_buf, tr_adres_boy, asut > 1 ? asut - 1 : 1, 1);
    I64 an = TrUzun(tr_ciz_buf);
    if (an < 252) { tr_ciz_buf[an] = '_'; tr_ciz_buf[an + 1] = 0; }
    GrPrint(x + 2, 4, tr_ciz_buf, TR_RK_ODAK_Y);
  } else {
    TrCizMetinHazirla(tr_adres_buf, tr_adres_boy, asut, 0);
    GrPrint(x + 2, 4, tr_ciz_buf, TR_RK_YAZI);
  }
}

U0 TrAltCubukCiz()
{
  I64 sy = tr_win_h - TR_ALT_H;
  GrRect(0, sy, tr_win_w, TR_ALT_H, TR_RK_CUBUK);
  I64 sut = (tr_win_w - 8) / 8;
  if (sut < 4) sut = 4;

  if (tr_kip == TR_KIP_ARA) {
    tr_ciz_buf[0] = 'A'; tr_ciz_buf[1] = 'r'; tr_ciz_buf[2] = 'a';
    tr_ciz_buf[3] = ':'; tr_ciz_buf[4] = ' ';
    I64 max_a = sut - 6;
    if (max_a < 1) max_a = 1;
    I64 out = 5, p = 0, s_cnt = 0;
    while (p < tr_ara_boy && s_cnt < max_a) {
      I64 ad = TrUtf8Adim(tr_ara_buf, p, tr_ara_boy);
      if (out + ad >= 250) break;
      I64 j;
      for (j = 0; j < ad; j++) tr_ciz_buf[out++] = tr_ara_buf[p + j];
      p += ad;
      s_cnt++;
    }
    tr_ciz_buf[out++] = '_';
    tr_ciz_buf[out] = 0;
    GrPrint(4, sy + 3, tr_ciz_buf, TR_RK_ODAK);
    return;
  }

  if (tr_kip == TR_KIP_KAYDET) {
    TrCizMetinHazirla(tr_durum_msj, TrUzun(tr_durum_msj), sut, 0);
    GrPrint(4, sy + 3, tr_ciz_buf, TR_RK_ODAK);
    return;
  }

  if (tr_istek_id >= 0) {
    TrCizMetinHazirla(tr_durum_msj, TrUzun(tr_durum_msj), sut, 0);
    GrPrint(4, sy + 3, tr_ciz_buf, TR_RK_CUBUK_Y);
    return;
  }

  if (tr_fare_bag >= 0 && tr_fare_bag < tr_bag_off.boy) {
    U8 *u = tr_havuz.veri + tr_bag_off.veri[tr_fare_bag];
    TrCizMetinHazirla(u, tr_bag_boy.veri[tr_fare_bag], sut, 0);
    GrPrint(4, sy + 3, tr_ciz_buf, TR_RK_CUBUK_Y);
    return;
  }

  if (tr_odak >= 0 && tr_odak < tr_odak_tur.boy && tr_odak_tur.veri[tr_odak] == 1) {
    I64 bno = tr_odak_ref.veri[tr_odak];
    if (bno >= 0 && bno < tr_bag_off.boy) {
      U8 *u = tr_havuz.veri + tr_bag_off.veri[bno];
      TrCizMetinHazirla(u, tr_bag_boy.veri[bno], sut, 0);
      GrPrint(4, sy + 3, tr_ciz_buf, TR_RK_CUBUK_Y);
      return;
    }
  }

  TrCizMetinHazirla(tr_durum_msj, TrUzun(tr_durum_msj), sut, 0);
  GrPrint(4, sy + 3, tr_ciz_buf, tr_durum_hata ? TR_RK_HATA : TR_RK_CUBUK_Y);
}

U0 TrKaydirmaCubuguCiz()
{
  I64 sx = tr_win_w - TR_KAY_W;
  I64 alan_h = tr_win_h - TR_UST_H - TR_ALT_H;
  if (alan_h < 8) return;
  GrRect(sx, TR_UST_H, TR_KAY_W, alan_h, TR_RK_ZEMIN);

  I64 top = tr_satir_say > 0 ? tr_satir_say : 1;
  I64 bas_h = alan_h;
  if (top > tr_gor_sat) {
    bas_h = alan_h * tr_gor_sat / top;
    if (bas_h < 14) bas_h = 14;
    if (bas_h > alan_h) bas_h = alan_h;
  }
  I64 max_k = tr_satir_say - tr_gor_sat;
  I64 bas_y = TR_UST_H;
  if (max_k > 0) bas_y = TR_UST_H + (alan_h - bas_h) * tr_kaydir / max_k;
  GrRect(sx + 1, bas_y, TR_KAY_W - 2, bas_h, tr_kay_surukle ? TR_RK_ODAK : TR_RK_CUBUK);
}

U0 TrCiz()
{
  GrRect(0, 0, tr_win_w, tr_win_h, TR_RK_ZEMIN);
  TrUstCubukCiz;

  I64 odak_t = (tr_odak >= 0 && tr_odak < tr_odak_tur.boy) ? tr_odak_tur.veri[tr_odak] : 0;
  I64 odak_r = (tr_odak >= 0 && tr_odak < tr_odak_ref.boy) ? tr_odak_ref.veri[tr_odak] : -1;

  I64 r;
  for (r = 0; r < tr_gor_sat; r++) {
    I64 sat = tr_kaydir + r;
    if (sat >= tr_satir_say) break;
    I64 y = TR_UST_H + r * TR_SAT_H;
    I64 sbay = tr_sat_bayrak.veri[sat];

    if (sbay & 1) {
      GrLine(TR_SOL_X, y + 4, tr_win_w - TR_KAY_W - 4, y + 4, TR_RK_SOLUK);
    }
    if (sbay & 2) {
      I64 bx = TR_SOL_X + tr_sat_girinti.veri[sat] * 8 + 2;
      GrLine(bx, y, bx, y + TR_SAT_H - 1, TR_RK_SOLUK);
    }
    if (tr_ara_sat == sat && tr_ara_boy > 0) {
      I64 ax = TR_SOL_X + tr_ara_sut * 8;
      I64 aw = TrUtf8Say(tr_ara_buf, tr_ara_boy) * 8;
      GrRect(ax, y, aw, 9, TR_RK_BUL);
    }

    I64 ilk = tr_sat_ilk.veri[sat];
    I64 say = tr_sat_say.veri[sat];
    I64 k;
    for (k = 0; k < say; k++) {
      I64 si = ilk + k;
      I64 x = TR_SOL_X + tr_sp_sutun.veri[si] * 8;
      I64 gen = tr_sp_gen.veri[si];
      I64 kay = tr_sp_kaynak.veri[si];
      I64 bay = tr_sp_bayrak.veri[si];
      I64 ref = tr_sp_ref.veri[si];
      I64 renk = tr_sp_renk.veri[si];

      I64 odakli = 0;
      if ((bay & 2) && odak_t == 1 && odak_r == ref) odakli = 1;
      else if ((bay & 4) && odak_t == 2 && odak_r == ref) odakli = 1;

      if (kay == 2) {
        // Canlı form denetimi
        GrRect(x, y, gen * 8, 9, odakli ? TR_RK_ODAK : TR_RK_CUBUK);
        TrFormGorunumHazirla(ref, gen, odakli);
        I64 frk = (tr_fm_dboy[ref] == 0 && !odakli && tr_fm_etiket_boy.veri[ref] > 0
                   && tr_fm_tur.veri[ref] != TR_FM_GONDER && tr_fm_tur.veri[ref] != TR_FM_DUGME)
                  ? 7 : TR_RK_CUBUK_Y;
        if (odakli) frk = TR_RK_ODAK_Y;
        GrPrint(x, y + 1, tr_ciz_buf, frk);
      } else {
        if (odakli) GrRect(x, y, gen * 8, 9, TR_RK_ODAK);
        U8 *src_p = (kay == 0) ? (tr_metin.veri + tr_sp_off.veri[si])
                               : (tr_yl_metin.veri + tr_sp_off.veri[si]);
        TrCizMetinHazirla(src_p, tr_sp_boy.veri[si], gen, 0);
        if (odakli) renk = TR_RK_ODAK_Y;
        GrPrint(x, y + 1, tr_ciz_buf, renk);
        if (bay & 1) {
          GrLine(x, y + 9, x + gen * 8 - 1, y + 9, renk);
        }
      }
    }
  }

  TrKaydirmaCubuguCiz;
  TrAltCubukCiz;
  GrFlip;
}

// ---- Sayfada metin arama (Ctrl+F / '/' ve F3)

U0 TrSayfadaAra(I64 bas_sat)
{
  if (tr_ara_boy <= 0 || tr_satir_say <= 0) {
    tr_ara_sat = -1;
    tr_ciz_gerek = 1;
    return;
  }
  if (bas_sat < 0) bas_sat = 0;
  I64 adim;
  for (adim = 0; adim < tr_satir_say; adim++) {
    I64 sat = (bas_sat + adim) % tr_satir_say;
    I64 ilk = tr_sat_ilk.veri[sat];
    I64 say = tr_sat_say.veri[sat];
    I64 k;
    for (k = 0; k < say; k++) {
      I64 si = ilk + k;
      I64 kay = tr_sp_kaynak.veri[si];
      if (kay == 2) goto ara_sp_son;
      U8 *p = (kay == 0) ? (tr_metin.veri + tr_sp_off.veri[si])
                         : (tr_yl_metin.veri + tr_sp_off.veri[si]);
      I64 pb = tr_sp_boy.veri[si];
      I64 bul = TrIcerirK(p, pb, tr_ara_buf, tr_ara_boy);
      if (bul >= 0) {
        tr_ara_sat = sat;
        tr_ara_sut = tr_sp_sutun.veri[si] + TrUtf8Say(p, bul);
        TrSatirGorunurYap(sat);
        TrDurumAyarla("Bulundu", 0);
        return;
      }
    ara_sp_son:
    }
  }
  tr_ara_sat = -1;
  TrDurumAyarla("Bulunamadı", 1);
}

// ---- Klavye işleyici

U0 TrTamponEkleUtf8(U8 *buf, I64 *boy, I64 kap, I64 ch)
{
  TrBuf tmp;
  TrBufAc(&tmp, 8);
  TrBufUtf8(&tmp, ch);
  if (tmp.boy > 0 && *boy + tmp.boy + 1 < kap) {
    MemCpy(buf + *boy, tmp.veri, tmp.boy);
    *boy = *boy + tmp.boy;
    buf[*boy] = 0;
  }
  TrBufKapat(&tmp);
}

U0 TrTamponSilUtf8(U8 *buf, I64 *boy)
{
  I64 n = *boy;
  if (n <= 0) return;
  n--;
  while (n > 0 && (buf[n] & 0xC0) == 0x80) n--;
  *boy = n;
  buf[n] = 0;
}

U0 TrOdakYurut(I64 yon)
{
  I64 n = tr_odak_tur.boy;
  if (n <= 0) return;
  if (tr_odak < 0) tr_odak = yon > 0 ? 0 : n - 1;
  else tr_odak = (tr_odak + yon + n) % n;
  TrSatirGorunurYap(tr_odak_sat.veri[tr_odak]);
  tr_ciz_gerek = 1;
}

Bool TrOdakMetinAlaniMi()
{
  if (tr_odak < 0 || tr_odak >= tr_odak_tur.boy) return FALSE;
  if (tr_odak_tur.veri[tr_odak] != 2) return FALSE;
  I64 fi = tr_odak_ref.veri[tr_odak];
  if (fi < 0 || fi >= tr_fm_say) return FALSE;
  I64 t = tr_fm_tur.veri[fi];
  return t == TR_FM_METIN || t == TR_FM_ARA || t == TR_FM_SIFRE || t == TR_FM_ALAN;
}

U0 TrTusIsle(I64 k)
{
  I64 raw   = k & TR_TUS_MASKE;
  I64 shift = (k & TR_MOD_SHIFT) != 0;
  I64 ctrl  = (k & TR_MOD_CTRL) != 0;
  I64 alt   = (k & TR_MOD_ALT) != 0;

  // Esc: kaydetme / yükleme iptali / çubuktan çıkış / tarayıcıyı kapat
  if (raw == 27) {
    if (tr_kip == TR_KIP_KAYDET) {
      TrIndirmeBosalt;
      TrDurumAyarla("Kaydetme iptal edildi", 0);
      return;
    }
    if (tr_istek_id >= 0) {
      TrIstekIptal;
      TrDurumAyarla("Yükleme iptal edildi", 0);
      return;
    }
    if (tr_kip == TR_KIP_ADRES || tr_kip == TR_KIP_ARA) {
      tr_kip = TR_KIP_SAYFA;
      tr_ciz_gerek = 1;
      return;
    }
    tr_cikis = 1;
    return;
  }

  // Kaydetme onayı (yalnız kullanıcı tuşuyla diske yazar)
  if (tr_kip == TR_KIP_KAYDET) {
    if (raw == 'e' || raw == 'E' || raw == '\n' || raw == '\r') {
      if (!IsDir("/Home")) MkDir("/Home");
      I64 yaz = FileWrite(tr_ind_yol, tr_ind_veri, tr_ind_boy);
      I64 bek = tr_ind_boy;
      U8 yol_k[256];
      StrCpy(yol_k, tr_ind_yol);
      TrIndirmeBosalt;
      if (yaz == bek) {
        TrBuf m;
        TrBufAc(&m, 128);
        TrBufYazi(&m, "Kaydedildi: ");
        TrBufYazi(&m, yol_k);
        TrDurumAyarla(m.veri, 0);
        TrBufKapat(&m);
      } else {
        TrDurumAyarla("Dosya kaydedilemedi", 1);
      }
    } else if (raw == 'h' || raw == 'H') {
      TrIndirmeBosalt;
      TrDurumAyarla("Kaydedilmedi", 0);
    }
    return;
  }

  // Evrensel kısayollar
  if ((ctrl && (raw == 'l' || raw == 'L')) || raw == 12 || raw == TR_TUS_F6) {
    tr_kip = TR_KIP_ADRES;
    tr_adres_hepsi = 1;
    tr_ciz_gerek = 1;
    return;
  }
  if (raw == TR_TUS_F5 || (ctrl && (raw == 'r' || raw == 'R')) || raw == 18) {
    tr_kip = TR_KIP_SAYFA;
    TrYenile;
    return;
  }
  if ((ctrl && (raw == 'f' || raw == 'F')) || raw == 6) {
    tr_kip = TR_KIP_ARA;
    tr_ara_boy = 0;
    tr_ara_buf[0] = 0;
    tr_ciz_gerek = 1;
    return;
  }
  if (raw == TR_TUS_F3) {
    if (tr_ara_boy > 0) TrSayfadaAra(tr_ara_sat >= 0 ? tr_ara_sat + 1 : tr_kaydir);
    return;
  }
  if ((ctrl && (raw == 'd' || raw == 'D')) || raw == 4) {
    TrYerImiEkle;
    return;
  }
  if (alt && raw == TR_TUS_SOL) {
    tr_kip = TR_KIP_SAYFA;
    TrGeriGit;
    return;
  }
  if (alt && raw == TR_TUS_SAG) {
    tr_kip = TR_KIP_SAYFA;
    TrIleriGit;
    return;
  }

  // Adres çubuğu düzenleme
  if (tr_kip == TR_KIP_ADRES) {
    if (raw == '\n' || raw == '\r') {
      tr_kip = TR_KIP_SAYFA;
      tr_adres_hepsi = 0;
      TrAdresCalistir(tr_adres_buf);
      tr_ciz_gerek = 1;
      return;
    }
    if (raw == 8) {
      if (tr_adres_hepsi) {
        tr_adres_boy = 0;
        tr_adres_buf[0] = 0;
        tr_adres_hepsi = 0;
      } else {
        TrTamponSilUtf8(tr_adres_buf, &tr_adres_boy);
      }
      tr_ciz_gerek = 1;
      return;
    }
    if (raw == TR_TUS_SOL || raw == TR_TUS_SAG || raw == TR_TUS_HOME || raw == TR_TUS_END) {
      tr_adres_hepsi = 0;
      tr_ciz_gerek = 1;
      return;
    }
    if (raw >= 32 && raw < 0x1F0000 && !ctrl && !alt) {
      if (tr_adres_hepsi) {
        tr_adres_boy = 0;
        tr_adres_buf[0] = 0;
        tr_adres_hepsi = 0;
      }
      TrTamponEkleUtf8(tr_adres_buf, &tr_adres_boy, 1020, raw);
      tr_ciz_gerek = 1;
    }
    return;
  }

  // Arama çubuğu düzenleme
  if (tr_kip == TR_KIP_ARA) {
    if (raw == '\n' || raw == '\r') {
      tr_kip = TR_KIP_SAYFA;
      TrSayfadaAra(tr_kaydir);
      return;
    }
    if (raw == 8) {
      TrTamponSilUtf8(tr_ara_buf, &tr_ara_boy);
      TrSayfadaAra(tr_kaydir);
      return;
    }
    if (raw >= 32 && raw < 0x1F0000 && !ctrl && !alt) {
      TrTamponEkleUtf8(tr_ara_buf, &tr_ara_boy, 124, raw);
      TrSayfadaAra(tr_kaydir);
    }
    return;
  }

  // Sayfa kipi: Tab / Shift+Tab
  if (raw == 9) {
    TrOdakYurut(shift ? -1 : 1);
    return;
  }

  // Odakta metin/arama/şifre/textarea alanı varsa yazı girişi
  if (TrOdakMetinAlaniMi) {
    I64 fi = tr_odak_ref.veri[tr_odak];
    if (raw == '\n' || raw == '\r') {
      TrFormEtkinlestir(fi);
      return;
    }
    if (raw == 8) {
      TrFormSil(fi);
      return;
    }
    if (raw >= 32 && raw < 0x1F0000 && !ctrl && !alt) {
      TrFormKarakterEkle(fi, raw);
      return;
    }
  }

  // Normal sayfa tuşları
  if (raw == '/' && !ctrl && !alt) {
    tr_kip = TR_KIP_ARA;
    tr_ara_boy = 0;
    tr_ara_buf[0] = 0;
    tr_ciz_gerek = 1;
    return;
  }
  if (raw == 8) {
    TrGeriGit;
    return;
  }
  if (raw == '\n' || raw == '\r' || (raw == ' ' && tr_odak >= 0 && tr_odak_tur.veri[tr_odak] == 2)) {
    if (tr_odak >= 0 && tr_odak < tr_odak_tur.boy) {
      if (tr_odak_tur.veri[tr_odak] == 1) {
        I64 bno = tr_odak_ref.veri[tr_odak];
        if (bno >= 0 && bno < tr_bag_off.boy) {
          U8 *hedef = TrKopyala(tr_havuz.veri + tr_bag_off.veri[bno]);
          TrAdreseGit(hedef, "", "", 1, 1, 0);
          Free(hedef);
        }
      } else if (tr_odak_tur.veri[tr_odak] == 2) {
        TrFormEtkinlestir(tr_odak_ref.veri[tr_odak]);
      }
    }
    return;
  }

  // Kaydırma tuşları
  I64 eski_k = tr_kaydir;
  if (raw == TR_TUS_YUKARI) tr_kaydir -= 1;
  else if (raw == TR_TUS_ASAGI) tr_kaydir += 1;
  else if (raw == TR_TUS_PGUP) tr_kaydir -= (tr_gor_sat > 2 ? tr_gor_sat - 2 : 1);
  else if (raw == TR_TUS_PGDN) tr_kaydir += (tr_gor_sat > 2 ? tr_gor_sat - 2 : 1);
  else if (raw == TR_TUS_HOME) tr_kaydir = 0;
  else if (raw == TR_TUS_END) tr_kaydir = tr_satir_say;
  TrKaydirSinirla;
  if (tr_kaydir != eski_k) tr_ciz_gerek = 1;
}

// ---- Fare işleyici

I64 TrParcaBul(I64 mx, I64 my)
{
  if (my < TR_UST_H || my >= tr_win_h - TR_ALT_H) return -1;
  if (mx < TR_SOL_X || mx >= tr_win_w - TR_KAY_W) return -1;
  I64 sat = tr_kaydir + (my - TR_UST_H) / TR_SAT_H;
  if (sat < 0 || sat >= tr_satir_say) return -1;
  I64 sut = (mx - TR_SOL_X) / 8;
  I64 ilk = tr_sat_ilk.veri[sat];
  I64 say = tr_sat_say.veri[sat];
  I64 k;
  for (k = 0; k < say; k++) {
    I64 si = ilk + k;
    I64 s0 = tr_sp_sutun.veri[si];
    if (sut >= s0 && sut < s0 + tr_sp_gen.veri[si]) return si;
  }
  return -1;
}

U0 TrKaydirmaFareyle(I64 my)
{
  I64 alan_h = tr_win_h - TR_UST_H - TR_ALT_H;
  I64 max_k = tr_satir_say - tr_gor_sat;
  if (alan_h <= 1 || max_k <= 0) return;
  I64 rel = my - TR_UST_H;
  if (rel < 0) rel = 0;
  if (rel > alan_h) rel = alan_h;
  I64 yeni = rel * max_k / alan_h;
  if (yeni != tr_kaydir) {
    tr_kaydir = yeni;
    TrKaydirSinirla;
    tr_ciz_gerek = 1;
  }
}

I64 TrOdakIndeksBul(I64 tur, I64 ref)
{
  I64 i;
  for (i = 0; i < tr_odak_tur.boy; i++) {
    if (tr_odak_tur.veri[i] == tur && tr_odak_ref.veri[i] == ref) return i;
  }
  return -1;
}

U0 TrFareIsle()
{
  I64 mx = MsX, my = MsY, btn = MsBtn;
  I64 sol = btn & 1;
  I64 basildi = sol && !(tr_once_btn & 1);
  tr_once_btn = btn;

  I64 tekerlek = MsWheel;
  if (tekerlek) {
    tr_kaydir += tekerlek * 3;
    TrKaydirSinirla;
    tr_ciz_gerek = 1;
  }

  if (tr_kay_surukle) {
    if (sol) {
      TrKaydirmaFareyle(my);
    } else {
      tr_kay_surukle = 0;
      tr_ciz_gerek = 1;
    }
    return;
  }

  if (basildi) {
    // Üst çubuk düğmeleri ve adres çubuğu
    if (my < TR_UST_H) {
      if (mx >= tr_b_geri_x0 && mx < tr_b_geri_x1) { tr_kip = TR_KIP_SAYFA; TrGeriGit; return; }
      if (mx >= tr_b_ileri_x0 && mx < tr_b_ileri_x1) { tr_kip = TR_KIP_SAYFA; TrIleriGit; return; }
      if (mx >= tr_b_yen_x0 && mx < tr_b_yen_x1) {
        tr_kip = TR_KIP_SAYFA;
        if (tr_istek_id >= 0) { TrIstekIptal; TrDurumAyarla("Yükleme iptal edildi", 0); }
        else TrYenile;
        return;
      }
      if (mx >= tr_b_ev_x0 && mx < tr_b_ev_x1) {
        tr_kip = TR_KIP_SAYFA;
        TrAdreseGit("about:start", "", "", 1, 1, 0);
        return;
      }
      if (mx >= tr_b_adr_x0 && mx < tr_b_adr_x1) {
        tr_kip = TR_KIP_ADRES;
        tr_adres_hepsi = 1;
        tr_ciz_gerek = 1;
        return;
      }
      return;
    }

    // Sağ kenar kaydırma çubuğu
    if (my >= TR_UST_H && my < tr_win_h - TR_ALT_H && mx >= tr_win_w - TR_KAY_W) {
      tr_kay_surukle = 1;
      TrKaydirmaFareyle(my);
      tr_ciz_gerek = 1;
      return;
    }

    // Sayfa içi tıklama
    tr_kip = TR_KIP_SAYFA;
    I64 si = TrParcaBul(mx, my);
    if (si >= 0) {
      I64 bay = tr_sp_bayrak.veri[si];
      I64 ref = tr_sp_ref.veri[si];
      if (bay & 2) {
        if (ref >= 0 && ref < tr_bag_off.boy) {
          U8 *hedef = TrKopyala(tr_havuz.veri + tr_bag_off.veri[ref]);
          TrAdreseGit(hedef, "", "", 1, 1, 0);
          Free(hedef);
        }
        return;
      }
      if (bay & 4) {
        tr_odak = TrOdakIndeksBul(2, ref);
        I64 ft = tr_fm_tur.veri[ref];
        if (ft == TR_FM_ONAY || ft == TR_FM_RADYO || ft == TR_FM_SEC
            || ft == TR_FM_GONDER || ft == TR_FM_DUGME) {
          TrFormEtkinlestir(ref);
        }
        tr_ciz_gerek = 1;
        return;
      }
    }
    tr_odak = -1;
    tr_ciz_gerek = 1;
    return;
  }

  // Bağlantı üstünde gezinme -> alt çubukta hedef adresi göster
  I64 yeni_bag = -1;
  I64 hsi = TrParcaBul(mx, my);
  if (hsi >= 0 && (tr_sp_bayrak.veri[hsi] & 2)) yeni_bag = tr_sp_ref.veri[hsi];
  if (yeni_bag != tr_fare_bag) {
    tr_fare_bag = yeni_bag;
    tr_ciz_gerek = 1;
  }
}
