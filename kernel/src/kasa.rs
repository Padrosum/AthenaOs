//! Parola kasası penceresi: KeePass 4 dosyasını (`.kdbx`) açar, arar, gösterir, kopyalar. Dosyaya yazmaz.
//!
//! Pencere bilerek HolyP'de değil çekirdektedir: kurulan programlar HolyP dosyalarını değiştirebilir,
//! ana parolayı isteyen kod onların erişemediği yerde durmalı. Kasa açıkken bırakılan bütün bellek
//! sıfırlanır ([`heap::SIL`]), yazılar da `yazi`nin saklama listesine girmez.
use crate::gfx::{self, BAR, BAR_TEXT, GROUND, HEAD, Layer, TEXT};
use crate::global::Global;
use crate::kbd::{CTRL, DOWN, END, HOME, PGDN, PGUP, UP};
use crate::pencere::{self, cur};
use crate::{arch, ed, gorev, heap, yazi};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::Ordering::Relaxed;
use kdbx::{Kasa, Kayit};
use metin::Line;
use zeroize::Zeroizing;

const YOL: &str = "/Home/Kasa.kdbx";
/// Dokunulmayan kasa bu kadar sonra kilitlenir, ms.
const BOSTA: u64 = 5 * 60 * 1000;
/// Kopyalanan değer panodan bu kadar sonra silinir, ms.
const PANO: u64 = 20_000;
const UST: i64 = 36;
const ALT: i64 = 24;
/// Listede bir kaydın boyu.
const SATIR: i64 = 42;
const VURGU: u8 = 19;
/// Parola kutusuna sığan harf.
const EN_COK: usize = 200;

static ISTENEN: Global<String> = Global::new(String::new());

/// Kasa penceresini açar; `yol` boşsa kasa kendisi bulunur.
pub fn ac(yol: &str) {
    *ISTENEN.get() = if yol.is_empty() { String::new() } else { ed::full_path(yol) };
    pencere::kasa();
}

/// Verilen yol, yoksa `/Home/Kasa.kdbx`, yoksa `/Home` ve `/Home/Gelen` içindeki ilk `.kdbx`.
fn bul() -> String {
    let istenen = core::mem::take(ISTENEN.get());
    if !istenen.is_empty() {
        return istenen;
    }
    if !hstd::fs::is_file(YOL) {
        for k in ["/Home", "/Home/Gelen"] {
            let ilk = hstd::fs::read_dir(k).unwrap_or_default().into_iter()
                .filter(|(ad, klasor)| !klasor && ad.to_ascii_lowercase().ends_with(".kdbx")).map(|d| d.0).min();
            if let Some(ad) = ilk {
                return format!("{k}/{ad}");
            }
        }
    }
    YOL.into()
}

/// Sağ bölmedeki satır.
struct Alan<'a> {
    ad: &'a str,
    deger: &'a str,
    gizli: bool,
}

fn alanlar(k: &Kayit) -> Vec<Alan<'_>> {
    let mut v: Vec<_> = [("Kullanıcı adı", k.kullanici.as_str(), false), ("Parola", k.parola.as_str(), true), ("Adres", k.adres.as_str(), false)]
        .into_iter().map(|(ad, deger, gizli)| Alan { ad, deger, gizli }).collect();
    // Tek kullanımlık kodun anahtarı işaretsiz de olsa gizlidir.
    v.extend(k.diger.iter().map(|a| Alan { ad: &a.ad, deger: &a.deger, gizli: a.gizli || a.ad.eq_ignore_ascii_case("otp") || a.ad.starts_with("TOTP") }));
    v.push(Alan { ad: "Not", deger: &k.not, gizli: true });
    v.retain(|a| !a.deger.is_empty());
    v
}

#[derive(Default)]
struct Pencere {
    yol: String,
    parola: Zeroizing<String>,
    kasa: Option<Kasa>,
    ara: String,
    /// Aramadan geçen kayıtların sıraları.
    liste: Vec<usize>,
    sec: usize,
    ilk: usize,
    /// Odak sağdaysa seçili alan.
    alan: Option<usize>,
    /// Gösterilen gizli alan.
    acik: Option<usize>,
    /// Sağ bölmenin kaydırılan noktaları ve en son ölçülen boyu.
    kay: i64,
    boy: i64,
    /// Alanların ekrandaki alt kenarları; fare için.
    yer: Vec<i64>,
    mesaj: String,
    kotu: bool,
}

fn tek_satir(s: &str) -> Zeroizing<String> {
    let mut o = Zeroizing::new(String::with_capacity(s.len() * 2));
    // Bölünmez boşluk: sığmayan ad alt satıra geçmez, kenardan kesilir.
    s.chars().for_each(|c| o.push(if c.is_whitespace() { '\u{a0}' } else { c }));
    o
}

impl Pencere {
    fn kayit(&self) -> Option<&Kayit> {
        self.kasa.as_ref()?.kayitlar.get(*self.liste.get(self.sec)?)
    }

    fn soyle(&mut self, s: &str, kotu: bool) {
        (self.mesaj, self.kotu) = (s.into(), kotu);
    }

    fn sectir(&mut self, n: usize) {
        self.sec = n.min(self.liste.len().saturating_sub(1));
        (self.alan, self.acik, self.kay) = (None, None, 0);
        self.mesaj.clear();
    }

    fn suz(&mut self) {
        self.liste.clear();
        if let Some(k) = &self.kasa {
            let (mut aranan, mut m) = (String::new(), String::new());
            kuran::katla(self.ara.trim(), &mut aranan);
            for (i, k) in k.kayitlar.iter().enumerate() {
                let var = [k.baslik.as_str(), &k.kullanici, &k.adres, &k.grup].into_iter().any(|s| {
                    kuran::katla(s, &mut m);
                    m.contains(&aranan)
                });
                if var {
                    self.liste.push(i);
                }
            }
        }
        self.sectir(0);
    }

    fn kilitle(&mut self, neden: &str) {
        let yol = core::mem::take(&mut self.yol);
        *self = Self { yol, ..Self::default() };
        self.soyle(neden, false);
    }

    fn coz(&mut self) {
        self.soyle("Açılıyor…", false);
        self.ciz();
        // Yeni kare ekrana çıkmadan işlemci uzun süre meşgul olacak.
        gorev::sleep_until(arch::ticks() + 40);
        let r = hstd::fs::read(&self.yol).map_err(|e| format!("{}: {e}", self.yol))
            .and_then(|d| kdbx::ac(&d, &self.parola).map_err(|e| format!("{e}")));
        self.parola = Zeroizing::default();
        // Beklerken basılan tuşlar yeni ekrana ait değil.
        cur().keys.clear();
        match r {
            Ok(mut k) => {
                // Türkçe harfler sona düşmesin.
                k.kayitlar.sort_by_cached_key(|k| {
                    let mut s = String::new();
                    kuran::katla(&k.baslik, &mut s);
                    s
                });
                arch::serial("[Kasa] açıldı\n");
                self.kasa = Some(k);
                self.mesaj.clear();
                self.suz();
            }
            Err(e) => {
                arch::serial("[Kasa] açılmadı\n");
                self.soyle(&e, true);
            }
        }
    }

    fn kopyala(&mut self, bul: impl Fn(&Alan) -> bool) {
        let Some(k) = self.kayit() else { return };
        let Some(a) = alanlar(k).into_iter().find(bul) else {
            return self.soyle("Bu kayıtta o alan boş", true);
        };
        let ad: String = a.ad.into();
        let part = a.deger.split('\n').map(|s| Line { text: s.trim_end_matches('\r').chars().collect(), cr: false }).collect();
        if ed::set_clip_sureli(part, arch::ticks() + PANO) {
            self.soyle(&format!("{ad} kopyalandı; {} saniye sonra panodan silinir", PANO / 1000), false);
        } else {
            self.soyle("Bellek yetmiyor", true);
        }
    }

    /// `false`: pencere kapansın.
    fn tus(&mut self, k: u32) -> bool {
        let (kod, ctrl) = (k & 0x1F_FFFF, k & CTRL != 0);
        let harf = char::from_u32(kod).filter(|c| !ctrl && *c >= ' ' && kod < 0x1F_0000);
        if self.kasa.is_none() {
            match kod {
                27 => return false,
                10 if !self.parola.is_empty() => self.coz(),
                8 => _ = self.parola.pop(),
                _ => if let Some(c) = harf && self.parola.chars().count() < EN_COK {
                    // Büyürken taşınmasın: baştan yer ayrılır.
                    if self.parola.capacity() == 0 {
                        self.parola.reserve_exact(EN_COK * 4);
                    }
                    self.parola.push(c);
                    self.mesaj.clear();
                },
            }
            return true;
        }
        if ctrl {
            match char::from_u32(kod).map(|c| c.to_ascii_lowercase()) {
                Some('l') => self.kilitle("Kilitlendi"),
                Some('b') => self.kopyala(|a| a.ad == "Kullanıcı adı"),
                Some('c') => self.kopyala(|a| a.ad == "Parola"),
                Some('u') => self.kopyala(|a| a.ad == "Adres"),
                _ => {}
            }
            return true;
        }
        let say = self.kayit().map_or(0, |k| alanlar(k).len());
        if let Some(n) = self.alan {
            match kod {
                27 | 9 => (self.alan, self.acik) = (None, None),
                UP => self.alan = Some(n.saturating_sub(1)),
                DOWN => self.alan = Some((n + 1).min(say.saturating_sub(1))),
                PGUP => self.kay -= 200,
                PGDN => self.kay += 200,
                32 => self.acik = if self.acik == Some(n) { None } else { Some(n) },
                10 => {
                    let ad = self.kayit().map(|k| String::from(alanlar(k)[n].ad)).unwrap_or_default();
                    self.kopyala(|a| a.ad == ad);
                }
                _ => {}
            }
            return true;
        }
        match kod {
            27 if self.ara.is_empty() => return false,
            27 => {
                self.ara.clear();
                self.suz();
            }
            10 | 9 if say > 0 => self.alan = Some(0),
            UP => self.sectir(self.sec.saturating_sub(1)),
            DOWN => self.sectir(self.sec + 1),
            HOME => self.sectir(0),
            END => self.sectir(usize::MAX),
            PGUP => self.sectir(self.sec.saturating_sub(8)),
            PGDN => self.sectir(self.sec + 8),
            8 => {
                self.ara.pop();
                self.suz();
            }
            _ => if let Some(c) = harf && self.ara.len() < 60 {
                self.ara.push(c);
                self.suz();
            },
        }
        true
    }

    fn tikla(&mut self, x: i64, y: i64) {
        let (w, h) = boyut();
        if self.kasa.is_none() || !(UST..h - ALT).contains(&y) {
            return;
        }
        if x < sol(w) {
            let n = self.ilk + ((y - UST) / SATIR) as usize;
            if n < self.liste.len() {
                self.sectir(n);
            }
        } else if let Some(n) = self.yer.iter().position(|alt| y < *alt) {
            // İlk tıklama seçer; gizli alanda ikincisi gösterir ya da örter.
            if self.alan == Some(n) {
                self.acik = if self.acik == Some(n) { None } else { Some(n) };
            }
            self.alan = Some(n);
        }
    }

    fn ciz(&mut self) {
        let (w, h) = boyut();
        let l = &mut cur().layer;
        l.rect(0, 0, w, h, GROUND);
        if self.kasa.is_some() {
            self.liste_ciz(l, w, h);
            self.kayit_ciz(l, w, h);
        } else {
            self.kilit_ciz(l, w, h);
        }
        let ad = self.kasa.as_ref().map(|k| k.ad.as_str()).filter(|a| !a.is_empty()).unwrap_or("Kasa");
        l.rect(0, 0, w, UST, BAR);
        l.rect(0, h - ALT, w, ALT, BAR);
        let baslik = if self.ara.is_empty() { tek_satir(ad) } else { tek_satir(&format!("Ara: {}_", self.ara)) };
        yaz(l, 12, 6, w * 2 / 3, 18, &baslik, BAR_TEXT);
        if self.kasa.is_some() {
            yaz(l, w - 100, 9, 92, 14, &format!("{} kayıt", self.liste.len()), BAR_TEXT);
        }
        let alt = if self.kasa.is_none() {
            "Enter: aç  ·  Esc: kapat"
        } else if !self.mesaj.is_empty() {
            &self.mesaj
        } else if self.alan.is_some() {
            "Yukarı Aşağı: alan  ·  Enter: kopyala  ·  Boşluk: göster, ört  ·  Esc: listeye dön"
        } else {
            "Yaz: ara  ·  Enter: alanlar  ·  Ctrl+C parola, Ctrl+B kullanıcı adı kopyala  ·  Ctrl+L kilitle"
        };
        yaz(l, 12, h - ALT + 3, w - 24, 13, &tek_satir(alt), BAR_TEXT);
        pencere::flip();
    }

    fn kilit_ciz(&self, l: &mut Layer, w: i64, h: i64) {
        let en = (w - 80).min(440);
        let (x, y) = ((w - en) / 2, (UST + (h - UST - ALT) / 2 - 120).max(UST + 10));
        yazi::gizli(l, [x, y, en, 32], "Kasa", HEAD, true);
        if !hstd::fs::is_file(&self.yol) {
            let s = format!("{} yok.\n\nKeePassXC ile KDBX 4 biçiminde bir kasa oluştur, dosyayı /Home/Kasa.kdbx olarak koy. Telefondan ya da başka bilgisayardan almak için: paylas", self.yol);
            yazi::gizli(l, [x, y + 56, en, 16], &s, TEXT, true);
            return;
        }
        yazi::gizli(l, [x, y + 48, en, 14], &self.yol, gfx::ton(TEXT, 10), true);
        let k = y + 84;
        l.rect(x, k, en, 44, gfx::ton(TEXT, 1));
        l.rect(x, k + 42, en, 2, VURGU);
        let n = self.parola.chars().count() as i64;
        if n == 0 {
            yaz(l, x + 14, k + 11, en, 16, "Ana parola", gfx::ton(TEXT, 8));
        }
        let sigan = (en - 28) / 14;
        for i in 0..n.min(sigan) {
            l.rect(x + 14 + i * 14, k + 18, 8, 8, TEXT);
        }
        if n > 0 && n < sigan {
            l.rect(x + 14 + n * 14, k + 12, 2, 20, VURGU);
        }
        if !self.mesaj.is_empty() {
            let c = if self.kotu { VURGU } else { TEXT };
            yazi::gizli(l, [x, k + 58, en, 15], &self.mesaj, c, true);
        }
    }

    fn liste_ciz(&mut self, l: &mut Layer, w: i64, h: i64) {
        let en = sol(w);
        let sigan = ((h - UST - ALT) / SATIR).max(1) as usize;
        self.ilk = self.ilk.min(self.sec).max((self.sec + 1).saturating_sub(sigan));
        let Some(kasa) = &self.kasa else { return };
        for (i, no) in self.liste.iter().enumerate().skip(self.ilk).take(sigan + 1) {
            let (k, y) = (&kasa.kayitlar[*no], UST + (i - self.ilk) as i64 * SATIR);
            if i == self.sec {
                l.rect(0, y, en, SATIR, gfx::ton(TEXT, if self.alan.is_none() { 2 } else { 1 }));
                l.rect(0, y, 3, SATIR, VURGU);
            }
            let baslik = if k.baslik.is_empty() { "(adsız)" } else { &k.baslik };
            let ikinci = if k.kullanici.is_empty() { &k.adres } else { &*k.kullanici };
            yaz(l, 14, y + if ikinci.is_empty() { 11 } else { 3 }, en - 20, 16, &tek_satir(baslik), TEXT);
            yaz(l, 14, y + 23, en - 20, 12, &tek_satir(ikinci), gfx::ton(TEXT, 10));
        }
        if self.liste.is_empty() {
            yaz(l, 14, UST + 14, en - 20, 15, if self.ara.is_empty() { "Kasa boş." } else { "Bulunamadı." }, TEXT);
        }
        l.rect(en, UST, 1, h - UST - ALT, gfx::ton(TEXT, 3));
    }

    fn kayit_ciz(&mut self, l: &mut Layer, w: i64, h: i64) {
        self.kay = self.kay.min(self.boy - (h - UST - ALT)).max(0);
        let (bas, en) = (UST - self.kay, w - sol(w) - 36);
        let (x, mut y) = (sol(w) + 20, bas + 10);
        let mut yer = Vec::new();
        let mut gorunsun = None;
        if let Some(k) = self.kayit() {
            y += yaz(l, x, y, en, 24, if k.baslik.is_empty() { "(adsız)" } else { &k.baslik }, HEAD);
            if !k.grup.is_empty() {
                y += yaz(l, x, y, en, 13, &k.grup, gfx::ton(TEXT, 10));
            }
            y += 8;
            for (n, a) in alanlar(k).iter().enumerate() {
                let (ust, acik) = (y, !a.gizli || self.acik == Some(n));
                // Zemin yazıdan önce çizilir; boyu için önce ölçülür.
                let boy = if acik { deger(l, x, y, en, a, false) } else { 22 } + 30;
                if self.alan == Some(n) {
                    l.rect(x - 12, y, en + 20, boy, gfx::ton(TEXT, 1));
                    l.rect(x - 12, y, 3, boy, VURGU);
                    gorunsun = Some((ust - bas, boy));
                }
                yaz(l, x, y + 5, en, 12, a.ad, VURGU);
                if acik {
                    deger(l, x, y + 22, en, a, true);
                } else {
                    // Uzunluğu da belli etmez.
                    (0..10).for_each(|i| l.rect(x + i * 13, y + 28, 7, 7, gfx::ton(TEXT, 9)));
                }
                y += boy + 4;
                yer.push(y);
            }
        }
        self.boy = y - bas + 10;
        self.yer = yer;
        // Seçilen alan ekran dışındaysa kaydırılır ve yeniden çizilir. Ekrandan uzun alanın başı görünür.
        if let Some((ust, boy)) = gorunsun.filter(|_| core::mem::take(&mut cur().resized)) {
            let sigan = h - UST - ALT;
            let kay = if ust < self.kay || boy > sigan { ust } else { self.kay.max(ust + boy - sigan) };
            if kay != self.kay {
                self.kay = kay;
                l.rect(sol(w) + 1, UST, w, h - UST - ALT, GROUND);
                self.kayit_ciz(l, w, h);
            }
        }
    }
}

fn yaz(l: &mut Layer, x: i64, y: i64, en: i64, boy: i64, s: &str, renk: u8) -> i64 {
    yazi::gizli(l, [x, y, en, boy], s, renk, false) as i64
}

/// Alanın değerini yazar, boyunu verir. Parolalar l, I ve 1 ayrılsın diye nokta yazısıyladır.
fn deger(l: &mut Layer, x: i64, y: i64, en: i64, a: &Alan, ciz: bool) -> i64 {
    if !a.gizli || a.ad == "Not" {
        return yaz(l, x, y, en, 16, a.deger, if ciz { TEXT } else { gfx::TRANSPARENT });
    }
    let sigan = (en / 16).max(1);
    let mut n = 0;
    let mut eksik = false;
    for c in a.deger.chars().filter(|c| *c >= ' ') {
        eksik |= c != '?' && gfx::glyph(c) == b'?';
        if ciz {
            l.harf2(x + n % sigan * 16, y + 3 + n / sigan * 20, c, TEXT);
        }
        n += 1;
    }
    let boy = (n + sigan - 1) / sigan * 20 + 4;
    let not = "? ile gösterilen harf bu yazıda yok; kopyalayınca doğrusu gelir.";
    if eksik { boy + yaz(l, x, y + boy, en, 12, not, if ciz { VURGU } else { gfx::TRANSPARENT }) } else { boy }
}

fn boyut() -> (i64, i64) {
    let (w, h) = cur().size();
    (w as i64, h as i64)
}

/// Listenin eni.
fn sol(w: i64) -> i64 {
    (w * 2 / 5).clamp(160, 340)
}

/// Pencerenin görevi; dönünce pencere kapanır.
pub fn run() {
    heap::SIL.store(true, Relaxed);
    {
        let mut p = Pencere { yol: bul(), ..Pencere::default() };
        pencere::set_full(cur(), true);
        dongu(&mut p);
    }
    // Son görüntü kapanan pencerenin katmanlarında kalmasın.
    let (w, h) = boyut();
    cur().layer.rect(0, 0, w.max(gfx::w() as i64), h.max(gfx::h() as i64), GROUND);
    pencere::flip();
    heap::SIL.store(false, Relaxed);
}

fn dongu(p: &mut Pencere) {
    let (mut kirli, mut son, mut basili) = (true, arch::ticks(), cur().buttons);
    loop {
        let w = cur();
        if w.closing() {
            return;
        }
        w.take_break(); // kesilecek program yok
        while let Some(k) = cur().keys.pop_front() {
            (kirli, son) = (true, arch::ticks());
            if !p.tus(k) || cur().closing() {
                return;
            }
            // Seçim değişmiş olabilir: görünür yere kaydırılsın.
            cur().resized = true;
        }
        let w = cur();
        let b = w.buttons;
        if b & 1 != 0 && basili & 1 == 0 {
            let (x, y) = w.mouse();
            p.tikla(x, y);
            (kirli, son) = (true, arch::ticks());
        }
        basili = b;
        let by = w.take_wheel() as i64;
        if by != 0 {
            (kirli, son) = (true, arch::ticks());
            if w.mouse().0 < sol(boyut().0) && p.kasa.is_some() {
                p.sectir(p.sec.saturating_add_signed(by as isize));
            } else {
                p.kay += by * 48;
            }
        }
        if p.kasa.is_some() && arch::ticks() - son >= BOSTA {
            p.kilitle("Beş dakika dokunulmadı, kasa kilitlendi");
            kirli = true;
        }
        if core::mem::take(&mut kirli) | cur().resized {
            p.ciz();
            cur().resized = false;
        }
        gorev::sleep_until(if p.kasa.is_some() { son + BOSTA } else { u64::MAX });
    }
}
