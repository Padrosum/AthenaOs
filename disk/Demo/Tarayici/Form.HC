// Form etkileşimi, yer imleri, başlangıç sayfası, geçmiş ve sayfa önbelleği.

// ---- Ziyaret edilen adresler

Bool TrZiyaretEdildiMi(U8 *u)
{
  if (!u || !u[0]) return FALSE;
  I64 i;
  for (i = 0; i < tr_ziy_say; i++) {
    if (tr_ziy_url[i] && TrEsit(tr_ziy_url[i], u)) return TRUE;
  }
  return FALSE;
}

U0 TrZiyaretEkle(U8 *u)
{
  if (!u || !u[0]) return;
  if (TrZiyaretEdildiMi(u)) return;
  if (tr_ziy_url[tr_ziy_yaz]) Free(tr_ziy_url[tr_ziy_yaz]);
  tr_ziy_url[tr_ziy_yaz] = TrKopyala(u);
  tr_ziy_yaz = (tr_ziy_yaz + 1) % TR_MAX_ZIYARET;
  if (tr_ziy_say < TR_MAX_ZIYARET) tr_ziy_say++;
}

// ---- Durum mesajı yardımcısı

U0 TrDurumAyarla(U8 *s, I64 hata)
{
  I64 n = TrUzun(s);
  if (n > 250) n = 250;
  if (n > 0) MemCpy(tr_durum_msj, s, n);
  tr_durum_msj[n] = 0;
  tr_durum_hata = hata;
  tr_ciz_gerek = 1;
}

// ---- Form metin düzenleme ve gönderme

U0 TrFormKarakterEkle(I64 fi, I64 ch)
{
  if (fi < 0 || fi >= tr_fm_say) return;
  I64 tur = tr_fm_tur.veri[fi];
  if (tur != TR_FM_METIN && tur != TR_FM_ARA && tur != TR_FM_SIFRE && tur != TR_FM_ALAN)
    return;
  if (tr_fm_kapali.veri[fi]) return;
  if (tr_fm_dboy[fi] >= 512) return;

  TrBuf tmp;
  TrBufAc(&tmp, 8);
  TrBufUtf8(&tmp, ch);
  if (tmp.boy > 0) {
    I64 gerek = tr_fm_dboy[fi] + tmp.boy + 1;
    if (gerek > tr_fm_dkap[fi]) {
      I64 yk = tr_fm_dkap[fi] * 2;
      if (yk < gerek) yk = gerek + 32;
      U8 *yb = MAlloc(yk);
      if (tr_fm_dboy[fi] > 0) MemCpy(yb, tr_fm_deger[fi], tr_fm_dboy[fi]);
      Free(tr_fm_deger[fi]);
      tr_fm_deger[fi] = yb;
      tr_fm_dkap[fi] = yk;
    }
    MemCpy(tr_fm_deger[fi] + tr_fm_dboy[fi], tmp.veri, tmp.boy);
    tr_fm_dboy[fi] += tmp.boy;
    tr_fm_deger[fi][tr_fm_dboy[fi]] = 0;
    tr_ciz_gerek = 1;
  }
  TrBufKapat(&tmp);
}

U0 TrFormSil(I64 fi)
{
  if (fi < 0 || fi >= tr_fm_say) return;
  I64 n = tr_fm_dboy[fi];
  if (n <= 0) return;
  // UTF-8 devam baytlarını birlikte sil.
  n--;
  while (n > 0 && (tr_fm_deger[fi][n] & 0xC0) == 0x80) n--;
  tr_fm_dboy[fi] = n;
  tr_fm_deger[fi][n] = 0;
  tr_ciz_gerek = 1;
}

// İleri bildirimler
U0 TrAdreseGit(U8 *url, U8 *post, U8 *ct, I64 gecmise, I64 onb_kullan, I64 hedef_kay);

U0 TrFormGonder(I64 frm, I64 tetik_fi)
{
  if (frm < 0 || frm >= tr_frm_eylem_off.boy) return;
  I64 eo = tr_frm_eylem_off.veri[frm];
  I64 eb = tr_frm_eylem_boy.veri[frm];
  I64 yontem = tr_frm_yontem.veri[frm];

  // Hedef URL'yi çöz
  U8 *hedef = NULL;
  if (eb > 0) {
    hedef = UrlJoin(tr_taban_url, tr_havuz.veri + eo);
  } else {
    // Boş action -> mevcut sayfanın #çapa hariç adresi
    I64 ulen = TrUzun(tr_url);
    I64 k = 0;
    while (k < ulen && tr_url[k] != '#') k++;
    hedef = TrKopyalaN(tr_url, k);
  }
  if (!hedef || !hedef[0]) {
    if (hedef) Free(hedef);
    TrDurumAyarla("Geçersiz form adresi", 1);
    return;
  }

  // urlencoded veri oluştur
  TrBuf veri;
  TrBufAc(&veri, 128);
  I64 i, ilk = 1;
  for (i = 0; i < tr_fm_say; i++) {
    if (tr_fm_form.veri[i] != frm) goto fm_son;
    if (tr_fm_kapali.veri[i]) goto fm_son;
    I64 ao = tr_fm_ad_off.veri[i];
    I64 ab = tr_fm_ad_boy.veri[i];
    if (ab <= 0) goto fm_son;
    I64 tur = tr_fm_tur.veri[i];
    if (tur == TR_FM_DUGME) goto fm_son;
    if (tur == TR_FM_GONDER && i != tetik_fi) goto fm_son;
    if ((tur == TR_FM_ONAY || tur == TR_FM_RADYO) && !tr_fm_secili.veri[i]) goto fm_son;

    U8 *val = tr_fm_deger[i];
    if ((tur == TR_FM_ONAY || tur == TR_FM_RADYO) && (!val || !val[0])) {
      val = "on";
    } else if (tur == TR_FM_SEC) {
      I64 ssay = tr_fm_sec_say.veri[i];
      if (ssay <= 0) goto fm_son;
      I64 sec = tr_fm_secili.veri[i];
      if (sec < 0 || sec >= ssay) sec = 0;
      I64 oi = tr_fm_sec_ilk.veri[i] + sec;
      val = tr_havuz.veri + tr_opt_val_off.veri[oi];
    }

    U8 *ek = UrlEnc(tr_havuz.veri + ao);
    U8 *ev = UrlEnc(val ? val : "");
    if (!ilk) TrBufBayt(&veri, '&');
    ilk = 0;
    TrBufYazi(&veri, ek);
    TrBufBayt(&veri, '=');
    TrBufYazi(&veri, ev);
    Free(ek);
    Free(ev);
  fm_son:
  }

  if (yontem == 1) {
    // POST
    TrAdreseGit(hedef, veri.veri, "application/x-www-form-urlencoded", 1, 0, 0);
  } else {
    // GET: varsa eski ?sorgu ve #çapa temizlenir
    I64 hlen = TrUzun(hedef);
    I64 q = 0;
    while (q < hlen && hedef[q] != '?' && hedef[q] != '#') q++;
    TrBuf tam;
    TrBufAc(&tam, q + veri.boy + 4);
    TrBufEkle(&tam, hedef, q);
    if (veri.boy > 0) {
      TrBufBayt(&tam, '?');
      TrBufEkle(&tam, veri.veri, veri.boy);
    }
    TrAdreseGit(tam.veri, "", "", 1, 0, 0);
    TrBufKapat(&tam);
  }
  TrBufKapat(&veri);
  Free(hedef);
}

U0 TrFormEtkinlestir(I64 fi)
{
  if (fi < 0 || fi >= tr_fm_say) return;
  if (tr_fm_kapali.veri[fi]) return;
  I64 tur = tr_fm_tur.veri[fi];
  if (tur == TR_FM_ONAY) {
    tr_fm_secili.veri[fi] = !tr_fm_secili.veri[fi];
    tr_ciz_gerek = 1;
  } else if (tur == TR_FM_RADYO) {
    I64 frm = tr_fm_form.veri[fi];
    U8 *ad = tr_havuz.veri + tr_fm_ad_off.veri[fi];
    I64 i;
    for (i = 0; i < tr_fm_say; i++) {
      if (tr_fm_tur.veri[i] == TR_FM_RADYO && tr_fm_form.veri[i] == frm
          && TrEsit(tr_havuz.veri + tr_fm_ad_off.veri[i], ad)) {
        tr_fm_secili.veri[i] = 0;
      }
    }
    tr_fm_secili.veri[fi] = 1;
    tr_ciz_gerek = 1;
  } else if (tur == TR_FM_SEC) {
    I64 say = tr_fm_sec_say.veri[fi];
    if (say > 0) {
      tr_fm_secili.veri[fi] = (tr_fm_secili.veri[fi] + 1) % say;
      tr_ciz_gerek = 1;
    }
  } else if (tur == TR_FM_GONDER) {
    TrFormGonder(tr_fm_form.veri[fi], fi);
  } else if (tur == TR_FM_METIN || tur == TR_FM_ARA || tur == TR_FM_SIFRE || tur == TR_FM_ALAN) {
    TrFormGonder(tr_fm_form.veri[fi], -1);
  }
}

// ---- Yer imleri (/Home/Yerimleri.txt)

U0 TrHtmlKacis(TrBuf *b, U8 *s, I64 n)
{
  I64 i;
  for (i = 0; i < n; i++) {
    U8 c = s[i];
    if (c == '&') TrBufYazi(b, "&amp;");
    else if (c == '<') TrBufYazi(b, "&lt;");
    else if (c == '>') TrBufYazi(b, "&gt;");
    else if (c == '"') TrBufYazi(b, "&quot;");
    else if (c >= 0x20 && c != 0x7F) TrBufBayt(b, c);
  }
}

U0 TrYerImiEkle()
{
  if (!TrBaslarK(tr_url, "http://") && !TrBaslarK(tr_url, "https://")) {
    TrDurumAyarla("Bu sayfa yer imlerine eklenemez", 1);
    return;
  }
  if (!IsDir("/Home")) MkDir("/Home");
  U8 *yol = "/Home/Yerimleri.txt";
  U8 *eski = FileRead(yol);
  I64 eboy = eski ? FileSize(yol) : 0;
  if (eboy < 0) eboy = 0;

  // Zaten var mı?
  I64 ulen = TrUzun(tr_url);
  if (eski && eboy > 0) {
    I64 p = 0;
    while (p < eboy) {
      I64 sat = p;
      while (p < eboy && eski[p] != '\n') p++;
      I64 tab = sat;
      while (tab < p && eski[tab] != '\t') tab++;
      if (tab - sat == ulen && TrEsitN(eski + sat, ulen, tr_url)) {
        Free(eski);
        TrDurumAyarla("Yer imi zaten kayıtlı", 0);
        return;
      }
      if (p < eboy) p++;
    }
  }

  TrBuf yeni;
  TrBufAc(&yeni, eboy + ulen + 160);
  if (eski && eboy > 0) {
    TrBufEkle(&yeni, eski, eboy);
    if (eski[eboy - 1] != '\n') TrBufBayt(&yeni, '\n');
  }
  if (eski) Free(eski);

  TrBufEkle(&yeni, tr_url, ulen);
  TrBufBayt(&yeni, '\t');
  U8 *bas = tr_baslik[0] ? tr_baslik : tr_url;
  I64 i, bl = TrUzun(bas);
  for (i = 0; i < bl; i++) {
    U8 c = bas[i];
    if (c < 0x20 || c == 0x7F || c == '\t') c = ' ';
    TrBufBayt(&yeni, c);
  }
  TrBufBayt(&yeni, '\n');

  I64 yaz = FileWrite(yol, yeni.veri, yeni.boy);
  I64 bek = yeni.boy;
  TrBufKapat(&yeni);
  if (yaz == bek) TrDurumAyarla("Yer imi eklendi", 0);
  else TrDurumAyarla("Yer imi kaydedilemedi", 1);
}

// ---- Başlangıç sayfası (ağ kullanmadan)

U0 TrBaslangicYukle(I64 gecmise)
{
  StrCpy(tr_url, "about:start");
  StrCpy(tr_adres_buf, "");
  tr_adres_boy = 0;
  tr_durum_kodu = 200;
  tr_odak = -1;
  tr_ara_sat = -1;

  TrBuf html;
  TrBufAc(&html, 2048);
  TrBufYazi(&html, "<html><head><title>KatharsisOS Tarayıcı</title></head><body>");
  TrBufYazi(&html, "<h1>KatharsisOS Tarayıcı</h1>");
  TrBufYazi(&html, "<form action=\"https://html.duckduckgo.com/html/\" method=\"get\">");
  TrBufYazi(&html, "Ara: <input type=\"search\" name=\"q\" placeholder=\"DuckDuckGo\"> ");
  TrBufYazi(&html, "<input type=\"submit\" value=\"Ara\"></form><hr>");
  TrBufYazi(&html, "<h2>Bağlantılar</h2><ul>");
  TrBufYazi(&html, "<li><a href=\"https://tr.wikipedia.org\">https://tr.wikipedia.org</a></li>");
  TrBufYazi(&html, "<li><a href=\"https://en.wikipedia.org/wiki/TempleOS\">https://en.wikipedia.org/wiki/TempleOS</a></li>");
  TrBufYazi(&html, "<li><a href=\"https://templeos.org\">https://templeos.org</a></li>");
  TrBufYazi(&html, "<li><a href=\"https://github.com/Padrosum/holyp\">https://github.com/Padrosum/holyp</a></li>");
  TrBufYazi(&html, "<li><a href=\"https://html.duckduckgo.com/html/\">https://html.duckduckgo.com/html/</a></li>");
  TrBufYazi(&html, "<li><a href=\"http://example.com\">http://example.com</a></li>");
  TrBufYazi(&html, "</ul>");

  // Yer imlerini /Home/Yerimleri.txt dosyasından oku
  U8 *yi = FileRead("/Home/Yerimleri.txt");
  I64 yboy = yi ? FileSize("/Home/Yerimleri.txt") : 0;
  if (yi && yboy > 0) {
    TrBufYazi(&html, "<h2>Yer İmleri</h2><ul>");
    I64 p = 0;
    while (p < yboy) {
      I64 sat = p;
      while (p < yboy && yi[p] != '\n') p++;
      I64 son = p;
      if (son > sat && yi[son - 1] == '\r') son--;
      if (p < yboy) p++;
      I64 tab = sat;
      while (tab < son && yi[tab] != '\t') tab++;
      I64 ulen = tab - sat;
      if (ulen > 0 && (TrBaslarK(yi + sat, "http://") || TrBaslarK(yi + sat, "https://"))) {
        TrBufYazi(&html, "<li><a href=\"");
        TrHtmlKacis(&html, yi + sat, ulen);
        TrBufYazi(&html, "\">");
        if (tab + 1 < son) TrHtmlKacis(&html, yi + tab + 1, son - tab - 1);
        else TrHtmlKacis(&html, yi + sat, ulen);
        TrBufYazi(&html, "</a></li>");
      }
    }
    TrBufYazi(&html, "</ul>");
  }
  if (yi) Free(yi);
  TrBufYazi(&html, "</body></html>");

  TrHtmlAyristir(html.veri, html.boy);
  TrBufKapat(&html);
  tr_kaydir = 0;
  TrYerlestir;
  WinTitle("KatharsisOS Tarayıcı");
  if (gecmise) {
    // Geçmişe ekle (önceki sayfanın kaydırma konumu TrAdreseGit'te kaydedildi)
    I64 k;
    for (k = tr_gec_yer + 1; k < tr_gec_say; k++) {
      if (tr_gec_url[k]) Free(tr_gec_url[k]);
      tr_gec_url[k] = NULL;
    }
    tr_gec_say = tr_gec_yer + 1;
    if (tr_gec_say >= TR_MAX_GECMIS) {
      Free(tr_gec_url[0]);
      for (k = 1; k < tr_gec_say; k++) {
        tr_gec_url[k - 1] = tr_gec_url[k];
        tr_gec_kay[k - 1] = tr_gec_kay[k];
      }
      tr_gec_say--;
    }
    tr_gec_url[tr_gec_say] = TrKopyala("about:start");
    tr_gec_kay[tr_gec_say] = 0;
    tr_gec_yer = tr_gec_say;
    tr_gec_say++;
  }
  TrDurumAyarla("Hazır", 0);
}

// ---- Sayfa önbelleği ve geçmiş

U0 TrOnbellekSil(I64 idx)
{
  if (idx < 0 || idx >= tr_onb_say) return;
  if (tr_onb_url[idx]) Free(tr_onb_url[idx]);
  if (tr_onb_govde[idx]) Free(tr_onb_govde[idx]);
  tr_onb_top_bayt -= tr_onb_boy[idx];
  I64 k;
  for (k = idx + 1; k < tr_onb_say; k++) {
    tr_onb_url[k - 1] = tr_onb_url[k];
    tr_onb_govde[k - 1] = tr_onb_govde[k];
    tr_onb_boy[k - 1] = tr_onb_boy[k];
    tr_onb_html[k - 1] = tr_onb_html[k];
    tr_onb_kod[k - 1] = tr_onb_kod[k];
  }
  tr_onb_say--;
  tr_onb_url[tr_onb_say] = NULL;
  tr_onb_govde[tr_onb_say] = NULL;
  tr_onb_boy[tr_onb_say] = 0;
}

I64 TrOnbellekBul(U8 *u)
{
  I64 i;
  for (i = 0; i < tr_onb_say; i++) {
    if (tr_onb_url[i] && TrEsit(tr_onb_url[i], u)) return i;
  }
  return -1;
}

U0 TrOnbellekEkle(U8 *u, U8 *govde, I64 boy, I64 html_mi, I64 kod)
{
  if (!u || !u[0] || !govde || boy <= 0 || boy > TR_MAX_ONB_BAYT) return;
  I64 var = TrOnbellekBul(u);
  if (var >= 0) TrOnbellekSil(var);
  while (tr_onb_say >= TR_MAX_ONBELLEK || (tr_onb_say > 0 && tr_onb_top_bayt + boy > TR_MAX_ONB_BAYT)) {
    TrOnbellekSil(0);
  }
  tr_onb_url[tr_onb_say] = TrKopyala(u);
  tr_onb_govde[tr_onb_say] = TrKopyalaN(govde, boy);
  tr_onb_boy[tr_onb_say] = boy;
  tr_onb_html[tr_onb_say] = html_mi;
  tr_onb_kod[tr_onb_say] = kod;
  tr_onb_top_bayt += boy;
  tr_onb_say++;
}

U0 TrGecmisEkle(U8 *u)
{
  I64 k;
  for (k = tr_gec_yer + 1; k < tr_gec_say; k++) {
    if (tr_gec_url[k]) Free(tr_gec_url[k]);
    tr_gec_url[k] = NULL;
  }
  tr_gec_say = tr_gec_yer + 1;
  if (tr_gec_say >= TR_MAX_GECMIS) {
    Free(tr_gec_url[0]);
    for (k = 1; k < tr_gec_say; k++) {
      tr_gec_url[k - 1] = tr_gec_url[k];
      tr_gec_kay[k - 1] = tr_gec_kay[k];
    }
    tr_gec_say--;
  }
  tr_gec_url[tr_gec_say] = TrKopyala(u);
  tr_gec_kay[tr_gec_say] = tr_kaydir;
  tr_gec_yer = tr_gec_say;
  tr_gec_say++;
}

U0 TrCapaGit(U8 *capa)
{
  if (!capa || !capa[0]) return;
  I64 clen = TrUzun(capa);
  I64 i;
  for (i = 0; i < tr_capa_off.boy; i++) {
    if (tr_capa_boy.veri[i] == clen
        && TrEsitKN(tr_havuz.veri + tr_capa_off.veri[i], clen, capa)) {
      tr_kaydir = tr_capa_sat.veri[i];
      I64 max_k = tr_satir_say - tr_gor_sat;
      if (max_k < 0) max_k = 0;
      if (tr_kaydir > max_k) tr_kaydir = max_k;
      tr_ciz_gerek = 1;
      return;
    }
  }
}

// Uzun menülü sayfalar asıl içerikten başlar; menüler yukarıda kalır.
U0 TrIcerigeGit()
{
  TrCapaGit("main");
  TrCapaGit("mw-content-text"); // Vikipedi: dil listesini de geç
  if (tr_kaydir < tr_gor_sat / 2) tr_kaydir = 0;
}

U0 TrSayfaGoster(U8 *u, U8 *govde, I64 boy, I64 html_mi, I64 kod,
                 U8 *capa, I64 hedef_kay, I64 gecmise)
{
  I64 ulen = TrUzun(u);
  if (ulen > 1020) ulen = 1020;
  MemCpy(tr_url, u, ulen);
  tr_url[ulen] = 0;
  MemCpy(tr_adres_buf, u, ulen);
  tr_adres_buf[ulen] = 0;
  tr_adres_boy = ulen;

  tr_durum_kodu = kod;
  tr_odak = -1;
  tr_ara_sat = -1;
  tr_fare_bag = -1;
  TrZiyaretEkle(tr_url);

  if (html_mi) TrHtmlAyristir(govde, boy);
  else TrDuzMetinYukle(govde, boy);

  tr_kaydir = hedef_kay;
  TrYerlestir;
  if (capa && capa[0]) TrCapaGit(capa);
  else if (html_mi && !hedef_kay && gecmise) TrIcerigeGit;

  if (tr_baslik[0]) WinTitle(tr_baslik);
  else WinTitle(tr_url);

  if (gecmise) TrGecmisEkle(tr_url);

  if (kod >= 400) {
    TrBuf m;
    TrBufAc(&m, 48);
    TrBufYazi(&m, "HTTP ");
    TrBufSayi(&m, kod);
    TrDurumAyarla(m.veri, 1);
    TrBufKapat(&m);
  } else {
    TrDurumAyarla("Tamam", 0);
  }
  tr_ciz_gerek = 1;
}

U0 TrIstekIptal()
{
  if (tr_istek_id >= 0) {
    HttpClose(tr_istek_id);
    tr_istek_id = -1;
    tr_son_bayt = -1;
  }
}

U0 TrIndirmeBosalt()
{
  if (tr_ind_veri) Free(tr_ind_veri);
  tr_ind_veri = NULL;
  tr_ind_boy = 0;
  tr_ind_yol[0] = 0;
  if (tr_kip == TR_KIP_KAYDET) tr_kip = TR_KIP_SAYFA;
}

// URL'den #çapa kısmını ayırır.
U0 TrUrlAyir(U8 *tam, U8 *taban, I64 t_kap, U8 *capa, I64 c_kap)
{
  I64 n = TrUzun(tam);
  I64 h = 0;
  while (h < n && tam[h] != '#') h++;
  I64 tn = h < t_kap - 1 ? h : t_kap - 1;
  if (tn > 0) MemCpy(taban, tam, tn);
  taban[tn] = 0;
  if (h < n && tam[h] == '#') {
    I64 cn = n - h - 1;
    if (cn > c_kap - 1) cn = c_kap - 1;
    if (cn > 0) MemCpy(capa, tam + h + 1, cn);
    capa[cn] = 0;
  } else {
    capa[0] = 0;
  }
}

// Gezinme başlatır (ağdan veya önbellekten; engellemez).
U0 TrAdreseGit(U8 *url, U8 *post, U8 *ct, I64 gecmise, I64 onb_kullan, I64 hedef_kay)
{
  if (!url || !url[0]) return;
  TrIndirmeBosalt;
  if (TrEsit(url, "about:start")) {
    if (gecmise && tr_gec_yer >= 0 && tr_gec_yer < tr_gec_say)
      tr_gec_kay[tr_gec_yer] = tr_kaydir;
    TrIstekIptal;
    TrBaslangicYukle(gecmise);
    return;
  }
  // Yalnız #çapa bağlantısı
  if (url[0] == '#') {
    TrCapaGit(url + 1);
    return;
  }
  if (!TrBaslarK(url, "http://") && !TrBaslarK(url, "https://")) {
    TrDurumAyarla("Yalnız http:// ve https:// desteklenir", 1);
    return;
  }

  U8 saf[1024];
  U8 capa[128];
  TrUrlAyir(url, saf, 1024, capa, 128);

  // Aynı sayfada yalnız #çapa değiştiyse yeniden yükleme.
  U8 mevc_saf[1024];
  U8 mevc_capa[128];
  TrUrlAyir(tr_url, mevc_saf, 1024, mevc_capa, 128);
  if (onb_kullan && (!post || !post[0]) && capa[0] && TrEsit(saf, mevc_saf)) {
    TrCapaGit(capa);
    return;
  }

  // Geçerli sayfanın kaydırma konumunu sakla (yalnız yeni gezintide).
  if (gecmise && tr_gec_yer >= 0 && tr_gec_yer < tr_gec_say)
    tr_gec_kay[tr_gec_yer] = tr_kaydir;

  // Önbellekte varsa ağa çıkmadan aç.
  if (onb_kullan && (!post || !post[0])) {
    I64 oi = TrOnbellekBul(saf);
    if (oi >= 0) {
      TrIstekIptal;
      TrSayfaGoster(saf, tr_onb_govde[oi], tr_onb_boy[oi],
                    tr_onb_html[oi], tr_onb_kod[oi], capa, hedef_kay, gecmise);
      return;
    }
  }

  TrIstekIptal;
  I64 id = HttpOpen(saf, post ? post : "", ct ? ct : "");
  if (id < 0) {
    TrDurumAyarla("Çok fazla açık bağlantı", 1);
    return;
  }
  tr_istek_id = id;
  tr_son_bayt = -1;
  StrCpy(tr_istek_url, saf);
  StrCpy(tr_hedef_capa, capa);
  tr_hedef_kaydir = hedef_kay;
  tr_gecmise_ekle = gecmise;
  TrDurumAyarla("Yükleniyor...", 0);
}

U0 TrGeriGit()
{
  if (tr_gec_yer <= 0) return;
  tr_gec_kay[tr_gec_yer] = tr_kaydir;
  tr_gec_yer--;
  TrAdreseGit(tr_gec_url[tr_gec_yer], "", "", 0, 1, tr_gec_kay[tr_gec_yer]);
}

U0 TrIleriGit()
{
  if (tr_gec_yer + 1 >= tr_gec_say) return;
  tr_gec_kay[tr_gec_yer] = tr_kaydir;
  tr_gec_yer++;
  TrAdreseGit(tr_gec_url[tr_gec_yer], "", "", 0, 1, tr_gec_kay[tr_gec_yer]);
}

U0 TrYenile()
{
  if (!tr_url[0]) return;
  if (TrEsit(tr_url, "about:start")) {
    TrBaslangicYukle(0);
    return;
  }
  TrAdreseGit(tr_url, "", "", 0, 0, tr_kaydir);
}

// Adres çubuğuna yazılanı yorumlar: boşluk varsa veya nokta yoksa DuckDuckGo'da arar.
U0 TrAdresCalistir(U8 *girdi)
{
  if (!girdi) return;
  I64 n = TrUzun(girdi);
  I64 b = 0;
  while (b < n && girdi[b] == ' ') b++;
  while (n > b && girdi[n - 1] == ' ') n--;
  if (n <= b) return;

  U8 *s = TrKopyalaN(girdi + b, n - b);
  I64 sl = n - b;
  if (TrEsit(s, "about:start")) {
    TrAdreseGit(s, "", "", 1, 1, 0);
    Free(s);
    return;
  }
  if (TrBaslarK(s, "http://") || TrBaslarK(s, "https://")) {
    TrAdreseGit(s, "", "", 1, 1, 0);
    Free(s);
    return;
  }
  I64 bosluk = 0, nokta = 0, i;
  for (i = 0; i < sl; i++) {
    if (s[i] == ' ' || s[i] == '\t') bosluk = 1;
    if (s[i] == '.') nokta = 1;
  }
  if (bosluk || !nokta) {
    U8 *enc = UrlEnc(s);
    TrBuf u;
    TrBufAc(&u, TrUzun(enc) + 48);
    TrBufYazi(&u, "https://html.duckduckgo.com/html/?q=");
    TrBufYazi(&u, enc);
    Free(enc);
    TrAdreseGit(u.veri, "", "", 1, 1, 0);
    TrBufKapat(&u);
  } else {
    TrBuf u;
    TrBufAc(&u, sl + 16);
    TrBufYazi(&u, "https://");
    TrBufEkle(&u, s, sl);
    TrAdreseGit(u.veri, "", "", 1, 1, 0);
    TrBufKapat(&u);
  }
  Free(s);
}

// İkili dosya için /Home/<dosyaadi> yolu üretir.
U0 TrIndirmeYoluYap(U8 *url)
{
  I64 n = TrUzun(url);
  I64 son = n;
  I64 i;
  for (i = 0; i < n; i++) {
    if (url[i] == '?' || url[i] == '#') { son = i; break; }
  }
  I64 bas = son;
  while (bas > 0 && url[bas - 1] != '/') bas--;
  TrBuf y;
  TrBufAc(&y, 64);
  TrBufYazi(&y, "/Home/");
  I64 ek = 0;
  for (i = bas; i < son && ek < 48; i++) {
    U8 c = url[i];
    if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z')
        || (c >= '0' && c <= '9') || c == '.' || c == '-' || c == '_') {
      TrBufBayt(&y, c);
      ek++;
    }
  }
  if (ek == 0) TrBufYazi(&y, "indirilen.bin");
  StrCpy(tr_ind_yol, y.veri);
  TrBufKapat(&y);
}

// Her karede çağrılır: etkin HTTP isteğini yoklar (hiç engellemez).
U0 TrAgYokla()
{
  if (tr_istek_id < 0) return;
  I64 st = HttpState(tr_istek_id);
  if (st == 0) {
    I64 got = HttpGot(tr_istek_id);
    if (got != tr_son_bayt) {
      tr_son_bayt = got;
      TrBuf m;
      TrBufAc(&m, 64);
      TrBufYazi(&m, "Yükleniyor: ");
      TrBufSayi(&m, got);
      TrBufYazi(&m, " bayt... (Esc: iptal)");
      TrDurumAyarla(m.veri, 0);
      TrBufKapat(&m);
    }
    return;
  }
  I64 id = tr_istek_id;
  tr_istek_id = -1;
  tr_son_bayt = -1;

  if (st < 0) {
    U8 *err = HttpErr(id);
    HttpClose(id);
    if (err && err[0]) TrDurumAyarla(err, 1);
    else TrDurumAyarla("Ağ hatası", 1);
    if (err) Free(err);
    return;
  }

  I64 kod = HttpStatus(id);
  U8 *son_url = HttpUrl(id);
  U8 *ct = HttpHead(id, "content-type");
  U8 *govde = HttpBody(id);
  I64 blen = HttpLen(id);
  HttpClose(id);

  U8 *hedef_u = (son_url && son_url[0]) ? son_url : tr_istek_url;
  U8 saf_u[1024];
  U8 yon_capa[128];
  TrUrlAyir(hedef_u, saf_u, 1024, yon_capa, 128);
  U8 *kullan_capa = tr_hedef_capa[0] ? tr_hedef_capa : yon_capa;

  // İçerik türünü sınıflandır: HTML, düz metin veya indirilebilir ikili.
  I64 ct_n = TrUzun(ct);
  I64 html_mi = 0, metin_mi = 0;
  if (ct_n == 0 || TrIcerirK(ct, ct_n, "html", 4) >= 0 || TrIcerirK(ct, ct_n, "xhtml", 5) >= 0) {
    html_mi = 1;
  } else if (TrBaslarK(ct, "text/") || TrIcerirK(ct, ct_n, "json", 4) >= 0
             || TrIcerirK(ct, ct_n, "xml", 3) >= 0 || TrIcerirK(ct, ct_n, "javascript", 10) >= 0) {
    metin_mi = 1;
  }

  if (html_mi || metin_mi) {
    TrOnbellekEkle(saf_u, govde, blen, html_mi, kod);
    TrSayfaGoster(saf_u, govde, blen, html_mi, kod,
                  kullan_capa, tr_hedef_kaydir, tr_gecmise_ekle);
    if (govde) Free(govde);
  } else {
    // İkili içerik: kullanıcı onaylamadan diske yazılmaz.
    TrIndirmeBosalt;
    tr_ind_veri = govde;
    tr_ind_boy = blen;
    TrIndirmeYoluYap(hedef_u);
    tr_kip = TR_KIP_KAYDET;
    TrBuf m;
    TrBufAc(&m, 160);
    TrBufYazi(&m, "Kaydet ");
    TrBufYazi(&m, tr_ind_yol);
    TrBufYazi(&m, " (");
    TrBufSayi(&m, blen);
    TrBufYazi(&m, " bayt)? [E]vet/[H]ayır");
    TrDurumAyarla(m.veri, 0);
    TrBufKapat(&m);
  }

  if (son_url) Free(son_url);
  if (ct) Free(ct);
}

// Çıkışta tüm ayrılmış belleği temizler.
U0 TrTumBellekBosalt()
{
  I64 i;
  TrIstekIptal;
  TrIndirmeBosalt;
  TrBelgeBosalt;
  TrYerlesimBosalt;
  for (i = 0; i < tr_gec_say; i++) {
    if (tr_gec_url[i]) Free(tr_gec_url[i]);
    tr_gec_url[i] = NULL;
  }
  tr_gec_say = 0;
  tr_gec_yer = -1;
  while (tr_onb_say > 0) TrOnbellekSil(0);
  for (i = 0; i < TR_MAX_ZIYARET; i++) {
    if (tr_ziy_url[i]) Free(tr_ziy_url[i]);
    tr_ziy_url[i] = NULL;
  }
  tr_ziy_say = 0;
  tr_ziy_yaz = 0;
}
