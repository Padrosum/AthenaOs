use tarayici_dene::*;

#[test]
fn baslangic_sayfasi_ve_web_komutu() {
    // 1) Başlangıç sayfası: başlık, arama alanı ve zorunlu bağlantılar
    let mut env = MockEnv::default();
    env.push_wait(2);
    env.push_key(KEY_ESC);
    let r = run_browser(env, "").unwrap();
    let f = r.env.last_frame().expect("kare çizilmedi");
    assert_eq!(f.title, "KatharsisOS Tarayıcı");
    let txt = f.all_text();
    for want in [
        "KatharsisOS Tarayıcı",
        "https://tr.wikipedia.org",
        "https://en.wikipedia.org/wiki/TempleOS",
        "https://templeos.org",
        "https://github.com/Padrosum/holyp",
        "https://html.duckduckgo.com/html/",
        "http://example.com",
    ] {
        assert!(txt.contains(want), "başlangıç sayfasında eksik: {want}\n{txt}");
    }
    assert_eq!(r.env.requests.len(), 0, "başlangıç sayfası ağa çıkmamalı");
    assert_eq!(r.env.open_http_count(), 0);

    // 2) Adam.HC Web; ve tırnaklı URL kaçışı
    let env2 = MockEnv::default();
    let r2 = run_adam(
        env2,
        r#"Web; Web("https://example.com/a\"b\\c$d");"#,
    )
    .unwrap();
    assert_eq!(r2.env.win_opens.len(), 2);
    assert_eq!(r2.env.win_opens[0].0, "U8 *TrIlkUrl = \"\";\n#include \"/Demo/Tarayici.HC\"\nWinClose;");
    // Üretilen kaynak güvenle derlenebilmeli ve tırnak dışarı taşmamalı.
    let src2 = &r2.env.win_opens[1].0;
    assert!(src2.contains(r#"a\"b\\c$$d"#), "kaçış bozuk: {src2}");
    // Gerçek HolyP ayrıştırıcısından geçmeli (söz dizimi kırılmamalı).
    let parsed = holyp::parse_source(
        &src2.replace("#include \"/Demo/Tarayici.HC\"\nWinClose;", ""),
        "<web-test>",
    );
    assert!(parsed.is_ok(), "Web() geçersiz HolyP üretti: {parsed:?}");
}

#[test]
fn html_ayristirma_ve_yerlesim() {
    let html = r#"<!DOCTYPE html>
<html>
<head>
  <title>Deneme &amp; Başlık &#x2605;</title>
  <style>.gizli { color: red; } body { font: 12px; }</style>
  <script>alert("ASLA_GORUNMEZ"); var x = 1 < 2;</script>
</head>
<body>
  <!-- YORUM_GORUNMEZ -->
  <noscript>NOSCRIPT_GORUNMEZ</noscript>
  <template>TEMPLATE_GORUNMEZ</template>
  <svg><text>SVG_GORUNMEZ</text></svg>
  <div hidden>GIZLI_OZ_GORUNMEZ</div>
  <p style="color:red; display : none;">DISPLAY_NONE_GORUNMEZ</p>
  <h1>Ana Başlık</h1>
  <p>Normal <b>Kalın</b> <i>Eğik</i> <code>kod()</code> &lt;etiket&gt; &#65;&#x42; &ccedil;&ouml;&uuml;.</p>
  <p><![CDATA[CDATA_ICERIK <tag>]]></p>
  <blockquote>Alıntı satırı</blockquote>
  <ul><li>Bir</li><ul><li>İç madde</li></ul></ul>
  <ol><li>İlk</li><li>İkinci</li></ol>
  <dl><dt>Terim</dt><dd>Açıklama</dd></dl>
  <pre>satir1
  satir2</pre>
  <hr>
  <p><img src="a.png" alt="Logo resmi"></p>
  <table>
    <tr><td>A1</td><td>B1</td></tr>
    <tr><td>Çok uzun birinci tablo hücresi kesinlikle tek satıra sığmayacak kadar geniştir</td><td>İkinci hücre alta inmeli</td></tr>
  </table>
  <p><a href="http://example.com/iki">İkinci Sayfa</a> <a href="javascript:alert(1)">Kötü</a></p>
</body>
</html>"#;

    let mut env = MockEnv::default();
    env.add_page("http://example.com/", FakeResp::html(html));
    env.add_page("http://example.com/iki", FakeResp::html("<html><body>Gidildi</body></html>"));
    env.push_wait(3);
    // İlk bağlantıya Tab + Enter ile git, sonra geri dönüp ziyaret rengini kontrol et.
    env.push_key(KEY_TAB);
    env.push_key(KEY_ENTER);
    env.push_wait(3);
    env.push_key(KEY_BS);
    env.push_wait(3);
    env.push_key(KEY_ESC);

    let r = run_browser(env, r#"U8 *TrIlkUrl = "http://example.com/";"#).unwrap();
    // İlk sayfa karesini bul (başlık yüklendikten sonraki ilk kare).
    let f1 = r
        .env
        .flips
        .iter()
        .find(|f| f.title.contains("Deneme & Başlık"))
        .expect("ilk sayfa çizilmedi");
    let t1 = f1.all_text();

    for gizli in [
        "ASLA_GORUNMEZ",
        "YORUM_GORUNMEZ",
        "NOSCRIPT_GORUNMEZ",
        "TEMPLATE_GORUNMEZ",
        "SVG_GORUNMEZ",
        "GIZLI_OZ_GORUNMEZ",
        "DISPLAY_NONE_GORUNMEZ",
    ] {
        assert!(!t1.contains(gizli), "gizli metin ekrana çıktı: {gizli}");
    }
    for gorunur in [
        "Ana Başlık",
        "Kalın",
        "Eğik",
        "kod()",
        "<etiket>",
        "AB",
        "çöü",
        "CDATA_ICERIK",
        "Alıntı satırı",
        "* ",
        "- ",
        "1. ",
        "2. ",
        "Terim",
        "Açıklama",
        "satir1",
        "  satir2",
        "[resim: Logo resmi]",
        "A1",
        "B1",
        "İkinci Sayfa",
    ] {
        assert!(t1.contains(gorunur), "beklenen metin eksik: {gorunur}\n{t1}");
    }

    // Renkler: h1=18, b=19, i=2, code=3, link=20 (tema renkleri 16-22)
    assert_eq!(f1.find_text("Ana Başlık").unwrap().color, 18);
    assert_eq!(f1.find_text("Kalın").unwrap().color, 19);
    assert_eq!(f1.find_text("Eğik").unwrap().color, 2);
    assert_eq!(f1.find_text("kod()").unwrap().color, 3);
    assert_eq!(f1.find_text("İkinci Sayfa").unwrap().color, 20);

    // Tablo 1. satır tek satırda (A1 ve B1 aynı y'de, arada 2 boşluk = 16px)
    let a1 = f1.find_text("A1").unwrap();
    let b1 = f1.find_text("B1").unwrap();
    assert_eq!(a1.y, b1.y, "sığan tablo satırı tek satırda olmalı");
    assert_eq!(b1.x - (a1.x + 16), 16, "hücreler arası 2 boşluk olmalı");

    // Tablo 2. satır alt alta
    let c2 = f1.find_text("İkinci hücre").unwrap();
    let c1 = f1.find_text("Çok uzun").unwrap();
    assert!(c2.y > c1.y, "sığmayan tablo hücreleri alt alta olmalı");

    // Geri döndükten sonra ziyaret edilen bağlantı mor (5) olmalı
    let flast = r.env.last_frame().unwrap();
    assert_eq!(flast.find_text("İkinci Sayfa").unwrap().color, 5);
}

#[test]
fn bozuk_html_ve_rastgele_baytlar() {
    // 1) Çapraz/kapanmamış etiketler, devasa öznitelik, 500 kat derin iç içe div
    let mut bozuk = String::new();
    for _ in 0..500 {
        bozuk.push_str("<div><span>");
    }
    bozuk.push_str("<b><i>çapraz</b></i>");
    bozuk.push_str("<a href=\"");
    for _ in 0..5000 {
        bozuk.push('x');
    }
    bozuk.push_str("\" title=tirnaksiz attr_bos>DerinMetin</a>");
    bozuk.push_str("<table<tr><td>H1<td>H2<tr><td>H3");
    bozuk.push_str("<!-- kapanmamis yorum");

    let mut env = MockEnv::default();
    env.add_page("http://bozuk.test/", FakeResp::html(bozuk));
    // 2) Tamamen rastgele baytlar (0x00..0xFF)
    let mut rnd = Vec::with_capacity(4096);
    let mut x = 0x1234_5678u32;
    for _ in 0..4096 {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        rnd.push((x >> 24) as u8);
    }
    env.add_page("http://bozuk.test/rnd", FakeResp::html(rnd));

    env.push_wait(3);
    env.push_key(CTRL | 'l' as u32);
    env.push_text("http://bozuk.test/rnd");
    env.push_key(KEY_ENTER);
    env.push_wait(3);
    env.push_key(KEY_ESC);

    let r = run_browser(env, r#"U8 *TrIlkUrl = "http://bozuk.test/";"#).unwrap();
    let f1 = r.env.flips.iter().find(|f| f.all_text().contains("DerinMetin"));
    assert!(f1.is_some(), "derin bozuk HTML'den metin çıkarılamadı");
    assert_eq!(r.env.requests.len(), 2);
}

#[test]
fn bicim_dizgisi_ve_dolar_guvenligi() {
    let html = r#"<html><head><title>%s%n$FG,4$Baslik</title></head>
<body><p>Tehlike: %s%n%d%p $FG,4$kırmızı$FG$ $LK,"x"$ %x</p></body></html>"#;

    let mut env = MockEnv::default();
    env.add_page("http://sec.test/", FakeResp::html(html));
    env.push_wait(3);
    env.push_key(KEY_ESC);

    let r = run_browser(env, r#"U8 *TrIlkUrl = "http://sec.test/";"#).unwrap();
    let f = r.env.last_frame().unwrap();
    let txt = f.all_text();
    assert!(txt.contains("%s%n%d%p"), "biçim dizgisi aynen görünmeli: {txt}");
    assert!(txt.contains("$FG,4$"), "dolar dizisi aynen görünmeli: {txt}");
    assert!(f.title.contains("%s%n$FG,4$"), "başlık aynen korunmalı: {}", f.title);
    assert!(r.stdout.is_empty(), "sayfa metni konsola yazdırılmamalı");
}

#[test]
fn formlar_get_post_ddg_ve_vikipedi() {
    // 1) POST formu: text, password, hidden, checkbox, radio, select, textarea, submit
    let form_html = r#"<html><body>
<form action="/gonder" method="post">
  <input type="text" name="kullanici" value="ali">
  <input type="password" name="sifre" value="">
  <input type="hidden" name="gizli" value="42">
  <input type="checkbox" name="onay" value="evet">
  <input type="radio" name="secim" value="a" checked>
  <input type="radio" name="secim" value="b">
  <select name="dil"><option value="tr">Türkçe</option><option value="en">İngilizce</option></select>
  <textarea name="not">mer</textarea>
  <input type="submit" name="btn" value="Tamam">
</form>
</body></html>"#;

    let mut env = MockEnv::default();
    env.add_page("http://form.test/", FakeResp::html(form_html));
    env.add_page("http://form.test/gonder", FakeResp::html("<html><body>Gonderildi</body></html>"));
    // DuckDuckGo GET formu + Vikipedi GET arama formu
    env.add_page(
        "https://tr.wikipedia.org/",
        FakeResp::html(
            r#"<form action="/w/index.php" method="get"><input type="hidden" name="title" value="Ozel:Ara"><input type="search" name="search"><button type="submit">Ara</button></form>"#,
        ),
    );
    env.add_page(
        "https://tr.wikipedia.org/w/index.php?title=Ozel%3AAra&search=TempleOS",
        FakeResp::html("<html><body><h1>TempleOS Sonuc</h1></body></html>"),
    );

    env.push_wait(3);
    // Odak 0: text("ali") -> ekle "1"
    env.push_key(KEY_TAB);
    env.push_text("1");
    // Odak 1: password -> yaz "pw" (ekranda ** görünmeli)
    env.push_key(KEY_TAB);
    env.push_text("pw");
    // Odak 2: checkbox -> işaretle (Space)
    env.push_key(KEY_TAB);
    env.push_key(' ' as u32);
    // Odak 3: radio a (atla), Odak 4: radio b -> seç
    env.push_key(KEY_TAB);
    env.push_key(KEY_TAB);
    env.push_key(' ' as u32);
    // Odak 5: select -> sonraki seçenek ("en")
    env.push_key(KEY_TAB);
    env.push_key(' ' as u32);
    // Odak 6: textarea -> ekle "haba"
    env.push_key(KEY_TAB);
    env.push_text("haba");
    // Odak 7: submit -> Enter
    env.push_key(KEY_TAB);
    env.push_key(KEY_ENTER);
    env.push_wait(3);

    // Şimdi Vikipedi'ye git ve GET araması yap
    env.push_key(KEY_F6);
    env.push_text("https://tr.wikipedia.org/");
    env.push_key(KEY_ENTER);
    env.push_wait(3);
    env.push_key(KEY_TAB);
    env.push_text("TempleOS");
    env.push_key(KEY_ENTER);
    env.push_wait(3);
    env.push_key(KEY_ESC);

    let r = run_browser(env, r#"U8 *TrIlkUrl = "http://form.test/";"#).unwrap();
    // Şifre alanında "pw" değil "**" görünmeli
    let pw_frame = r.env.flips.iter().find(|f| f.all_text().contains("[**"));
    assert!(pw_frame.is_some(), "şifre alanı yıldızla maskelenmedi");
    assert!(
        !r.env.flips.iter().any(|f| f.all_text().contains("[pw")),
        "şifre açık metin olarak çizildi"
    );

    // POST gövdesini doğrula
    let post_req = r
        .env
        .requests
        .iter()
        .find(|q| q.url == "http://form.test/gonder")
        .expect("POST isteği gönderilmedi");
    assert_eq!(post_req.content_type, "application/x-www-form-urlencoded");
    assert_eq!(
        post_req.body,
        "kullanici=ali1&sifre=pw&gizli=42&onay=evet&secim=b&dil=en&not=merhaba&btn=Tamam"
    );

    // Vikipedi GET araması
    let last = r.env.last_frame().unwrap();
    assert!(last.all_text().contains("TempleOS Sonuc"));
}

#[test]
fn adres_cubugu_arama_ve_sayfa_ici_arama() {
    let mut env = MockEnv::default();
    env.add_page(
        "https://html.duckduckgo.com/html/?q=rust+temple",
        FakeResp::html("<html><body><p>Birinci satir</p><p>Aranan hedef kelime burada</p><p>Son satir hedef</p></body></html>"),
    );

    env.push_wait(2);
    // Ctrl+L + boşluklu sorgu -> DuckDuckGo araması
    env.push_key(CTRL | 'l' as u32);
    env.push_text("rust temple");
    env.push_key(KEY_ENTER);
    env.push_wait(3);
    // Sayfa içi arama: '/' + "hedef" + Enter + F3
    env.push_key('/' as u32);
    env.push_text("hedef");
    env.push_key(KEY_ENTER);
    env.push_wait(2);
    env.push_key(KEY_F3);
    env.push_wait(2);
    env.push_key(KEY_ESC);

    let r = run_browser(env, "").unwrap();
    assert!(
        r.env
            .requests
            .iter()
            .any(|q| q.url == "https://html.duckduckgo.com/html/?q=rust+temple"),
        "DuckDuckGo araması yapılmadı: {:?}",
        r.env.requests
    );
    let last = r.env.last_frame().unwrap();
    assert!(last.all_text().contains("Bulundu"));
}

#[test]
fn gecmis_kaydirma_koruma_yonlendirme_ve_capa() {
    let mut long_p1 = String::from("<html><body><h1>Sayfa Bir</h1>");
    for i in 0..80 {
        long_p1.push_str(&format!("<p id=\"s{i}\">Satir {i} icerik</p>"));
    }
    long_p1.push_str("<p><a href=\"/yonlen\">Git</a></p></body></html>");

    let mut env = MockEnv::default();
    env.add_page("http://hist.test/p1", FakeResp::html(long_p1));
    env.add_page("http://hist.test/yonlen", FakeResp::redirect("/son#bolum2"));
    let mut p2 = String::from("<html><body><h1>Hedef Sayfa</h1>");
    for i in 0..60 {
        p2.push_str(&format!("<p>Bosluk {i}</p>"));
    }
    p2.push_str("<h2 id=\"bolum2\">Bolum Iki Burasi</h2></body></html>");
    env.add_page("http://hist.test/son", FakeResp::html(p2));

    env.push_wait(3);
    // Aşağı kaydır (PgDn)
    env.push_key(KEY_PGDN);
    env.push_wait(2);
    // Yönlendiren sayfaya git
    env.push_key(CTRL | 'l' as u32);
    env.push_text("http://hist.test/yonlen");
    env.push_key(KEY_ENTER);
    env.push_wait(3);
    // Geri dön (Alt+Left) -> kaydırma konumu korunmalı ve önbellekten açılmalı (ek ağ isteği yok)
    env.push_key(ALT | KEY_LEFT);
    env.push_wait(2);
    // İleri git (Alt+Right)
    env.push_key(ALT | KEY_RIGHT);
    env.push_wait(2);
    env.push_key(KEY_ESC);

    let r = run_browser(env, r#"U8 *TrIlkUrl = "http://hist.test/p1";"#).unwrap();
    // Yalnız 2 ağ isteği olmalı (p1 ve yonlen); geri/ileri önbellekten geldi.
    assert_eq!(r.env.requests.len(), 2, "önbellek kullanılmadı: {:?}", r.env.requests);
    // Hedef sayfada #bolum2 görünmüş olmalı
    assert!(
        r.env
            .flips
            .iter()
            .any(|f| f.all_text().contains("http://hist.test/son")
                && f.all_text().contains("Hedef Sayfa") || f.all_text().contains("Bolum Iki Burasi")),
        "yönlendirme sonucu gösterilmedi"
    );
    // p1'e geri dönüldüğünde üstten kaydırılmış olmalı ("Satir 0 icerik" görünmemeli, "Satir 45" görünmeli)
    let back_frame = r
        .env
        .flips
        .iter()
        .rev()
        .find(|f| f.all_text().contains("http://hist.test/p1"))
        .expect("geri karesi yok");
    assert!(
        !back_frame.all_text().contains("Satir 0 icerik"),
        "geri gidince kaydırma konumu sıfırlandı"
    );
}

#[test]
fn yukleme_iptal_hata_duz_metin_ve_indirme_onayi() {
    let mut env = MockEnv::default();
    let mut yavas = FakeResp::html("<html><body>Bitti</body></html>");
    yavas.delay_polls = 20;
    env.add_page("http://net.test/yavas", yavas);
    env.add_page("http://net.test/404", FakeResp::status_html(404, "<h1>Sayfa Yok 404</h1>"));
    env.add_page("http://net.test/duz.txt", FakeResp::text("satir A\n  girintili B\n"));
    env.add_page("http://net.test/dosya.bin", FakeResp::binary("application/octet-stream", b"BIN123".to_vec()));

    // 1) Yavaş yükleme sırasında Esc -> iptal etmeli, tarayıcı kapanmamalı
    env.push_wait(3);
    env.push_key(KEY_ESC);
    env.push_wait(2);

    // 2) 404 sayfası yine sayfa olarak gösterilmeli
    env.push_key(CTRL | 'l' as u32);
    env.push_text("http://net.test/404");
    env.push_key(KEY_ENTER);
    env.push_wait(3);

    // 3) Düz metin pre olarak gösterilmeli
    env.push_key(CTRL | 'l' as u32);
    env.push_text("http://net.test/duz.txt");
    env.push_key(KEY_ENTER);
    env.push_wait(3);

    // 4) İkili dosya: önce Hayır (yazılmamalı), sonra yeniden açıp Evet (yazılmalı)
    env.push_key(CTRL | 'l' as u32);
    env.push_text("http://net.test/dosya.bin");
    env.push_key(KEY_ENTER);
    env.push_wait(3);
    env.push_key('h' as u32);
    env.push_wait(2);
    env.push_key(CTRL | 'l' as u32);
    env.push_text("http://net.test/dosya.bin");
    env.push_key(KEY_ENTER);
    env.push_wait(3);
    env.push_key('e' as u32);
    env.push_wait(2);
    env.push_key(KEY_ESC);

    let r = run_browser(env, r#"U8 *TrIlkUrl = "http://net.test/yavas";"#).unwrap();
    assert!(r.env.requests[0].cancelled, "Esc yavaş isteği iptal etmedi");
    assert!(
        r.env.flips.iter().any(|f| f.all_text().contains("Sayfa Yok 404")),
        "404 sayfası gösterilmedi"
    );
    assert!(
        r.env.flips.iter().any(|f| f.all_text().contains("  girintili B")),
        "düz metin pre gibi gösterilmedi"
    );
    let saved = hstd::fs::read("/Home/dosya.bin").expect("kullanıcı onayladığı dosya kaydedilmedi");
    assert_eq!(saved, b"BIN123");
    assert_eq!(r.env.open_http_count(), 0);
}

#[test]
fn pencere_boyutu_degisimi_ve_yer_imleri() {
    let _ = hstd::fs::remove_file("/Home/Yerimleri.txt");
    let mut env = MockEnv::default();
    env.add_page(
        "http://res.test/",
        FakeResp::html("<html><head><title>Örnek Site</title></head><body><p>Bir iki üç dört beş altı yedi sekiz dokuz on onbir oniki onüç ondört onbeş onaltı</p></body></html>"),
    );

    env.push_wait(3);
    // Daralt: 320x240 -> daha çok satıra sarılmalı
    env.push_resize(320, 240);
    env.push_wait(3);
    // Ctrl+D ile yer imi ekle
    env.push_key(CTRL | 'd' as u32);
    env.push_wait(2);
    // [Ev] düğmesine tıkla -> başlangıç sayfasında yeni yer imi görünmeli
    env.push_key(CTRL | 'l' as u32);
    env.push_text("about:start");
    env.push_key(KEY_ENTER);
    env.push_wait(2);
    env.push_key(KEY_ESC);

    let r = run_browser(env, r#"U8 *TrIlkUrl = "http://res.test/";"#).unwrap();
    let wide_cnt = r
        .env
        .flips
        .iter()
        .find(|f| f.win_w == 640 && f.all_text().contains("Bir iki"))
        .unwrap()
        .content_prints()
        .len();
    let narrow_cnt = r
        .env
        .flips
        .iter()
        .find(|f| f.win_w == 320 && f.all_text().contains("Bir iki"))
        .unwrap()
        .content_prints()
        .len();
    assert!(
        narrow_cnt > wide_cnt,
        "pencere daralınca yeniden sarılmalı: 640={wide_cnt}, 320={narrow_cnt}"
    );

    let bm = hstd::fs::read_to_string("/Home/Yerimleri.txt").unwrap();
    assert!(bm.contains("http://res.test/\tÖrnek Site"), "yer imi biçimi yanlış: {bm}");
    let last = r.env.last_frame().unwrap();
    assert!(
        last.all_text().contains("Örnek Site"),
        "başlangıç sayfası yer imini göstermedi"
    );
}

#[test]
fn elli_sayfa_bellek_sizdirmaz() {
    let mut env = MockEnv::default();
    env.max_steps = 50_000;
    env.handler = Some(Box::new(|url, _, _| {
        let mut s = format!("<html><head><title>{url}</title></head><body><h1>{url}</h1>");
        for i in 0..40 {
            s.push_str(&format!("<p>Paragraf {i} <a href=\"http://mem.test/p{i}\">Bag {i}</a></p>"));
        }
        s.push_str("</body></html>");
        Some(FakeResp::html(s))
    }));

    env.push_wait(2);
    for i in 0..50 {
        env.push_key(CTRL | 'l' as u32);
        env.push_text(&format!("http://mem.test/sayfa{i}"));
        env.push_key(KEY_ENTER);
        env.push_wait(2);
    }
    env.push_key(KEY_ESC);

    let r = run_browser(env, "").unwrap();
    assert_eq!(r.env.requests.len(), 50);
    assert_eq!(r.env.open_http_count(), 0);
    // 10. sayfa ile 50. sayfa arasındaki canlı bellek büyümemeli.
    let log = &r.env.live_bytes_log;
    assert!(log.len() > 20);
    let mid = log[log.len() / 2];
    let end = *log.last().unwrap();
    assert!(
        end <= mid + 64 * 1024,
        "50 sayfada bellek büyüdü: orta={mid}, son={end}"
    );
    // Çıkışta tüm sayfa belleği bırakılmış olmalı (yalnız önbellekli dizgi sabitleri kalabilir).
    assert!(
        r.live_bytes < 16 * 1024,
        "çıkışta bellek sızıntısı: {} bayt ({} blok)",
        r.live_bytes,
        r.live_blocks
    );
}

#[test]
fn ucyuz_kb_sayfa_hiz_ve_gorunur_cizim() {
    // ~300 KB HTML üret
    let mut big = String::with_capacity(320_000);
    big.push_str("<html><head><title>Büyük Sayfa</title></head><body><h1>300 KB</h1>");
    let chunk = "<p>KatharsisOS tarayıcı hız sınaması için <b>örnek</b> <i>metin</i> satırı ve <a href=\"/x\">bağlantı</a> &amp; veri.</p>\n";
    while big.len() < 305_000 {
        big.push_str(chunk);
    }
    big.push_str("</body></html>");
    assert!(big.len() >= 300_000);

    let mut env = MockEnv::default();
    env.add_page("http://big.test/", FakeResp::html(big));
    env.push_wait(2);
    // Bir kez aşağı kaydır (yalnız görünen satırlar çizilmeli)
    env.push_key(KEY_PGDN);
    env.push_wait(2);
    env.push_key(KEY_ESC);

    let r = run_browser(env, r#"U8 *TrIlkUrl = "http://big.test/";"#).unwrap();
    let dt = r.elapsed;

    let last = r.env.last_frame().unwrap();
    assert_eq!(last.title, "Büyük Sayfa");
    // Yalnız görünen satırlar çizilmiş olmalı (45 satır * ~5 parça << tüm sayfanın binlerce satırı)
    let cprints = last.content_prints().len();
    assert!(cprints > 10 && cprints < 400, "çok fazla çizim çağrısı: {cprints}");
    assert!(
        dt.as_secs_f64() < 3.0,
        "300 KB sayfa çok yavaş: {:.2} sn",
        dt.as_secs_f64()
    );
}

#[test]
fn fare_tiklama_kaydirma_cubugu_capa_ve_yenile() {
    let mut p1 = String::from(
        "<html><body><p><a href=\"#alt\">AltaAtla</a> <a href=\"/iki\">Ikinciye</a></p>",
    );
    for i in 0..70 {
        p1.push_str(&format!("<p>Dolgu {i}</p>"));
    }
    p1.push_str("<h2 id=\"alt\">Alt Hedef Burasi</h2></body></html>");

    let sayac = std::sync::atomic::AtomicUsize::new(0);
    let mut env = MockEnv::default();
    env.add_page("http://ui.test/", FakeResp::html(p1));
    env.handler = Some(Box::new(move |url, _, _| {
        if url == "http://ui.test/iki" {
            let n = sayac.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            return Some(FakeResp::html(format!("<html><body>Surum {n}</body></html>")));
        }
        None
    }));

    env.push_wait(3);
    // 1) İlk bağlantıya (#alt) fareyle tıkla (satır 0 -> y=18, x=12)
    env.push_click(12, 18);
    env.push_wait(2);
    // 2) Kaydırma çubuğunu sürükleyerek en üste çek (x=635, y=18)
    env.script.push_back(Action::MouseDown(635, 18, 1));
    env.script.push_back(Action::MouseMove(635, 18));
    env.script.push_back(Action::MouseUp(635, 18));
    env.push_wait(2);
    // 3) İkinci bağlantıya (/iki) Shift+Tab + Enter ile git
    env.push_key(SHIFT | KEY_TAB);
    env.push_key(KEY_ENTER);
    env.push_wait(3);
    // 4) F5 ile yenile -> Surum 2 olmalı (önbelleği atlamalı)
    env.push_key(KEY_F5);
    env.push_wait(3);
    // 5) Üst çubuktaki [<] düğmesine tıkla (x=10, y=6) -> geri git
    env.push_click(10, 6);
    env.push_wait(2);
    // 6) [Ev] düğmesine tıkla -> başlangıç sayfası
    env.push_click(150, 6);
    env.push_wait(2);
    env.push_key(KEY_ESC);

    let r = run_browser(env, r#"U8 *TrIlkUrl = "http://ui.test/";"#).unwrap();
    assert!(
        r.env.flips.iter().any(|f| f.all_text().contains("Alt Hedef Burasi")),
        "#alt çapasına atlamadı"
    );
    assert!(
        r.env.flips.iter().any(|f| f.all_text().contains("Surum 1")),
        "/iki ilk sürüm yüklenmedi"
    );
    assert!(
        r.env.flips.iter().any(|f| f.all_text().contains("Surum 2")),
        "F5 önbelleği atlayıp yeniden yüklemedi"
    );
    let last = r.env.last_frame().unwrap();
    assert_eq!(last.title, "KatharsisOS Tarayıcı", "[Ev] başlangıç sayfasına dönmedi");
}


#[test]
fn tekerlek_sayfayi_kaydirir() {
    let ilk_satir = |adimlar: &[i64]| {
        let mut sayfa = String::from("<html><body>");
        for i in 0..200 {
            sayfa.push_str(&format!("<p>Satir{i}.</p>"));
        }
        sayfa.push_str("</body></html>");
        let mut env = MockEnv::default();
        env.add_page("http://tek.test/", FakeResp::html(sayfa));
        env.push_wait(3);
        for n in adimlar {
            env.script.push_back(Action::Wheel(*n));
            env.push_wait(2);
        }
        env.push_key(KEY_ESC);
        let r = run_browser(env, r#"U8 *TrIlkUrl = "http://tek.test/";"#).unwrap();
        let yazi = r.env.last_frame().unwrap().all_text();
        (0..200).find(|i| yazi.contains(&format!("Satir{i}."))).unwrap()
    };
    assert_eq!(ilk_satir(&[]), 0);
    let asagi = ilk_satir(&[4]);
    assert!(asagi > 0);
    assert!(ilk_satir(&[4, -2]) < asagi);
    assert_eq!(ilk_satir(&[4, -50]), 0);
}
