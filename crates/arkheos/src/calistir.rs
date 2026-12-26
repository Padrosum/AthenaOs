//! Ağacı yürütür.
use crate::agac::*;
use crate::ayristir;
use crate::deger::{self, Deger, Hata};
use crate::sozcuk::sade;
use crate::{Konak, Parca, yerlesik};
use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// Bundan az yığın kalınca özyineleme durur.
pub const YIGIN_AZ: usize = 160 << 10;
/// Bir seferde sorulmadan ayrılabilecek bellek.
const KUCUK: usize = 4096;

pub enum Cikis {
    Hata(Box<Hata>),
    Dur,
    Gec,
    Don(Deger),
    Cik(i64),
}
pub type R<T> = Result<T, Cikis>;

impl From<Hata> for Cikis {
    fn from(h: Hata) -> Self {
        Cikis::Hata(Box::new(h))
    }
}

pub fn olmaz<T>(p: u32, m: impl Into<String>) -> R<T> {
    Err(Hata::yerde(p, m).into())
}

pub(crate) struct Kaynak {
    pub ad: String,
    pub metin: Rc<str>,
    pub taban: usize,
}

#[derive(Debug)]
pub enum Sonuc {
    /// Kabukta son deyimin değeri (gösterilecek biçimde).
    Bitti(Option<String>),
    /// `çık`.
    Cik(i64),
    Hata(Hata),
}

pub struct Yorumcu<'k> {
    pub(crate) konak: &'k mut dyn Konak,
    pub(crate) adlar: Vec<Rc<str>>,
    harita: BTreeMap<Rc<str>, Ad>,
    genel: Vec<Option<Deger>>,
    pub(crate) degiskenler: BTreeSet<Ad>,
    pub(crate) islevler: Vec<Option<Rc<Islev>>>,
    /// Sistem işlevinin `YERLESIK`teki sırası.
    yerlesik: Vec<Option<u16>>,
    yigin: Vec<Option<Deger>>,
    taban: usize,
    son: Deger,
    adim: u32,
    pub(crate) kaynaklar: Vec<Kaynak>,
}

impl<'k> Yorumcu<'k> {
    pub fn yeni(konak: &'k mut dyn Konak, argumanlar: &[String]) -> Self {
        let mut y = Yorumcu {
            konak,
            adlar: Vec::new(),
            harita: BTreeMap::new(),
            genel: Vec::new(),
            degiskenler: BTreeSet::new(),
            islevler: Vec::new(),
            yerlesik: Vec::new(),
            yigin: Vec::new(),
            taban: 0,
            son: Deger::Bos,
            adim: 0,
            kaynaklar: Vec::new(),
        };
        let a = y.ad_no("argümanlar");
        y.degiskenler.insert(a);
        y.genel[a as usize] = Some(Deger::liste(argumanlar.iter().map(|a| Deger::metin(a.as_str())).collect()));
        y
    }

    /// Dosyayı bulur (uzantısı yazılmayabilir) ve çalıştırır.
    pub fn dosya(&mut self, yol: &str) -> Sonuc {
        match self.yukle(yol, None) {
            Ok(Some(k)) => self.kaynak(k),
            Ok(None) => Sonuc::Bitti(None),
            Err(m) => Sonuc::Hata(Hata::yeni(m)),
        }
    }

    /// Kabuk satırı; değişkenler ve işlevler sonraki satıra kalır.
    pub fn satir(&mut self, metin: &str) -> Sonuc {
        let k = self.kaynak_ekle("<kabuk>".into(), metin.into());
        self.kaynak(k)
    }

    pub fn metin(&mut self, ad: &str, metin: &str) -> Sonuc {
        let k = self.kaynak_ekle(ad.into(), metin.into());
        self.kaynak(k)
    }

    fn kaynak(&mut self, k: usize) -> Sonuc {
        let p = match ayristir::program(self, k) {
            Ok(p) => p,
            Err(h) => return Sonuc::Hata(h),
        };
        self.yigin.clear();
        self.yigin.resize(p.yer as usize, None);
        (self.taban, self.son) = (0, Deger::Bos);
        let r = self.govde(&p.govde);
        self.yigin.clear();
        let son = core::mem::replace(&mut self.son, Deger::Bos);
        match r {
            Ok(()) if p.son_ifade && !matches!(son, Deger::Bos) => {
                let mut s = String::new();
                match self.kaynak_yaz(&mut s, &son) {
                    Ok(()) => Sonuc::Bitti(Some(s)),
                    Err(Cikis::Hata(h)) => Sonuc::Hata(*h),
                    Err(_) => Sonuc::Bitti(None),
                }
            }
            Ok(()) | Err(Cikis::Dur | Cikis::Gec | Cikis::Don(_)) => Sonuc::Bitti(None),
            Err(Cikis::Cik(n)) => Sonuc::Cik(n),
            Err(Cikis::Hata(h)) => Sonuc::Hata(*h),
        }
    }

    /// Kabukta kesilen satırdan sonra yeniden başlanır.
    pub fn kesme_bitti(&mut self) {
        self.konak.surdur();
    }

    // ---- Kaynaklar ve hata yazısı

    fn kaynak_ekle(&mut self, ad: String, metin: Rc<str>) -> usize {
        let taban = self.kaynaklar.last().map_or(0, |k| k.taban + k.metin.len() + 1);
        self.kaynaklar.push(Kaynak { ad, metin, taban });
        self.kaynaklar.len() - 1
    }

    /// `kullan` ve komut satırı için; dosya zaten yüklendiyse `None`.
    pub(crate) fn yukle(&mut self, ad: &str, kimden: Option<usize>) -> Result<Option<usize>, String> {
        let klasor = kimden.and_then(|k| self.kaynaklar[k].ad.rsplit_once('/')).map(|k| k.0);
        let yol = match klasor {
            Some(k) if !ad.starts_with('/') => format!("{k}/{ad}"),
            _ => ad.into(),
        };
        let uzantili = format!("{yol}.motorice");
        let yol = if self.konak.tur(&yol) != Some(false) && self.konak.tur(&uzantili) == Some(false) { uzantili } else { yol };
        match self.konak.tur(&yol) {
            Some(false) => {}
            Some(true) => return Err(format!("Bu bir klasör, betik değil: {yol}")),
            None => return Err(format!("Betik yok: {yol}")),
        }
        let yol = self.konak.tam_yol(&yol);
        if self.kaynaklar.iter().any(|k| k.ad == yol) {
            return Ok(None);
        }
        let v = self.konak.oku(&yol)?;
        let metin = String::from_utf8(v).map_err(|_| format!("UTF-8 metin değil: {yol}"))?;
        Ok(Some(self.kaynak_ekle(yol, metin.into())))
    }

    /// Hatanın yeri: dosya, satır, bayt sütunu (ikisi de 1'den) ve satırın metni.
    pub fn yeri(&self, h: &Hata) -> Option<(&str, usize, usize, &str)> {
        let p = h.yer? as usize;
        let k = self.kaynaklar.iter().rev().find(|k| k.taban <= p)?;
        let i = k.metin.floor_char_boundary(p - k.taban);
        let once = &k.metin[..i];
        let bas = once.rfind('\n').map_or(0, |i| i + 1);
        let satir = k.metin[bas..].split('\n').next().unwrap_or("");
        Some((&k.ad, 1 + once.matches('\n').count(), 1 + once.len() - bas, satir))
    }

    /// Kullanıcıya gösterilecek hata: ileti, satır, işaret ve ipucu.
    pub fn hata_yazisi(&self, h: &Hata) -> String {
        let mut s = format!("Hata: {}\n", h.mesaj);
        if let Some((dosya, satir, sutun, metin)) = self.yeri(h) {
            let no = satir.to_string();
            let sutun = 1 + metin[..(sutun - 1).min(metin.len())].chars().count();
            // Uzun satırın yalnız hatanın çevresi gösterilir.
            let atla = sutun.saturating_sub(50);
            let parca: String = metin.chars().skip(atla).take(70).map(|c| if c == '\t' { ' ' } else { c }).collect();
            let bos = " ".repeat(no.len());
            s += &format!("{bos} --> {dosya}, satır {satir}\n{no} | {parca}\n{bos} | {}^\n", " ".repeat(sutun - 1 - atla));
        }
        if let Some(i) = &h.ipucu {
            s += &format!("İpucu: {i}\n");
        }
        s
    }

    // ---- Adlar

    pub(crate) fn no(&self, ad: &str) -> Option<Ad> {
        self.harita.get(ad).copied()
    }
    pub(crate) fn ad_no(&mut self, ad: &str) -> Ad {
        if let Some(n) = self.no(ad) {
            return n;
        }
        let (n, r): (Ad, Rc<str>) = (self.adlar.len() as Ad, ad.into());
        self.adlar.push(r.clone());
        self.harita.insert(r, n);
        self.genel.push(None);
        self.islevler.push(None);
        self.yerlesik.push(yerlesik::bul(ad));
        n
    }
    pub(crate) fn ad_no_yer(&mut self, kaynak: usize, b: usize, s: usize) -> Ad {
        let m = self.kaynaklar[kaynak].metin.clone();
        self.ad_no(&m[b..s])
    }
    pub(crate) fn islev_mi(&self, ad: Ad) -> bool {
        self.islevler[ad as usize].is_some() || self.yerlesik[ad as usize].is_some()
    }

    fn tanimsiz(&self, p: u32, ad: Ad, islev: bool) -> Cikis {
        let isim = &*self.adlar[ad as usize];
        if self.degiskenler.contains(&ad) && !islev {
            return Hata::yerde(p, format!("`{isim}` değişkenine daha değer verilmedi")).into();
        }
        let ne = if islev { "işlev" } else { "değişken ya da işlev" };
        let mut h = Hata::yerde(p, format!("`{isim}` diye bir {ne} yok"));
        let adaylar = || {
            let bizim = (0..self.adlar.len()).filter(|i| self.islevler[*i].is_some() || self.genel[*i].is_some() && !islev);
            bizim.map(|i| &*self.adlar[i]).chain(yerlesik::YERLESIK.iter().map(|y| y.ad))
        };
        let s = sade(isim);
        if let Some(a) = adaylar().find(|a| sade(a) == s).or_else(|| metin::oneri::yakin(isim, adaylar())) {
            h = h.ipucu(match yerlesik::bul(a) {
                Some(i) => format!("Şunu mu demek istedin: {}", yerlesik::YERLESIK[i as usize].imza),
                None => format!("Şunu mu demek istedin: {a}"),
            });
        } else if !islev {
            h = h.ipucu(format!("Metin yazmak için tırnak kullan: \"{isim}\""));
        }
        h.into()
    }

    // ---- Bellek ve sıra

    /// `n` baytlık yer yoksa hata.
    pub(crate) fn yer(&self, p: u32, n: usize) -> R<()> {
        if n > KUCUK && !self.konak.yer(n) { olmaz(p, "Bellek yetmiyor") } else { Ok(()) }
    }
    pub(crate) fn liste_yeri(&self, p: u32, n: usize) -> R<()> {
        self.yer(p, n.saturating_mul(2 * size_of::<Deger>()))
    }
    pub(crate) fn adim(&mut self, p: u32) -> R<()> {
        self.adim = self.adim.wrapping_add(1);
        if !self.adim.is_multiple_of(64) {
            return Ok(());
        }
        self.kes(p)
    }
    pub(crate) fn kes(&mut self, p: u32) -> R<()> {
        if self.konak.kesildi() {
            return Err(Hata { kesildi: true, ..Hata::yerde(p, "Betik kesildi") }.into());
        }
        if self.konak.yer(64 << 10) { Ok(()) } else { olmaz(p, "Bellek yetmiyor") }
    }

    /// Belleği denetleyerek ekler.
    pub(crate) fn ekle(&self, p: u32, s: &mut String, y: &str) -> R<()> {
        let n = s.len() + y.len();
        if n > s.capacity() {
            self.yer(p, 2 * n)?;
        }
        s.push_str(y);
        Ok(())
    }
    pub(crate) fn deger_ekle(&self, p: u32, s: &mut String, d: &Deger) -> R<()> {
        match d {
            Deger::Metin(m) => self.ekle(p, s, m),
            d => self.kaynak_yaz(s, d).map_err(|c| match c {
                Cikis::Hata(h) => Hata { yer: Some(p), ..*h }.into(),
                c => c,
            }),
        }
    }
    fn kaynak_yaz(&self, s: &mut String, d: &Deger) -> R<()> {
        struct Yazan<'a, 'b, 'k>(&'a Yorumcu<'k>, &'b mut String);
        impl core::fmt::Write for Yazan<'_, '_, '_> {
            fn write_str(&mut self, y: &str) -> core::fmt::Result {
                self.0.ekle(0, self.1, y).map_err(|_| core::fmt::Error)
            }
        }
        d.kaynak(&mut Yazan(self, s)).map_err(|_| Hata::yeni("Bellek yetmiyor").into())
    }

    // ---- Deyimler

    fn govde(&mut self, g: &[Deyim]) -> R<()> {
        for d in g {
            self.deyim(d)?;
        }
        Ok(())
    }

    fn deyim(&mut self, d: &Deyim) -> R<()> {
        self.adim(d.p)?;
        self.son = Deger::Bos;
        match &d.i {
            Is::Ifade(e) => self.son = self.ifade(e)?,
            Is::Ata(h, islec, e) => self.ata(d.p, h, *islec, e)?,
            Is::Eger(kollar, yoksa) => {
                for (k, g) in kollar {
                    if self.ifade(k)?.dogru() {
                        return self.govde(g);
                    }
                }
                self.govde(yoksa)?;
            }
            Is::Iken(k, g) => {
                while self.ifade(k)?.dogru() {
                    self.adim(d.p)?;
                    if self.tur(g)? {
                        break;
                    }
                }
                self.son = Deger::Bos;
            }
            Is::Her(ad, l, g) => {
                let l = self.ifade(l)?;
                self.her(d.p, ad, l, g)?;
                self.son = Deger::Bos;
            }
            Is::Dene(a, ad, b) => match self.govde(a) {
                Err(Cikis::Hata(h)) if !h.kesildi => {
                    if let Some(k) = ad {
                        self.koy(*k, Deger::metin(h.mesaj));
                    }
                    self.govde(b)?;
                }
                r => r?,
            },
            Is::Dondur(e) => {
                let v = e.as_ref().map_or(Ok(Deger::Bos), |e| self.ifade(e))?;
                return Err(Cikis::Don(v));
            }
            Is::Dur => return Err(Cikis::Dur),
            Is::Gec => return Err(Cikis::Gec),
        }
        Ok(())
    }

    /// Döngünün bir turu; `dur` geldiyse `true`.
    fn tur(&mut self, g: &[Deyim]) -> R<bool> {
        match self.govde(g) {
            Ok(()) | Err(Cikis::Gec) => Ok(false),
            Err(Cikis::Dur) => Ok(true),
            Err(c) => Err(c),
        }
    }

    fn her(&mut self, p: u32, ad: &[Kok], l: Deger, g: &[Deyim]) -> R<()> {
        // İki değişkende ilki listede sıra, sözlükte anahtardır.
        let n = match &l {
            Deger::Liste(l) => l.v.len(),
            Deger::Sozluk(s) => s.v.len(),
            Deger::Aralik(a, b) => yerlesik::aralik_boyu(*a, *b),
            Deger::Metin(_) => {
                return Err(Hata::yerde(p, "`her` metni gezmez").ipucu("metin.satırlar, metin.böl ya da metin.harfler kullan").into());
            }
            d => return olmaz(p, format!("`her` liste, sözlük ya da aralık ister; bu {}", d.tur())),
        };
        for i in 0..n {
            self.adim(p)?;
            let (a, b) = match &l {
                Deger::Liste(l) => (Deger::Tam(i as i64), l.v[i].clone()),
                Deger::Sozluk(s) => (Deger::Metin(s.v[i].0.clone()), s.v[i].1.clone()),
                Deger::Aralik(a, _) => (Deger::Tam(i as i64), Deger::Tam(a + i as i64)),
                _ => break,
            };
            match ad {
                [x] => self.koy(*x, if matches!(l, Deger::Sozluk(_)) { a } else { b }),
                [x, y, ..] => {
                    self.koy(*x, a);
                    self.koy(*y, b);
                }
                [] => {}
            }
            if self.tur(g)? {
                break;
            }
        }
        Ok(())
    }

    fn koy(&mut self, k: Kok, d: Deger) {
        *self.kok(k) = Some(d);
    }
    fn kok(&mut self, k: Kok) -> &mut Option<Deger> {
        match k {
            Kok::Yerel(y) => &mut self.yigin[self.taban + y as usize],
            Kok::Genel(a) => &mut self.genel[a as usize],
        }
    }

    fn ata(&mut self, p: u32, h: &Hedef, islec: Option<Islec>, e: &Dugum) -> R<()> {
        let mut yeni = self.ifade(e)?;
        if h.yol.is_empty() {
            if let Some(i) = islec {
                let Some(eski) = self.kok(h.kok).take() else { return Err(self.tanimsiz(p, h.ad, false)) };
                let r = self.islem(p, i, &eski, &yeni);
                // Hatada eski değer yerinde kalır.
                yeni = match r {
                    Ok(y) => y,
                    Err(c) => {
                        self.koy(h.kok, eski);
                        return Err(c);
                    }
                };
            }
            self.koy(h.kok, yeni);
            return Ok(());
        }
        let mut yol = self.yol(h)?;
        if let Some(i) = islec {
            let mut d = self.kok(h.kok).clone().ok_or_else(|| self.tanimsiz(p, h.ad, false))?;
            for (k, y) in &yol {
                d = self.dizin(*y, &d, k)?;
            }
            yeni = self.islem(p, i, &d, &yeni)?;
        }
        let Some((son, sp)) = yol.pop() else { return Ok(()) };
        self.degistir(h, &yol, yeni.derin(), move |y, d| y.koy_dizin(sp, d, &son, yeni))
    }

    fn yol(&mut self, h: &Hedef) -> R<Vec<(Deger, u32)>> {
        let mut v = Vec::new();
        for k in &h.yol {
            v.push((self.ifade(k)?, k.p));
        }
        Ok(v)
    }

    /// Hedefteki değeri yerinde değiştirir; paylaşılan parçalar önce kopyalanır.
    fn degistir<T>(&mut self, h: &Hedef, yol: &[(Deger, u32)], derin: u16, f: impl FnOnce(&Self, &mut Deger) -> R<T>) -> R<T> {
        let p = h.yol.first().map_or(0, |d| d.p);
        if usize::from(derin) + yol.len() + 1 > usize::from(deger::DERIN) {
            return olmaz(p, "Liste ya da sözlük çok iç içe");
        }
        let Some(mut kok) = self.kok(h.kok).take() else { return Err(self.tanimsiz(p, h.ad, false)) };
        let r = self.in_yolda(&mut kok, yol, f);
        self.koy(h.kok, kok);
        r
    }
    fn in_yolda<T>(&self, d: &mut Deger, yol: &[(Deger, u32)], f: impl FnOnce(&Self, &mut Deger) -> R<T>) -> R<T> {
        let Some(((k, p), kalan)) = yol.split_first() else { return f(self, d) };
        self.ayri(*p, d)?;
        match d {
            Deger::Liste(l) => {
                let i = sira(*p, k, l.v.len())?.ok_or_else(|| Cikis::from(Hata::yerde(*p, format!("Listede {k}. sıra yok"))))?;
                let l = Rc::make_mut(l);
                let r = self.in_yolda(&mut l.v[i], kalan, f)?;
                l.derin = l.derin.max(l.v[i].derin() + 1);
                Ok(r)
            }
            Deger::Sozluk(s) => {
                let k = anahtar(*p, k)?;
                let s = Rc::make_mut(s);
                let Some(ic) = s.al_mut(&k) else { return olmaz(*p, format!("Sözlükte `{k}` yok")) };
                let r = self.in_yolda(ic, kalan, f)?;
                let n = ic.derin() + 1;
                s.derin = s.derin.max(n);
                Ok(r)
            }
            d => olmaz(*p, format!("Bu {}; içine girilemez", d.tur())),
        }
    }
    /// Paylaşılan liste birazdan kopyalanacak; belleği sorulur.
    pub(crate) fn ayri(&self, p: u32, d: &Deger) -> R<()> {
        match d {
            Deger::Liste(l) if Rc::strong_count(l) > 1 => self.liste_yeri(p, l.v.len()),
            Deger::Sozluk(s) if Rc::strong_count(s) > 1 => self.liste_yeri(p, s.v.len() * 4),
            _ => Ok(()),
        }
    }

    pub(crate) fn koy_dizin(&self, p: u32, d: &mut Deger, k: &Deger, yeni: Deger) -> R<()> {
        self.ayri(p, d)?;
        match d {
            Deger::Liste(l) => {
                let Some(i) = sira(p, k, l.v.len())? else {
                    return Err(Hata::yerde(p, format!("Listede {k}. sıra yok, {} öğe var", l.v.len())).ipucu("Sona eklemek için liste.ekle(x)").into());
                };
                let l = Rc::make_mut(l);
                l.derin = l.derin.max(yeni.derin() + 1);
                l.v[i] = yeni;
            }
            Deger::Sozluk(s) => {
                let k = anahtar(p, k)?;
                self.liste_yeri(p, 4 * (s.v.len() == s.v.capacity()) as usize * s.v.len())?;
                Rc::make_mut(s).koy(k, yeni);
            }
            d => return olmaz(p, format!("Bu {}; içine değer konamaz", d.tur())),
        }
        Ok(())
    }

    // ---- İfadeler

    fn derinlik(&self, p: u32) -> R<()> {
        if self.konak.yigin() < YIGIN_AZ { olmaz(p, "İşlevler çok iç içe çağrıldı; sonsuz özyineleme olabilir") } else { Ok(()) }
    }

    pub(crate) fn ifade(&mut self, e: &Dugum) -> R<Deger> {
        let p = e.p;
        Ok(match &e.i {
            Ifade::Sabit(d) => d.clone(),
            Ifade::Yerel(y) => match &self.yigin[self.taban + *y as usize] {
                Some(d) => d.clone(),
                None => return olmaz(p, "Bu değişkene daha değer verilmedi"),
            },
            Ifade::Ad(a) => match &self.genel[*a as usize] {
                Some(d) => d.clone(),
                None if self.islev_mi(*a) => return self.cagir(p, *a, Vec::new(), None),
                None => return Err(self.tanimsiz(p, *a, false)),
            },
            Ifade::Metin(b) => {
                self.derinlik(p)?;
                let mut s = String::new();
                for b in b {
                    match b {
                        Bolum::Yazi(y) => self.ekle(p, &mut s, y)?,
                        Bolum::Deger(d) => {
                            let d = self.ifade(d)?;
                            self.deger_ekle(p, &mut s, &d)?;
                        }
                    }
                }
                Deger::metin(s)
            }
            Ifade::Liste(v) => {
                self.derinlik(p)?;
                let mut out = Vec::new();
                for e in v {
                    out.push(self.ifade(e)?);
                }
                self.kurulan(p, Deger::liste(out))?
            }
            Ifade::Sozluk(v) => {
                self.derinlik(p)?;
                let mut s = deger::Sozluk::default();
                for (k, e) in v {
                    let kp = k.p;
                    let k = self.ifade(k)?;
                    s.koy(anahtar(kp, &k)?, self.ifade(e)?);
                }
                self.kurulan(p, Deger::Sozluk(Rc::new(s)))?
            }
            Ifade::Cagri { ad, arg, blok } => {
                self.derinlik(p)?;
                let mut v = Vec::with_capacity(arg.len());
                for a in arg {
                    v.push(self.ifade(a)?);
                }
                return self.cagir(p, *ad, v, blok.as_deref());
            }
            Ifade::Alan(n, ad) => {
                self.derinlik(p)?;
                let n = self.ifade(n)?;
                let isim = &self.adlar[*ad as usize];
                if let Deger::Sozluk(s) = &n {
                    if let Some(d) = s.al(isim) {
                        return Ok(d.clone());
                    }
                    if !self.islev_mi(*ad) {
                        let mut h = Hata::yerde(p, format!("Sözlükte `{isim}` yok"));
                        let k = s.v.iter().map(|k| &*k.0);
                        if let Some(y) = k.clone().find(|k| sade(k) == sade(isim)).or_else(|| metin::oneri::yakin(isim, k)) {
                            h = h.ipucu(format!("Şunu mu demek istedin: .{y}"));
                        }
                        return Err(h.into());
                    }
                }
                return self.cagir(p, *ad, Vec::from([n]), None);
            }
            Ifade::Degistir { hedef, ekle, arg } => {
                self.derinlik(p)?;
                let mut v = Vec::new();
                for a in arg {
                    v.push(self.ifade(a)?);
                }
                let imza = if *ekle { "liste.ekle(x)" } else { "liste.çıkar(sıra) ya da sözlük.çıkar(anahtar)" };
                let Some(x) = v.pop().filter(|_| v.is_empty()) else {
                    return Err(Hata::yerde(p, "Bir değer gerekiyor").ipucu(format!("Kullanım: {imza}")).into());
                };
                let yol = self.yol(hedef)?;
                let ekle = *ekle;
                return self.degistir(hedef, &yol, x.derin(), |y, d| {
                    if ekle { yerlesik::ekle(y, p, d, x).map(|_| Deger::Bos) } else { yerlesik::cikar(y, p, d, &x) }
                });
            }
            Ifade::Dizin(n, k) => {
                let (n, i) = (self.ifade(n)?, self.ifade(k)?);
                return self.dizin(p, &n, &i);
            }
            Ifade::Eksi(e) => match self.ifade(e)? {
                Deger::Tam(n) => match n.checked_neg() {
                    Some(n) => Deger::Tam(n),
                    None => return olmaz(p, "Sayı çok büyük"),
                },
                Deger::Ondalik(f) => Deger::Ondalik(-f),
                d => return olmaz(p, format!("`-` sayı ister; bu {}", d.tur())),
            },
            Ifade::Degil(e) => Deger::Mantik(!self.ifade(e)?.dogru()),
            Ifade::Ve(a, b) => {
                let a = self.ifade(a)?;
                if a.dogru() { self.ifade(b)? } else { a }
            }
            Ifade::Veya(a, b) => {
                let a = self.ifade(a)?;
                if a.dogru() { a } else { self.ifade(b)? }
            }
            Ifade::Ikili(i, a, b) => {
                let (a, b) = (self.ifade(a)?, self.ifade(b)?);
                return self.islem(p, *i, &a, &b);
            }
            Ifade::Kabuk(b, yakala) => {
                self.derinlik(p)?;
                let mut v = Vec::new();
                for b in b {
                    v.push(match b {
                        Bolum::Yazi(y) => Parca { metin: String::from(&**y), deger: false },
                        Bolum::Deger(d) => {
                            let d = self.ifade(d)?;
                            let mut metin = String::new();
                            self.deger_ekle(p, &mut metin, &d)?;
                            Parca { metin, deger: true }
                        }
                    });
                }
                let r = self.konak.kabuk(&v, *yakala);
                self.kes(p)?;
                match r {
                    Ok(s) if *yakala => Deger::metin(s.strip_suffix('\n').unwrap_or(&s)),
                    Ok(_) => Deger::Bos,
                    Err(m) => return olmaz(p, m),
                }
            }
        })
    }

    fn kurulan(&self, p: u32, d: Deger) -> R<Deger> {
        if d.derin() > deger::DERIN { olmaz(p, "Liste ya da sözlük çok iç içe") } else { Ok(d) }
    }

    pub(crate) fn dizin(&mut self, p: u32, n: &Deger, k: &Deger) -> R<Deger> {
        let yok = Deger::Bos;
        Ok(match n {
            Deger::Liste(l) => match k {
                Deger::Aralik(..) => {
                    let (a, b) = dilim(k, l.v.len());
                    self.liste_yeri(p, b - a)?;
                    Deger::liste(l.v[a..b].to_vec())
                }
                k => sira(p, k, l.v.len())?.map_or(yok, |i| l.v[i].clone()),
            },
            Deger::Metin(m) => {
                let n = m.chars().count();
                let (a, b) = match k {
                    Deger::Aralik(..) => dilim(k, n),
                    k => match sira(p, k, n)? {
                        Some(i) => (i, i + 1),
                        None => return Ok(yok),
                    },
                };
                self.yer(p, m.len())?;
                Deger::metin(m.chars().skip(a).take(b - a).collect::<String>())
            }
            Deger::Sozluk(s) => s.al(&anahtar(p, k)?).cloned().unwrap_or(yok),
            d => return olmaz(p, format!("[ ] liste, sözlük ya da metin ister; bu {}", d.tur())),
        })
    }

    pub(crate) fn islem(&mut self, p: u32, i: Islec, a: &Deger, b: &Deger) -> R<Deger> {
        use Deger::{Liste, Mantik, Metin, Ondalik, Tam};
        use Islec::*;
        let buyuk = || Cikis::from(Hata::yerde(p, "Sonuç sayıya sığmıyor, çok büyük"));
        match i {
            Esit => return Ok(Mantik(a.esit(b))),
            Farkli => return Ok(Mantik(!a.esit(b))),
            Kucuk | KucukEsit | Buyuk | BuyukEsit => {
                let Some(s) = a.sirala(b) else {
                    return olmaz(p, format!("{} ile {} karşılaştırılamaz", a.tur(), b.tur()));
                };
                return Ok(Mantik(match i {
                    Kucuk => s.is_lt(),
                    KucukEsit => s.is_le(),
                    Buyuk => s.is_gt(),
                    _ => s.is_ge(),
                }));
            }
            Aralik => {
                return match (a, b) {
                    (Tam(a), Tam(b)) => Ok(Deger::Aralik(*a, *b)),
                    _ => olmaz(p, "`..` iki tam sayı ister: 1..10"),
                };
            }
            _ => {}
        }
        match (i, a, b) {
            (Topla, Metin(x), Metin(y)) => {
                self.yer(p, 2 * (x.len() + y.len()))?;
                let mut s = String::with_capacity(x.len() + y.len());
                s += x;
                s += y;
                return Ok(Deger::metin(s));
            }
            (Topla, Liste(x), Liste(y)) => {
                self.liste_yeri(p, x.v.len() + y.v.len())?;
                return Ok(Deger::liste(x.v.iter().chain(&y.v).cloned().collect()));
            }
            (Topla, Metin(_), _) | (Topla, _, Metin(_)) => {
                return Err(Hata::yerde(p, format!("{} ile {} toplanmaz", a.tur(), b.tur()))
                    .ipucu("Metnin içine değer koymak için: \"toplam #{x}\"")
                    .into());
            }
            (Carp, Metin(m), Tam(n)) => {
                let n = usize::try_from(*n).unwrap_or(0);
                self.yer(p, m.len().saturating_mul(n).saturating_mul(2))?;
                return Ok(Deger::metin(m.repeat(n)));
            }
            _ => {}
        }
        let isaret = match i {
            Topla => "+",
            Cikar => "-",
            Carp => "*",
            Bol => "/",
            TamBol => "//",
            Kalan => "%",
            _ => "**",
        };
        let (Some(x), Some(y)) = (a.sayi(), b.sayi()) else {
            return olmaz(p, format!("`{isaret}` iki sayı ister; bunlar {} ve {}", a.tur(), b.tur()));
        };
        if matches!(i, Bol | TamBol | Kalan) && y == 0.0 {
            return olmaz(p, "Sıfıra bölünmez");
        }
        if let (Tam(x), Tam(y)) = (a, b) {
            // Aşağı yuvarlayan bölme: -7 // 2 = -4, -7 % 2 = 1.
            let kalan = |x: i64, y: i64| x.checked_rem(y).map(|k| if k != 0 && (k < 0) != (y < 0) { k + y } else { k });
            let r = match i {
                Topla => x.checked_add(*y),
                Cikar => x.checked_sub(*y),
                Carp => x.checked_mul(*y),
                Bol if x.checked_rem(*y) == Some(0) => x.checked_div(*y),
                Bol => return Ok(Ondalik(*x as f64 / *y as f64)),
                TamBol => x.checked_div(*y).map(|b| if x % y != 0 && (*x < 0) != (*y < 0) { b - 1 } else { b }),
                Kalan => Some(kalan(*x, *y).unwrap_or(0)),
                Us if *y >= 0 => u32::try_from(*y).ok().and_then(|y| x.checked_pow(y)),
                _ => {
                    let f = libm::pow(*x as f64, *y as f64);
                    return if f.is_finite() { Ok(Ondalik(f)) } else { Err(buyuk()) };
                }
            };
            return r.map(Tam).ok_or_else(buyuk);
        }
        let f = match i {
            Topla => x + y,
            Cikar => x - y,
            Carp => x * y,
            Bol => x / y,
            TamBol => libm::floor(x / y),
            Kalan => x - y * libm::floor(x / y),
            _ => libm::pow(x, y),
        };
        if f.is_finite() { Ok(Ondalik(f)) } else { Err(buyuk()) }
    }

    // ---- Çağrılar

    fn cagir(&mut self, p: u32, ad: Ad, arg: Vec<Deger>, blok: Option<&Blok>) -> R<Deger> {
        self.derinlik(p)?;
        self.adim(p)?;
        if let Some(i) = self.islevler[ad as usize].clone() {
            if blok.is_some() {
                return olmaz(p, "Betikte yazılan işlev `yap` bloğu almaz");
            }
            return self.islev(p, &i, arg);
        }
        let Some(n) = self.yerlesik[ad as usize] else { return Err(self.tanimsiz(p, ad, true)) };
        yerlesik::cagir(self, p, n, arg, blok)
    }

    fn islev(&mut self, p: u32, i: &Islev, arg: Vec<Deger>) -> R<Deger> {
        let n = arg.len();
        let en_az = i.param.iter().filter(|p| p.1.is_none()).count();
        if n < en_az || n > i.param.len() {
            let par: Vec<&str> = i.param.iter().map(|p| &*self.adlar[p.0 as usize]).collect();
            let isim = &self.adlar[i.ad as usize];
            return Err(Hata::yerde(p, format!("`{isim}` {} değer ister, {n} verildi", if en_az == par.len() { en_az.to_string() } else { format!("{en_az}-{}", par.len()) }))
                .ipucu(format!("Kullanım: {isim}({})", par.join(", ")))
                .into());
        }
        let eski = self.taban;
        let yeni = self.yigin.len();
        self.liste_yeri(p, yeni + i.yer as usize)?;
        self.yigin.extend(arg.into_iter().map(Some));
        self.yigin.resize(yeni + i.yer as usize, None);
        self.taban = yeni;
        let mut r = Ok(());
        for (y, par) in i.param.iter().enumerate().skip(n) {
            match par.1.as_ref().map(|e| self.ifade(e)) {
                Some(Ok(d)) => self.koy(Kok::Yerel(y as u16), d),
                Some(Err(c)) => {
                    r = Err(c);
                    break;
                }
                None => {}
            }
        }
        self.son = Deger::Bos;
        let r = r.and_then(|_| self.govde(&i.govde));
        self.yigin.truncate(yeni);
        self.taban = eski;
        match r {
            Ok(()) => Ok(core::mem::replace(&mut self.son, Deger::Bos)),
            Err(Cikis::Don(d)) => Ok(d),
            Err(c) => Err(c),
        }
    }

    /// Bloğu bir kez çalıştırır. `dur` hata yolundan `Cikis::Dur` olarak çıkar.
    pub(crate) fn blok(&mut self, p: u32, b: &Blok, arg: &[Deger]) -> R<Deger> {
        self.derinlik(p)?;
        self.adim(p)?;
        for (i, y) in b.param.iter().enumerate() {
            self.koy(Kok::Yerel(*y), arg.get(i).cloned().unwrap_or(Deger::Bos));
        }
        self.son = Deger::Bos;
        match self.govde(&b.govde) {
            Ok(()) => Ok(core::mem::replace(&mut self.son, Deger::Bos)),
            Err(Cikis::Gec) => Ok(Deger::Bos),
            Err(c) => Err(c),
        }
    }
}

/// Listedeki yer; eksi sayı sondan sayar. Yoksa `None`.
pub fn sira(p: u32, k: &Deger, n: usize) -> R<Option<usize>> {
    let Deger::Tam(i) = k else { return olmaz(p, format!("Sıra tam sayı olur; bu {}", k.tur())) };
    let i = if *i < 0 { *i + n as i64 } else { *i };
    Ok(usize::try_from(i).ok().filter(|i| *i < n))
}
/// `1..3` dilimi, iki ucu da içinde; dışarı taşan kısım atılır.
fn dilim(k: &Deger, n: usize) -> (usize, usize) {
    let Deger::Aralik(a, b) = k else { return (0, 0) };
    let uc = |i: i64| if i < 0 { i + n as i64 } else { i };
    let a = uc(*a).clamp(0, n as i64) as usize;
    let b = uc(*b).saturating_add(1).clamp(a as i64, n as i64) as usize;
    (a, b)
}
/// Sözlük anahtarı metindir; sayı metne çevrilir.
pub fn anahtar(p: u32, k: &Deger) -> R<Rc<str>> {
    match k {
        Deger::Metin(m) => Ok(m.clone()),
        Deger::Tam(n) => Ok(n.to_string().into()),
        k => olmaz(p, format!("Sözlük anahtarı metin ya da tam sayı olur; bu {}", k.tur())),
    }
}
