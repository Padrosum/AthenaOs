// Akışkan metin yerleşim motoru (WinW/WinH değişince yeniden çalışır).

// Yerleşim çalışma durumu
I64 tr_yl_acik = 0;
I64 tr_yl_sut = 0;
I64 tr_yl_gir = 0;
I64 tr_yl_alinti = 0;
I64 tr_yl_bos = 1;
I64 tr_yl_pre = 0;
I64 tr_yl_son_otur = 0;
I64 tr_yl_son_oref = -1;

U0 TrYerlesimBosalt()
{
  TrBufKapat(&tr_yl_metin);
  TrI64Kapat(&tr_sat_ilk);
  TrI64Kapat(&tr_sat_say);
  TrI64Kapat(&tr_sat_bayrak);
  TrI64Kapat(&tr_sat_girinti);
  TrI64Kapat(&tr_sp_sutun);
  TrI64Kapat(&tr_sp_gen);
  TrI64Kapat(&tr_sp_kaynak);
  TrI64Kapat(&tr_sp_off);
  TrI64Kapat(&tr_sp_boy);
  TrI64Kapat(&tr_sp_renk);
  TrI64Kapat(&tr_sp_bayrak);
  TrI64Kapat(&tr_sp_ref);
  TrI64Kapat(&tr_odak_tur);
  TrI64Kapat(&tr_odak_ref);
  TrI64Kapat(&tr_odak_sat);
  tr_satir_say = 0;
}

U0 TrYerlesimHazirla()
{
  TrYerlesimBosalt;
  TrBufAc(&tr_yl_metin, 512);
  TrI64Ac(&tr_sat_ilk, 128);
  TrI64Ac(&tr_sat_say, 128);
  TrI64Ac(&tr_sat_bayrak, 128);
  TrI64Ac(&tr_sat_girinti, 128);
  TrI64Ac(&tr_sp_sutun, 256);
  TrI64Ac(&tr_sp_gen, 256);
  TrI64Ac(&tr_sp_kaynak, 256);
  TrI64Ac(&tr_sp_off, 256);
  TrI64Ac(&tr_sp_boy, 256);
  TrI64Ac(&tr_sp_renk, 256);
  TrI64Ac(&tr_sp_bayrak, 256);
  TrI64Ac(&tr_sp_ref, 256);
  TrI64Ac(&tr_odak_tur, 64);
  TrI64Ac(&tr_odak_ref, 64);
  TrI64Ac(&tr_odak_sat, 64);
  tr_yl_acik = 0;
  tr_yl_sut = 0;
  tr_yl_gir = 0;
  tr_yl_alinti = 0;
  tr_yl_bos = 1;
  tr_yl_pre = 0;
  tr_yl_son_otur = 0;
  tr_yl_son_oref = -1;
}

I64 TrStilRenk(I64 stil, I64 bag_no)
{
  if (bag_no >= 0) {
    if (bag_no < tr_bag_ziy.boy && tr_bag_ziy.veri[bag_no]) return TR_RK_BAG_ZIY;
    return TR_RK_BAG;
  }
  if (stil & TR_ST_BASLIK1) return TR_RK_BASLIK1;
  if (stil & TR_ST_BASLIK2) return TR_RK_BASLIK2;
  if (stil & (TR_ST_KOD | TR_ST_PRE)) return TR_RK_KOD;
  if (stil & TR_ST_RESIM) return TR_RK_SOLUK;
  if (stil & TR_ST_KALIN) return TR_RK_KALIN;
  if (stil & TR_ST_EGIK) return TR_RK_EGIK;
  if (stil & TR_ST_ALINTI) return TR_RK_SOLUK;
  return TR_RK_YAZI;
}

I64 TrAktifGirinti()
{
  I64 g = tr_yl_gir + tr_yl_alinti * 3;
  I64 ust = tr_sutun / 2;
  if (g > ust) g = ust;
  if (g < 0) g = 0;
  return g;
}

U0 TrYlSatirAc(I64 bayrak)
{
  if (tr_yl_alinti > 0) bayrak |= 2;
  if (tr_yl_pre) bayrak |= 4;
  I64 n = tr_sat_ilk.boy;
  I64 gir_v = tr_yl_alinti > 0 ? tr_yl_alinti * 3 - 2 : 0;
  if (n >= tr_sat_ilk.kap) {
    TrI64Ekle(&tr_sat_ilk, tr_sp_sutun.boy);
    TrI64Ekle(&tr_sat_say, 0);
    TrI64Ekle(&tr_sat_bayrak, bayrak);
    TrI64Ekle(&tr_sat_girinti, gir_v);
  } else {
    tr_sat_ilk.veri[n]     = tr_sp_sutun.boy; tr_sat_ilk.boy     = n + 1;
    tr_sat_say.veri[n]     = 0;               tr_sat_say.boy     = n + 1;
    tr_sat_bayrak.veri[n]  = bayrak;          tr_sat_bayrak.boy  = n + 1;
    tr_sat_girinti.veri[n] = gir_v;           tr_sat_girinti.boy = n + 1;
  }
  tr_satir_say = n + 1;
  tr_yl_acik = 1;
  tr_yl_sut = TrAktifGirinti;
}

U0 TrYlSatirBitir()
{
  tr_yl_acik = 0;
  tr_yl_sut = TrAktifGirinti;
}

U0 TrYlParagraf(I64 bos_ekle)
{
  if (tr_yl_acik) TrYlSatirBitir;
  if (bos_ekle && !tr_yl_bos && tr_satir_say > 0) {
    TrYlSatirAc(0);
    TrYlSatirBitir;
    tr_yl_bos = 1;
  }
}

U0 TrYlParcaEkle(I64 kaynak, I64 off, I64 boy, I64 gen, I64 renk, I64 bayrak, I64 ref)
{
  if (!tr_yl_acik) TrYlSatirAc(0);
  I64 sat = tr_satir_say - 1;
  I64 n = tr_sp_sutun.boy;
  if (n >= tr_sp_sutun.kap) {
    TrI64Ekle(&tr_sp_sutun, tr_yl_sut);
    TrI64Ekle(&tr_sp_gen, gen);
    TrI64Ekle(&tr_sp_kaynak, kaynak);
    TrI64Ekle(&tr_sp_off, off);
    TrI64Ekle(&tr_sp_boy, boy);
    TrI64Ekle(&tr_sp_renk, renk);
    TrI64Ekle(&tr_sp_bayrak, bayrak);
    TrI64Ekle(&tr_sp_ref, ref);
  } else {
    tr_sp_sutun.veri[n]  = tr_yl_sut; tr_sp_sutun.boy  = n + 1;
    tr_sp_gen.veri[n]    = gen;       tr_sp_gen.boy    = n + 1;
    tr_sp_kaynak.veri[n] = kaynak;    tr_sp_kaynak.boy = n + 1;
    tr_sp_off.veri[n]    = off;       tr_sp_off.boy    = n + 1;
    tr_sp_boy.veri[n]    = boy;       tr_sp_boy.boy    = n + 1;
    tr_sp_renk.veri[n]   = renk;      tr_sp_renk.boy   = n + 1;
    tr_sp_bayrak.veri[n] = bayrak;    tr_sp_bayrak.boy = n + 1;
    tr_sp_ref.veri[n]    = ref;       tr_sp_ref.boy    = n + 1;
  }
  tr_sat_say.veri[sat] = tr_sat_say.veri[sat] + 1;
  tr_yl_sut += gen;
  tr_yl_bos = 0;

  // Odaklanabilir öğe kaydı (aynı bağlantının devam parçaları tek sayılır).
  I64 otur = 0;
  if (bayrak & 2) otur = 1;
  else if (bayrak & 4) otur = 2;
  if (otur > 0) {
    if (otur != tr_yl_son_otur || ref != tr_yl_son_oref) {
      I64 on = tr_odak_tur.boy;
      if (on >= tr_odak_tur.kap) {
        TrI64Ekle(&tr_odak_tur, otur);
        TrI64Ekle(&tr_odak_ref, ref);
        TrI64Ekle(&tr_odak_sat, sat);
      } else {
        tr_odak_tur.veri[on] = otur; tr_odak_tur.boy = on + 1;
        tr_odak_ref.veri[on] = ref;  tr_odak_ref.boy = on + 1;
        tr_odak_sat.veri[on] = sat;  tr_odak_sat.boy = on + 1;
      }
      tr_yl_son_otur = otur;
      tr_yl_son_oref = ref;
    }
  } else {
    tr_yl_son_otur = 0;
    tr_yl_son_oref = -1;
  }
}

// Form denetiminin ekranda kaplayacağı sütun genişliği.
I64 TrFormGenislik(I64 fi)
{
  I64 avail = tr_sutun - TrAktifGirinti;
  if (avail < 6) avail = 6;
  I64 tur = tr_fm_tur.veri[fi];
  if (tur == TR_FM_ONAY || tur == TR_FM_RADYO) return 3;
  if (tur == TR_FM_GONDER || tur == TR_FM_DUGME) {
    I64 eb = tr_fm_etiket_boy.veri[fi];
    I64 eo = tr_fm_etiket_off.veri[fi];
    I64 g = TrUtf8Say(tr_havuz.veri + eo, eb) + 4;
    if (g < 6) g = 6;
    if (g > avail) g = avail;
    return g;
  }
  if (tur == TR_FM_SEC) {
    I64 ilk = tr_fm_sec_ilk.veri[fi];
    I64 say = tr_fm_sec_say.veri[fi];
    I64 en = 6, k;
    for (k = 0; k < say; k++) {
      I64 g = TrUtf8Say(tr_havuz.veri + tr_opt_txt_off.veri[ilk + k],
                        tr_opt_txt_boy.veri[ilk + k]);
      if (g > en) en = g;
    }
    en += 4;
    if (en > 24) en = 24;
    if (en > avail) en = avail;
    return en;
  }
  I64 w = 22;
  if (w > avail) w = avail;
  return w;
}

// Form denetimini satıra yerleştirir.
U0 TrYlFormEkle(I64 fi)
{
  I64 g = TrFormGenislik(fi);
  I64 gir = TrAktifGirinti;
  if (tr_yl_acik && tr_yl_sut > gir && tr_yl_sut + g > tr_sutun) TrYlSatirBitir;
  if (tr_yl_acik && tr_yl_sut > gir && tr_yl_sut + 1 + g <= tr_sutun) {
    // Önceki öğeyle yapışmaması için ince boşluk
    I64 b_off = tr_yl_metin.boy;
    TrBufBayt(&tr_yl_metin, ' ');
    TrYlParcaEkle(1, b_off, 1, 1, TR_RK_YAZI, 0, -1);
  }
  TrYlParcaEkle(2, 0, 0, g, TR_RK_YAZI, 4, fi);
}

// Akışkan metni satır genişliğine sararak tek geçişte parçalara böler.
U0 TrYlMetinSar(I64 off, I64 boy, I64 stil, I64 bag_no)
{
  U8 *s = tr_metin.veri + off;
  I64 renk = TrStilRenk(stil, bag_no);
  I64 bayrak = 0;
  if (bag_no >= 0) bayrak |= 3; // altı çizili + bağlantı
  if (stil & (TR_ST_KOD | TR_ST_PRE)) bayrak |= 8;
  I64 gir = TrAktifGirinti;

  // <pre> kipinde boşluk ve satır sonları korunur.
  if (tr_yl_pre || (stil & TR_ST_PRE)) {
    I64 p = 0;
    while (p < boy) {
      if (s[p] == '\n') {
        if (!tr_yl_acik) TrYlSatirAc(0);
        TrYlSatirBitir;
        p++;
        goto pre_devam;
      }
      if (!tr_yl_acik) TrYlSatirAc(0);
      I64 kalan = tr_sutun - tr_yl_sut;
      if (kalan <= 0) {
        TrYlSatirBitir;
        TrYlSatirAc(0);
        kalan = tr_sutun - tr_yl_sut;
        if (kalan < 1) kalan = 1;
      }
      I64 bas = p, sut = 0;
      while (p < boy && s[p] != '\n' && sut < kalan) {
        U8 ch = s[p];
        if (ch < 0x80) p++;
        else if ((ch & 0xE0) == 0xC0) p += 2;
        else if ((ch & 0xF0) == 0xE0) p += 3;
        else p += 4;
        if (p > boy) p = boy;
        sut++;
      }
      if (p > bas) TrYlParcaEkle(0, off + bas, p - bas, sut, renk, bayrak, bag_no);
      if (p < boy && s[p] != '\n') TrYlSatirBitir;
    pre_devam:
    }
    return;
  }

  // Normal akışkan sarma: aynı satıra sığan sözcükleri tek parçada birleştirir.
  I64 p = 0;
  I64 parca_bas = -1, parca_son = 0, parca_gen = 0;
  while (p < boy) {
    // Satır başında baştaki boşlukları atla.
    if (!tr_yl_acik || tr_yl_sut == gir) {
      if (parca_bas < 0) {
        while (p < boy && s[p] == ' ') p++;
        if (p >= boy) break;
      }
    }

    // Bir sözcük + önündeki boşluğu ölç (UTF-8 adımı satır içi).
    I64 bos_bas = p;
    I64 bos_say = 0;
    while (p < boy && s[p] == ' ') {
      p++;
      bos_say++;
    }
    I64 soz_bas = p;
    I64 soz_sut = 0;
    while (p < boy) {
      U8 ch = s[p];
      if (ch == ' ') break;
      if (ch < 0x80) p++;
      else if ((ch & 0xE0) == 0xC0) p += 2;
      else if ((ch & 0xF0) == 0xE0) p += 3;
      else p += 4;
      if (p > boy) p = boy;
      soz_sut++;
    }
    I64 soz_son = p;
    I64 ek_gen = bos_say + soz_sut;

    if (tr_yl_sut + parca_gen + ek_gen <= tr_sutun) {
      if (parca_bas < 0) parca_bas = bos_bas;
      parca_son = soz_son;
      parca_gen += ek_gen;
      goto sar_devam;
    }

    // Mevcut satırdaki birikmiş parçayı yaz ve yeni satıra geç.
    if (parca_bas >= 0) {
      TrYlParcaEkle(0, off + parca_bas, parca_son - parca_bas, parca_gen, renk, bayrak, bag_no);
      parca_bas = -1;
      parca_gen = 0;
    }
    if (tr_yl_acik && tr_yl_sut > gir) TrYlSatirBitir;

    // Yeni satırda baştaki boşluğu alma; yalnız sözcüğü koy.
    I64 avail = tr_sutun - gir;
    if (avail < 1) avail = 1;
    if (soz_sut == 0) goto sar_devam;
    if (soz_sut <= avail) {
      parca_bas = soz_bas;
      parca_son = soz_son;
      parca_gen = soz_sut;
    } else {
      // Satırdan uzun tek sözcüğü karakter sınırında böl.
      I64 q = soz_bas;
      while (q < soz_son) {
        I64 qb = q, qg = 0;
        while (q < soz_son && qg < avail) {
          U8 ch = s[q];
          if (ch < 0x80) q++;
          else if ((ch & 0xE0) == 0xC0) q += 2;
          else if ((ch & 0xF0) == 0xE0) q += 3;
          else q += 4;
          if (q > soz_son) q = soz_son;
          qg++;
        }
        TrYlParcaEkle(0, off + qb, q - qb, qg, renk, bayrak, bag_no);
        if (q < soz_son) TrYlSatirBitir;
      }
    }
  sar_devam:
  }
  if (parca_bas >= 0) {
    TrYlParcaEkle(0, off + parca_bas, parca_son - parca_bas, parca_gen, renk, bayrak, bag_no);
  }
}

// Tablo satırının tek satıra sığıp sığmadığını kontrol eder; bitiş IR dizinini döner.
I64 TrTabloSatiriIncele(I64 bas, I64 *tek_satir_out)
{
  I64 n = tr_ir_tur.boy;
  I64 i = bas + 1;
  I64 ic_tablo = 0;
  I64 hucre_say = 0;
  I64 top_gen = 0;
  I64 blok_var = 0;

  while (i < n) {
    I64 t = tr_ir_tur.veri[i];
    if (t == TR_IR_TABLO_BAS) {
      ic_tablo++;
      blok_var = 1;
    } else if (t == TR_IR_TABLO_SON) {
      if (ic_tablo == 0) break;
      ic_tablo--;
    } else if (ic_tablo == 0) {
      if (t == TR_IR_TR_SON || t == TR_IR_TR_BAS) break;
      if (t == TR_IR_TD_BAS) {
        hucre_say++;
      } else if (t == TR_IR_METIN) {
        I64 mo = tr_ir_a.veri[i];
        I64 mb = tr_ir_b.veri[i];
        top_gen += TrUtf8Say(tr_metin.veri + mo, mb);
      } else if (t == TR_IR_FORM) {
        top_gen += TrFormGenislik(tr_ir_a.veri[i]) + 1;
      } else if (t == TR_IR_BR || t == TR_IR_HR || t == TR_IR_LI
                 || t == TR_IR_PRE_BAS || t == TR_IR_BASLIK) {
        blok_var = 1;
      }
    }
    i++;
  }
  I64 avail = tr_sutun - TrAktifGirinti;
  I64 ayir = hucre_say > 1 ? (hucre_say - 1) * 2 : 0;
  *tek_satir_out = (hucre_say > 0 && !blok_var && (top_gen + ayir) <= avail) ? 1 : 0;
  return i;
}

// Çapa satırını kaydeder.
U0 TrCapaKaydet(I64 off, I64 boy)
{
  TrI64Ekle(&tr_capa_off, off);
  TrI64Ekle(&tr_capa_boy, boy);
  I64 sat = tr_satir_say > 0 ? (tr_yl_acik ? tr_satir_say - 1 : tr_satir_say) : 0;
  TrI64Ekle(&tr_capa_sat, sat);
}

// IR dizisinden mevcut pencere genişliğine (`tr_sutun`) göre yerleşimi kurar.
U0 TrYerlestir()
{
  TrYerlesimHazirla;
  // Çapalar her yerleşimde yeniden hesaplanır.
  tr_capa_off.boy = 0;
  tr_capa_boy.boy = 0;
  tr_capa_sat.boy = 0;

  I64 n = tr_ir_tur.boy;
  I64 i = 0;
  I64 tek_satir_tr = 0;
  I64 tr_son_idx = -1;
  I64 hucre_no = 0;

  while (i < n) {
    // Tek satırlık tablo satırı bitti mi?
    if (tek_satir_tr && i >= tr_son_idx) {
      tek_satir_tr = 0;
      tr_son_idx = -1;
      TrYlParagraf(0);
    }

    I64 t = tr_ir_tur.veri[i];
    I64 a = tr_ir_a.veri[i];
    I64 b = tr_ir_b.veri[i];
    I64 c = tr_ir_c.veri[i];

    switch (t) {
      case 1: { // TR_IR_METIN
        I64 stil = c & 0xFFFF;
        I64 bag_no = (c >> 16) - 1;
        TrYlMetinSar(a, b, stil, bag_no);
        break;
      }
      case 2: // TR_IR_PARAGRAF
        if (!tek_satir_tr) {
          tr_yl_gir = 0;
          TrYlParagraf(a);
        }
        break;
      case 3: // TR_IR_BR
        if (!tr_yl_acik) TrYlSatirAc(0);
        TrYlSatirBitir;
        tr_yl_bos = 0;
        break;
      case 4: // TR_IR_HR
        tr_yl_gir = 0;
        TrYlParagraf(0);
        TrYlSatirAc(1); // bit 0 = yatay çizgi
        TrYlSatirBitir;
        tr_yl_bos = 0;
        break;
      case 5: // TR_IR_BASLIK
        tr_yl_gir = 0;
        break;
      case 6: // TR_IR_LI
        TrYlParagraf(0);
        tr_yl_gir = a;
        if (b >= 0 && c > 0) {
          I64 gercek_gir = TrAktifGirinti;
          I64 is_gen = TrUtf8Say(tr_metin.veri + b, c);
          TrYlSatirAc(0);
          tr_yl_sut = gercek_gir - is_gen;
          if (tr_yl_sut < 0) tr_yl_sut = 0;
          TrYlParcaEkle(0, b, c, is_gen, TR_RK_SOLUK, 0, -1);
          if (tr_yl_sut < gercek_gir) tr_yl_sut = gercek_gir;
        }
        break;
      case 7: // TR_IR_ALINTI
        tr_yl_alinti = a;
        break;
      case 8: // TR_IR_PRE_BAS
        TrYlParagraf(1);
        tr_yl_pre = 1;
        break;
      case 9: // TR_IR_PRE_SON
        tr_yl_pre = 0;
        TrYlParagraf(1);
        break;
      case 10: // TR_IR_TABLO_BAS
      case 11: // TR_IR_TABLO_SON
        tek_satir_tr = 0;
        TrYlParagraf(0);
        break;
      case 12: { // TR_IR_TR_BAS
        TrYlParagraf(0);
        I64 sigar = 0;
        I64 son = TrTabloSatiriIncele(i, &sigar);
        tek_satir_tr = sigar;
        tr_son_idx = son;
        hucre_no = 0;
        break;
      }
      case 13: // TR_IR_TR_SON
        tek_satir_tr = 0;
        tr_son_idx = -1;
        TrYlParagraf(0);
        break;
      case 14: // TR_IR_TD_BAS
        if (tek_satir_tr) {
          if (hucre_no > 0) {
            I64 ao = tr_yl_metin.boy;
            TrBufEkle(&tr_yl_metin, "  ", 2);
            TrYlParcaEkle(1, ao, 2, 2, TR_RK_YAZI, 0, -1);
          }
          hucre_no++;
        } else {
          TrYlParagraf(0);
        }
        break;
      case 15: // TR_IR_TD_SON
        if (!tek_satir_tr) TrYlParagraf(0);
        break;
      case 16: // TR_IR_CAPA
        TrCapaKaydet(a, b);
        break;
      case 17: // TR_IR_FORM
        TrYlFormEkle(a);
        break;
    }
    i++;
  }
  if (tr_yl_acik) TrYlSatirBitir;
  // Kaydırma sınırını yeni satır sayısına göre düzelt.
  I64 max_kay = tr_satir_say - tr_gor_sat;
  if (max_kay < 0) max_kay = 0;
  if (tr_kaydir > max_kay) tr_kaydir = max_kay;
  if (tr_kaydir < 0) tr_kaydir = 0;
}
