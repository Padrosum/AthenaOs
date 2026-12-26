//! Dilin sınamaları; konak bellekte duran küçük bir dosya sistemidir.
use arkheos::{Girdi, Is, Konak, Parca, Sonuc, YERLESIK, Yorumcu};
use std::collections::BTreeMap;

#[derive(Default)]
struct Sahte {
    /// `None` klasör.
    d: BTreeMap<String, Option<Vec<u8>>>,
    cwd: String,
    cikti: String,
    girdi: Vec<String>,
    komutlar: Vec<String>,
    adim: u32,
    kes: Option<u32>,
    bellek: usize,
    yigin: usize,
}

fn burada() -> usize {
    let x = 0u8;
    &raw const x as usize
}

impl Sahte {
    fn yeni() -> Self {
        let mut s = Sahte { bellek: 64 << 20, yigin: burada(), ..Default::default() };
        for k in ["/Home", "/Home/Alt"] {
            s.d.insert(k.into(), None);
        }
        for (a, v) in [("/Home/a.txt", "bir\niki\nüç\n"), ("/Home/b.txt", "iki hata\niyi\nhata üç"), ("/Home/c.md", "x"), ("/Home/Alt/d.txt", "")] {
            s.d.insert(a.into(), Some(v.into()));
        }
        s
    }
}

impl Konak for Sahte {
    fn yaz(&mut self, s: &str) {
        self.cikti += s;
    }
    fn satir(&mut self) -> Option<String> {
        if self.girdi.is_empty() { None } else { Some(self.girdi.remove(0)) }
    }
    fn bekle(&mut self, _: u64) {}
    fn simdi(&self) -> i64 {
        1_798_310_765_000 // 26.12.2026 18:46:05
    }
    fn kesildi(&mut self) -> bool {
        self.adim += 1;
        self.kes.is_some_and(|k| self.adim > k)
    }
    fn yer(&self, n: usize) -> bool {
        n <= self.bellek
    }
    fn yigin(&self) -> usize {
        // Çekirdekteki görev yığını kadar: 1 MB.
        (1usize << 20).saturating_sub(self.yigin.abs_diff(burada()))
    }
    fn rastgele(&mut self) -> u64 {
        self.adim as u64 * 7919
    }
    fn klasor(&self) -> String {
        if self.cwd.is_empty() { "/".into() } else { self.cwd.clone() }
    }
    fn gir(&mut self, yol: &str) -> Is<()> {
        let y = self.tam_yol(yol);
        if self.tur(&y) != Some(true) {
            return Err(format!("Klasör yok: {yol}"));
        }
        self.cwd = y;
        Ok(())
    }
    fn tam_yol(&self, yol: &str) -> String {
        let t = if yol.starts_with('/') { yol.into() } else { format!("{}/{yol}", self.cwd) };
        let mut p: Vec<&str> = vec![];
        for x in t.split('/') {
            match x {
                "" | "." => {}
                ".." => _ = p.pop(),
                x => p.push(x),
            }
        }
        format!("/{}", p.join("/"))
    }
    fn tur(&self, yol: &str) -> Option<bool> {
        let y = self.tam_yol(yol);
        if y == "/" { Some(true) } else { self.d.get(&y).map(|v| v.is_none()) }
    }
    fn listele(&self, yol: &str) -> Is<Vec<Girdi>> {
        let y = self.tam_yol(yol);
        if self.tur(&y) != Some(true) {
            return Err(format!("Klasör yok: {yol}"));
        }
        let on = format!("{}/", y.trim_end_matches('/'));
        let v = self.d.iter().filter_map(|(k, v)| {
            let ad = k.strip_prefix(&on).filter(|a| !a.contains('/'))?;
            Some(Girdi { ad: ad.into(), klasor: v.is_none(), boy: v.as_ref().map_or(0, |v| v.len() as u64) })
        });
        Ok(v.collect())
    }
    fn oku(&self, yol: &str) -> Is<Vec<u8>> {
        self.d.get(&self.tam_yol(yol)).cloned().flatten().ok_or_else(|| format!("Dosya yok: {yol}"))
    }
    fn kaydet(&mut self, yol: &str, veri: &[u8]) -> Is<()> {
        let y = self.tam_yol(yol);
        self.d.insert(y, Some(veri.into()));
        Ok(())
    }
    fn klasor_ac(&mut self, yol: &str) -> Is<()> {
        let y = self.tam_yol(yol);
        self.d.insert(y, None);
        Ok(())
    }
    fn sil(&mut self, yol: &str) -> Is<()> {
        let y = self.tam_yol(yol);
        self.d.remove(&y).map(|_| ()).ok_or_else(|| format!("Dosya yok: {yol}"))
    }
    fn tasi(&mut self, e: &str, y: &str) -> Is<()> {
        let v = self.d.remove(&self.tam_yol(e)).ok_or("yok")?;
        let y = self.tam_yol(y);
        self.d.insert(y, v);
        Ok(())
    }
    fn indir(&mut self, adres: &str) -> Is<Vec<u8>> {
        if adres.ends_with("yok") { Err("Sunucu 404 yanıtını verdi".into()) } else { Ok(b"<b>merhaba</b>".into()) }
    }
    fn kabuk(&mut self, k: &[Parca], yakala: bool) -> Is<String> {
        let s: String = k.iter().map(|p| if p.deger { format!("<{}>", p.metin) } else { p.metin.clone() }).collect();
        if s.contains("patla") {
            return Err("Kabuk komutu olmadı".into());
        }
        self.komutlar.push(s.clone());
        Ok(if yakala { format!("çıktı:{s}\n") } else { String::new() })
    }
}

fn kos(s: &mut Sahte, kod: &str) -> Result<String, String> {
    let mut y = Yorumcu::yeni(s, &["ilk".into(), "iki kelime".into()]);
    let r = y.metin("/Home/T.motorice", kod);
    let r = match r {
        Sonuc::Hata(h) => Err(y.hata_yazisi(&h)),
        Sonuc::Cik(n) => Ok(format!("çık {n}")),
        Sonuc::Bitti(_) => Ok(String::new()),
    };
    drop(y);
    r.map(|r| std::mem::take(&mut s.cikti) + &r)
}
#[track_caller]
fn tamam(kod: &str, want: &str) {
    let r = kos(&mut Sahte::yeni(), kod).unwrap_or_else(|e| panic!("{kod}\n{e}"));
    assert_eq!(r.trim_end_matches('\n'), want, "\n{kod}");
}
#[track_caller]
fn olmaz(kod: &str, want: &str) {
    match kos(&mut Sahte::yeni(), kod) {
        Ok(o) => panic!("hata bekleniyordu ({want}): {kod}\n{o}"),
        Err(e) => assert!(e.contains(want), "{want:?} yok:\n{e}"),
    }
}

#[test]
fn yazma_ve_hesap() {
    tamam("yaz \"Merhaba\"", "Merhaba");
    tamam("yaz 6 * 7, 1 + 2 * 3, (1 + 2) * 3", "42 7 9");
    tamam("yaz 7 / 2, 6 / 2, 7 // 2, -7 // 2, -7 % 3, 2 ** 10", "3.5 3 3 -4 2 1024");
    tamam("yaz 1_000_000, 0.1 + 0.2, 1.0, 2 ** -1, -2 ** 2", "1000000 0.30000000000000004 1 0.5 -4");
    tamam("x = 5; x += 2; x *= 3; x -= 1; x /= 4\nyaz x", "5");
    tamam("yaz -9223372036854775807 - 1", "-9223372036854775808");
    tamam("x = 10\nyaz x -1, x - 1, x-1", "9 9 9");
}

#[test]
fn metin() {
    tamam("ad = \"Ayşe\"\nyaz \"Merhaba #{ad}, #{1 + 1} #{ad.büyük[0]} \\#{x}\"", "Merhaba Ayşe, 2 A #{x}");
    tamam("yaz \"a\\tb\\\"c\\\"\", 'düz #{x} \\n'", "a\tb\"c\" düz #{x} \\n");
    tamam("yaz \"ılık iğne\".büyük, \"IĞDIR İZMİR\".küçük", "ILIK İĞNE ığdır izmir");
    tamam("yaz \"a,b,,c\".böl(\",\"), \" a  b \".böl, \"ab\".harfler", "[\"a\", \"b\", \"\", \"c\"] [\"a\", \"b\"] [\"a\", \"b\"]");
    tamam("yaz \"-\" * 5, \"a\" + \"b\", \"şey\".boy, \"abc\"[-1], \"çalı\"[1..2]", "----- ab 3 c al");
    tamam("yaz \"3,5\".sayıya + 1, \"12\".sayıya, \"x\".sayıya, \"\".sayıya veya 9, \"inf\".sayıya", "4.5 12 boş 9 boş");
    tamam("yaz \"bir iki\".değiştir(\"iki\", 2), \"abc\".başlar(\"ab\"), \"abc\".biter(\"x\"), \"abc\".içerir(\"b\")", "bir 2 doğru yanlış doğru");
    tamam("yaz \"[#{\"ab\".doldur(4)}] [#{7.doldur(3)}]\"", "[ab  ] [  7]");
    tamam("yaz \"iç #{\"içteki #{1 + 1}\"} dış\"", "iç içteki 2 dış");
    tamam("yaz \"/Home/a.b.txt\".uzantı, \"/Home/a.txt\".dosya_adı, \"/Home/a.txt\".klasörü, \"a\".uzantı", "txt a.txt /Home ");
}

#[test]
fn kosul_ve_dongu() {
    let k = "işlev ne(x)\n eğer x > 10\n döndür \"büyük\"\n yoksa eğer x == 10\n \"on\"\n yoksa\n \"küçük\"\n son\nson\nyaz ne(11), ne(10), ne(1)";
    tamam(k, "büyük on küçük");
    tamam("eğer 0 ve \"\" \n yaz \"doğru\" son\neğer boş veya yanlış\nyaz 1\nyoksa\nyaz 2\nson", "doğru\n2");
    tamam("i = 0\niken i < 5\n i += 1\n eğer i == 2\n geç\n son\n eğer i == 4\n dur\n son\n yaz i\nson", "1\n3");
    tamam("her x içinde 1..3 yaz_bitişik x son\nher i, x içinde [\"a\", \"b\"]\n yaz_bitişik i, x\nson", "1230 a1 b");
    tamam("her a, d içinde {\"x\": 1, y: 2}\nyaz \"#{a}=#{d}\"\nson\nher a içinde {z: 1} yaz a son", "x=1\ny=2\nz");
    tamam("her x içinde 3..1\nyaz x\nson\n3.kere yap |i| eğer i == 2 dur son; yaz i son", "1");
    tamam("eğer değil var_mı \"/yok\"\nyaz \"yok\"\nson", "yok");
    tamam("yaz değil doğru, 1 < 2 ve 2 < 3, boş veya \"yedek\"", "yanlış doğru yedek");
}

#[test]
fn listeler() {
    tamam("l = [3, 1, 2]\nl.ekle 5\nl.ekle(4)\nyaz l, l.boy, l[0], l[-1], l[9], l.sırala, l.ters", "[3, 1, 2, 5, 4] 5 3 4 boş [1, 2, 3, 4, 5] [4, 5, 2, 1, 3]");
    tamam("a = [1]\nb = a\nb.ekle 2\nyaz a, b", "[1] [1, 2]");
    tamam("a = [[1], {x: [2]}]\na[0].ekle 5\na[1].x.ekle 6\na[1][\"y\"] = 7\na[1].x[0] += 10\nyaz a", "[[1, 5], {\"x\": [12, 6], \"y\": 7}]");
    tamam("a = [1, 2, 3]\nyaz a.çıkar(0), a, a.çıkar(9)\ns = {a: 1, b: 2, c: 3}\nyaz s.çıkar(\"a\"), s, s[\"c\"]", "1 [2, 3] boş\n1 {\"b\": 2, \"c\": 3} 3");
    tamam("yaz [\"çam\", \"cam\", \"şal\", \"sal\", \"Izgara\", \"iğne\", \"zil\"].sırala.birleştir(\" \")", "cam çam Izgara iğne sal şal zil");
    tamam("yaz (1..4).topla, [1, 2].ortalama, [3, 9, 4].en_büyük, [\"b\", \"a\"].en_küçük, [].topla, [].ortalama", "10 1.5 9 a 0 boş");
    tamam("yaz [1, 1, \"1\", 2].benzersiz, [1, 2, 3].ilk(2), [1, 2, 3].son(2), [1, 2].son, [].ilk", "[1, \"1\", 2] [1, 2] [2, 3] 2 boş");
    tamam("yaz [1, [2, 3]] == [1, [2, 3]], [1] + [2], [1, 2, 3].içerir(2), [5, 6].sırası(6), [1, 2, 3, 4][1..2]", "doğru [1, 2] doğru 1 [2, 3]");
    tamam("l = [\n  1,\n  2,\n]\nyaz l", "[1, 2]");
    tamam("l = []\nher i içinde 1..5000\n l.ekle(i)\nson\nyaz l.topla", "12502500");
}

#[test]
fn bloklar() {
    tamam("n = {\"Ali\": 70, \"Ayşe\": 95}\ng = n.seç yap |ad, not| not >= 80 son\nyaz g.anahtarlar.birleştir(\", \")", "Ayşe");
    tamam("yaz [1, 2, 3].dönüştür yap |x| x * x son", "[1, 4, 9]");
    tamam("t = 0\n[1, 2, 3].dönüştür yap |x|\n  t += x\nson\nyaz t", "6");
    tamam("yaz [\"aaa\", \"b\", \"cc\"].sırala yap |x| x.boy son", "[\"b\", \"cc\", \"aaa\"]");
    tamam("yaz [1, 5, 9].bul yap |x| x > 3 son", "5");
    tamam("işlev f(l)\n l.dönüştür yap |x| eğer x == 2 döndür \"iki\" son; x son\n \"yok\"\nson\nyaz f([1, 2]), f([1])", "iki yok");
    tamam("yaz([1, 2].dönüştür yap |x|\n  y = x + 1\n  y * 2\nson)", "[4, 6]");
    tamam("işlev selam(ad, kez = 1)\n  kez.kere yap\n    yaz \"Merhaba #{ad}\"\n  son\nson\nselam \"Ayşe\", 2\nselam(\"Ali\")", "Merhaba Ayşe\nMerhaba Ayşe\nMerhaba Ali");
}

#[test]
fn borular() {
    tamam("oku \"/Home/b.txt\" | satırlar | içeren \"hata\" | yaz", "[\"iki hata\", \"hata üç\"]");
    tamam("oku(\"/Home/a.txt\")\n  | satırlar\n  # açıklama\n  | sırala\n  | birleştir(\"+\")\n  | yaz", "bir+iki+üç");
    tamam("x = [3, 1] | sırala | dönüştür yap |x| x + 1 son | son\nyaz x", "4");
    tamam("oku(\"/Home/b.txt\") | içeren(\"hata\") | kaydet(\"/Home/h.txt\")\nyaz oku(\"/Home/h.txt\")", "iki hata\nhata üç");
}

#[test]
fn dosya_ve_kabuk() {
    let k = "hedef = argümanlar[5] veya \"/Home/Yedek/Son\"\nklasör_aç hedef\nher d içinde dosyalar(\"/Home/*.txt\")\n  kopyala d.yol, \"#{hedef}/#{d.ad}\"\n  yaz \"#{d.ad} #{d.boy}\"\nson\nyaz dosyalar(hedef).boy";
    tamam(k, "a.txt 13\nb.txt 22\n2");
    tamam("yaz argümanlar, argümanlar[1]", "[\"ilk\", \"iki kelime\"] iki kelime");
    tamam("yaz (tüm_dosyalar(\"/Home/*.txt\").dönüştür yap |d| d.ad son), klasörler(\"/Home\")[0].ad", "[\"a.txt\", \"b.txt\", \"d.txt\"] Alt");
    tamam("klasöre_gir \"/Home\"\nyaz neredeyim, dosyalar.boy, var_mı(\"a.txt\"), klasör_mü(\"Alt\")\ntaşı \"a.txt\", \"Alt\"\nsil \"c.md\"\nyaz dosyalar.boy, var_mı(\"Alt/a.txt\")", "/Home 3 doğru doğru\n1 doğru");
    tamam("\"x\" | kaydet(\"/Home/y\")\nsonuna_ekle \"y\", \"/Home/y\"\nyaz oku(\"/Home/y\")", "xy");
    tamam("yaz tarih, saat, şimdi.yıl, şimdi[\"saniye\"]", "26.12.2026 18:46 2026 5");
    tamam("yaz indir(\"https://a.b\")\ndene\n indir \"https://yok\"\nkurtar h\n yaz \"olmadı: #{h}\"\nson", "<b>merhaba</b>\nolmadı: Sunucu 404 yanıtını verdi");
    let mut s = Sahte::yeni();
    let k = "ad = \"iki söz\"\n$ ls #{ad}  # açıklama\neğer doğru\n $ cd /Home\nson\nx = $(cat (a) #{ad}).boy\nyaz x, $(pwd)\n";
    assert_eq!(kos(&mut s, k).unwrap(), "23 çıktı:pwd\n");
    assert_eq!(s.komutlar, [" ls <iki söz>", " cd /Home", "cat (a) <iki söz>", "pwd"]);
    olmaz("$ patla", "Kabuk komutu olmadı");
    olmaz("yaz 1 $ ls", "satırın başında");
}

#[test]
fn sorma_ve_cikis() {
    let mut s = Sahte::yeni();
    s.girdi = vec!["Deniz".into(), "12".into()];
    let k = "ad = sor \"Adın? \"\nyaş = sor(\"Yaş? \").sayıya\nyaz ad, yaş + 1, sor\nçık 3\nyaz \"olmaz\"";
    assert_eq!(kos(&mut s, k).unwrap(), "Adın? Yaş? Deniz 13 boş\nçık 3");
}

#[test]
fn kullanma() {
    let mut s = Sahte::yeni();
    s.d.insert("/Home/Ortak.motorice".into(), Some("işlev iki(x)\n x * 2\nson\nsabit = 5\nyaz \"bir kez\"".into()));
    assert_eq!(kos(&mut s, "kullan \"Ortak\"\nkullan \"Ortak.motorice\"\nyaz iki(sabit)").unwrap(), "bir kez\n10\n");
    s.d.insert("/Home/Bozuk.motorice".into(), Some("yaz 1\nyaz (".into()));
    let e = kos(&mut s, "kullan \"Bozuk\"").unwrap_err();
    assert!(e.contains("/Home/Bozuk.motorice, satır 2"), "{e}");
    assert!(kos(&mut s, "kullan \"Yok\"").unwrap_err().contains("Betik yok"));
}

#[test]
fn hatalar_yerini_soyler() {
    let e = kos(&mut Sahte::yeni(), "yaz 1\nx = 5\nyaz x + zürafa").unwrap_err();
    assert_eq!(e, "Hata: `zürafa` diye bir değişken ya da işlev yok\n  --> /Home/T.motorice, satır 3\n3 | yaz x + zürafa\n  |         ^\nİpucu: Metin yazmak için tırnak kullan: \"zürafa\"\n");
    olmaz("eger 1 > 2\nyaz 1\nson", "`eğer` mi demek istedin");
    olmaz("if 1\nend", "`eğer` mi demek istedin");
    olmaz("echo \"a\"", "`yaz` mi demek istedin");
    olmaz("yaz 1\nend", "`son` mi");
    olmaz("sayac = 5\nyaz sayaç", "sayac");
    olmaz("[1].sirala", "Şunu mu demek istedin: liste.sırala");
    olmaz("yaz {ad: 1}.adı", "Şunu mu demek istedin: .ad");
    olmaz("kopyala \"a\"", "Kullanım: kopyala(yol, yeni_yol)");
    olmaz("işlev f(a, b)\nson\nf 1", "Kullanım: f(a, b)");
    olmaz("yaz \"a\" + 1", "metin ile sayı toplanmaz");
    olmaz("yaz 1 / 0", "Sıfıra bölünmez");
    olmaz("yaz 9223372036854775807 + 1", "çok büyük");
    olmaz("yaz 10.0 ** 400", "çok büyük");
    olmaz("yaz 1 < \"a\"", "karşılaştırılamaz");
    olmaz("yaz 1 < 2 < 3", "zincirlenmez");
    olmaz("yaz [1, \"a\"].sırala", "sıralanamaz");
    olmaz("yaz (1, 2)", "boşluk koyma");
    olmaz("x = 1\nişlev f\n x += 1\nson\nf", "değiştiremez");
    olmaz("x = [1]\nişlev f\n x.ekle 1\nson\nf", "değiştiremez");
    olmaz("yaz = 5", "sistemin işlevidir");
    olmaz("5 = x", "değer konamaz");
    olmaz("eğer x = 5\nson", "Eşitlik `==` ile sınanır");
    olmaz("dur", "yalnız döngü içinde");
    olmaz("döndür 5", "yalnız işlev içinde");
    olmaz("yaz \"açık", "Kapanmayan tırnak");
    olmaz("yaz \"#{x\"", "kapanmamış");
    olmaz("son", "Fazladan `son`");
    olmaz("a && b", "`ve` yaz");
    olmaz("her x içinde \"abc\"\nson", "harfler");
    olmaz("oku \"/yok\"", "Dosya yok: /yok");
    olmaz("dosyalar \"/yok\"", "Klasör yok");
    olmaz("hata \"olmadı\"", "Hata: olmadı");
    olmaz("l = [1]\nl[5] = 2", "Sona eklemek için");
    olmaz("yaz 12abc", "yapışık");
    olmaz("işlev f\n y\n y = 1\nson\nf", "`y` diye");
}

#[test]
fn yarim_kaynak_devam_ister() {
    let mut s = Sahte::yeni();
    let mut y = Yorumcu::yeni(&mut s, &[]);
    for (k, eksik) in [
        ("eğer doğru", true), ("eğer doğru\n yaz 1\nyoksa", true), ("işlev f(x)", true), ("yaz [1,", true), ("yaz (1", true), ("[1].seç yap |x|", true),
        ("dene\n yaz 1", true), ("x = ", true), ("yaz 1 +", true), ("eğer", true), ("yaz )", false), ("yaz \"a", false), ("son", false), ("1 2", false),
    ] {
        match y.satir(k) {
            Sonuc::Hata(h) => assert_eq!(h.eksik, eksik, "{k}: {}", h.mesaj),
            r => panic!("{k}: {r:?}"),
        }
    }
    assert!(matches!(y.satir("x = 5"), Sonuc::Bitti(None)));
    assert!(matches!(y.satir("işlev iki(a)\n a * 2\nson"), Sonuc::Bitti(None)));
    assert!(matches!(y.satir("iki(x)"), Sonuc::Bitti(Some(s)) if s == "10"));
    assert!(matches!(y.satir("\"a\""), Sonuc::Bitti(Some(s)) if s == "\"a\""));
    assert!(matches!(y.satir(""), Sonuc::Bitti(None)));
}

/// Çekirdekte panik ya da taşma sistemi durdurur: kötü girdi hep hata olmalı.
#[test]
fn sinirlar() {
    olmaz("işlev f(x)\n f(x + 1)\nson\nf(0)", "çok iç içe çağrıldı");
    olmaz("işlev f(x)\n [x].dönüştür yap |y| f(y) son\nson\nf(0)", "çok iç içe çağrıldı");
    olmaz("a = [1]\nher i içinde 1..1000\n a = [a]\nson", "çok iç içe");
    olmaz("a = [1]\nher i içinde 1..1000\n b = []\n b.ekle a\n a = b\nson", "çok iç içe");
    olmaz("a = {x: 1}\nher i içinde 1..1000\n b = {}\n b.x = a\n a = b\nson", "çok iç içe");
    tamam("a = [1]\nher i içinde 1..1000\n a.ekle a[0]\n a[0] = i\nson\nyaz a.boy", "1001");
    olmaz("s = \"a\"\niken doğru\n s = s + s\nson", "Bellek yetmiyor");
    olmaz("yaz \"abc\" * 9000000000000000000", "Bellek yetmiyor");
    olmaz("yaz (0..9223372036854775807).ters", "Bellek yetmiyor");
    olmaz("yaz (-9223372036854775807..9223372036854775807).sırala", "Bellek yetmiyor");
    olmaz("yaz \"x\".doldur(9000000000000000000)", "Bellek yetmiyor");
    olmaz("l = [1]\niken doğru\n l += l\nson", "Bellek yetmiyor");
    for (a, m, b) in [("(", "1", ")"), ("[", "1", "]"), ("-", "1", ""), ("değil ", "1", ""), ("", "1", "+1"), ("", "x", ".boy"), ("", "x", "[0]"),
        ("eğer 1\n", "1", "\nson"), ("yaz ", "1", ""), ("{a: ", "1", "}"), ("2**", "1", ""), ("", "x", "|say"), ("[1].seç yap ", "1", " son"), ("(", "", ""), ("", "1", " ve 1")] {
        let kod = format!("x = [1]\n{}{m}{}", a.repeat(20000), b.repeat(20000));
        assert!(kos(&mut Sahte::yeni(), &kod).is_err(), "{a}{m}{b}");
    }
    let ic = (0..3000).fold("1".to_string(), |s, _| if s.len() > 60000 { s } else { format!("\"#{{{s}}}\"") });
    _ = kos(&mut Sahte::yeni(), &format!("yaz {ic}"));
    let mut s = Sahte::yeni();
    s.kes = Some(50);
    assert!(kos(&mut s, "dene\n iken doğru\n son\nkurtar\n yaz 1\nson").unwrap_err().contains("Betik kesildi"));
    tamam("yaz [9007199254740993, 9007199254740992.0, 9007199254740992, 1.5].sırala.boy", "4");
}

/// Bozuk kaynaklar panik üretmemeli.
#[test]
fn rastgele_kaynak() {
    let parca = ["eğer", "yoksa", "son", "yap", "|", "x", "=", "(", ")", "[", "]", "{", "}", "\"a\"", "\"#{x}\"", "1", "2.5", "..", ".", ",", "\n", "\n", " ", "her",
        "içinde", "işlev", "f", "yaz", "$", "$(ls)", "ş", ":", "+", "-", "**", "dene", "kurtar", "iken yanlış", "döndür", "dur", "geç", "boy", "ekle", "sırala", "seç", "'", "#", "\\", "değil", "kullan"];
    let mut r = 12345u64;
    for _ in 0..40000 {
        let mut k = String::new();
        for _ in 0..(r >> 40) % 24 + 1 {
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            k += parca[(r >> 33) as usize % parca.len()];
            if r >> 60 > 5 {
                k.push(' ');
            }
        }
        let mut s = Sahte::yeni();
        s.kes = Some(400);
        _ = kos(&mut s, &k);
    }
}

/// Her sistem işlevi yazılmış olmalı; yanlış türde değer yalnız hata verir.
#[test]
fn islevlerin_hepsi() {
    let degerler = ["", "boş", "doğru", "5", "-3", "2.5", "\"a\"", "\"\"", "[1, 2]", "[]", "{a: 1}", "1..3"];
    for y in YERLESIK.iter() {
        for a in degerler {
            for b in degerler {
                for blok in ["", " yap |x, z| x son"] {
                    let v: Vec<&str> = [a, b].into_iter().filter(|a| !a.is_empty()).collect();
                    // `son` dilin sözcüğüdür, yalnız noktadan sonra işlevdir.
                    let kod = if y.ad == "son" { format!("[1].son({}){blok}", v.join(", ")) } else { format!("{}({}){blok}", y.ad, v.join(", ")) };
                    if let Err(e) = kos(&mut Sahte::yeni(), &kod) {
                        assert!(!e.contains("daha yazılmadı"), "{kod}: {e}");
                    }
                }
            }
        }
    }
}
