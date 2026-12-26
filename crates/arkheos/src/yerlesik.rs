//! Sistemle gelen işlevler. `x.f(y)` ile `f(x, y)` aynıdır.
use crate::Konak;
use crate::agac::Blok;
use crate::calistir::{Cikis, R, Yorumcu, anahtar, olmaz, sira};
use crate::deger::{self, Deger, Hata};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

pub struct Yerlesik {
    pub ad: &'static str,
    pub imza: &'static str,
    en_az: u8,
    en_cok: u8,
    /// 0 blok almaz, 1 alabilir, 2 ister.
    blok: u8,
}

const fn y(ad: &'static str, imza: &'static str, en_az: u8, en_cok: u8, blok: u8) -> Yerlesik {
    Yerlesik { ad, imza, en_az, en_cok, blok }
}

/// Başvuru sayfası (`/Doc/Arkheos.DD`) her imzayı içerir; sınama denetler.
pub static YERLESIK: [Yerlesik; 72] = [
    // Yazma ve sorma
    y("yaz", "yaz x, y, ...", 0, 255, 0),
    y("yaz_bitişik", "yaz_bitişik x, y, ...", 1, 255, 0),
    y("sor", "sor(soru)", 0, 1, 0),
    // Değerler
    y("tür", "tür(x)", 1, 1, 0),
    y("sayıya", "metin.sayıya", 1, 1, 0),
    y("yazıya", "x.yazıya", 1, 1, 0),
    // Sayılar
    y("yuvarla", "sayı.yuvarla(basamak)", 1, 2, 0),
    y("mutlak", "sayı.mutlak", 1, 1, 0),
    y("karekök", "sayı.karekök", 1, 1, 0),
    y("rastgele", "rastgele(1, 6)", 2, 2, 0),
    y("kere", "sayı.kere yap |i| ... son", 1, 1, 2),
    // Metin
    y("boy", "x.boy", 1, 1, 0),
    y("büyük", "metin.büyük", 1, 1, 0),
    y("küçük", "metin.küçük", 1, 1, 0),
    y("kırp", "metin.kırp", 1, 1, 0),
    y("böl", "metin.böl(ayraç)", 1, 2, 0),
    y("satırlar", "metin.satırlar", 1, 1, 0),
    y("harfler", "metin.harfler", 1, 1, 0),
    y("içerir", "x.içerir(y)", 2, 2, 0),
    y("başlar", "metin.başlar(y)", 2, 2, 0),
    y("biter", "metin.biter(y)", 2, 2, 0),
    y("değiştir", "metin.değiştir(eski, yeni)", 3, 3, 0),
    y("doldur", "x.doldur(genişlik)", 2, 2, 0),
    // Liste ve sözlük
    y("ekle", "liste.ekle(x)", 2, 2, 0),
    y("çıkar", "liste.çıkar(sıra)", 2, 2, 0),
    y("say", "liste.say", 1, 1, 0),
    y("ilk", "liste.ilk(kaç)", 1, 2, 0),
    y("son", "liste.son(kaç)", 1, 2, 0),
    y("sırala", "liste.sırala", 1, 1, 1),
    y("ters", "liste.ters", 1, 1, 0),
    y("benzersiz", "liste.benzersiz", 1, 1, 0),
    y("topla", "liste.topla", 1, 1, 0),
    y("en_büyük", "liste.en_büyük", 1, 1, 0),
    y("en_küçük", "liste.en_küçük", 1, 1, 0),
    y("birleştir", "liste.birleştir(ayraç)", 1, 2, 0),
    y("içeren", "liste.içeren(metin)", 2, 2, 0),
    y("içermeyen", "liste.içermeyen(metin)", 2, 2, 0),
    y("seç", "liste.seç yap |x| ... son", 1, 1, 2),
    y("dönüştür", "liste.dönüştür yap |x| ... son", 1, 1, 2),
    y("bul", "liste.bul yap |x| ... son", 1, 1, 2),
    y("anahtarlar", "sözlük.anahtarlar", 1, 1, 0),
    y("değerler", "sözlük.değerler", 1, 1, 0),
    // Dosyalar
    y("oku", "oku(yol)", 1, 1, 0),
    y("kaydet", "kaydet(veri, yol)", 2, 2, 0),
    y("sonuna_ekle", "sonuna_ekle(veri, yol)", 2, 2, 0),
    y("dosyalar", "dosyalar(yol)", 0, 1, 0),
    y("tüm_dosyalar", "tüm_dosyalar(yol)", 0, 1, 0),
    y("klasörler", "klasörler(yol)", 0, 1, 0),
    y("var_mı", "var_mı(yol)", 1, 1, 0),
    y("klasör_mü", "klasör_mü(yol)", 1, 1, 0),
    y("kopyala", "kopyala(yol, yeni_yol)", 2, 2, 0),
    y("taşı", "taşı(yol, yeni_yol)", 2, 2, 0),
    y("sil", "sil(yol)", 1, 1, 0),
    y("klasör_aç", "klasör_aç(yol)", 1, 1, 0),
    y("neredeyim", "neredeyim", 0, 0, 0),
    y("klasöre_gir", "klasöre_gir(yol)", 1, 1, 0),
    // Zaman ve sistem
    y("tarih", "tarih", 0, 0, 0),
    y("saat", "saat", 0, 0, 0),
    y("şimdi", "şimdi", 0, 0, 0),
    y("bekle", "bekle(saniye)", 1, 1, 0),
    y("indir", "indir(adres)", 1, 1, 0),
    y("çık", "çık(kod)", 0, 1, 0),
    y("hata", "hata(ileti)", 1, 1, 0),
    // Kabukta yardım
    y("işlevler", "işlevler", 0, 0, 0),
    y("tam_sayı_mı", "x.tam_sayı_mı", 1, 1, 0),
    y("boş_mu", "x.boş_mu", 1, 1, 0),
    y("ortalama", "liste.ortalama", 1, 1, 0),
    y("sırası", "x.sırası(y)", 2, 2, 0),
    y("dosya_adı", "yol.dosya_adı", 1, 1, 0),
    y("uzantı", "yol.uzantı", 1, 1, 0),
    y("klasörü", "yol.klasörü", 1, 1, 0),
    y("tam_yol", "yol.tam_yol", 1, 1, 0),
];

pub fn bul(ad: &str) -> Option<u16> {
    YERLESIK.iter().position(|y| y.ad == ad).map(|i| i as u16)
}

pub fn aralik_boyu(a: i64, b: i64) -> usize {
    if b < a { 0 } else { usize::try_from(b.wrapping_sub(a) as u64).unwrap_or(usize::MAX).saturating_add(1) }
}

struct C<'a, 'k> {
    y: &'a mut Yorumcu<'k>,
    p: u32,
    ad: &'static Yerlesik,
}

type Ogeler = Vec<Deger>;

/// Listenin sonuna ya da sözlüğe `{...}` ekler.
pub fn ekle(y: &Yorumcu, p: u32, d: &mut Deger, x: Deger) -> R<()> {
    y.ayri(p, d)?;
    match (d, x) {
        (Deger::Liste(l), x) => {
            if l.v.len() == l.v.capacity() {
                y.liste_yeri(p, l.v.len())?;
            }
            let l = Rc::make_mut(l);
            l.derin = l.derin.max(x.derin() + 1);
            l.v.push(x);
            Ok(())
        }
        (Deger::Sozluk(s), Deger::Sozluk(x)) => {
            y.liste_yeri(p, 4 * (s.v.len() + x.v.len()))?;
            let s = Rc::make_mut(s);
            x.v.iter().for_each(|(k, d)| s.koy(k.clone(), d.clone()));
            Ok(())
        }
        (Deger::Sozluk(_), _) => Err(Hata::yerde(p, "Sözlüğe sözlük eklenir").ipucu("s[\"ad\"] = değer").into()),
        (d, _) => Err(Hata::yerde(p, format!("`ekle` liste ister; bu {}", d.tur())).ipucu("Kullanım: liste.ekle(x)").into()),
    }
}

/// Çıkarılan değeri döndürür; yoksa `boş`.
pub fn cikar(y: &Yorumcu, p: u32, d: &mut Deger, k: &Deger) -> R<Deger> {
    y.ayri(p, d)?;
    match d {
        Deger::Liste(l) => match sira(p, k, l.v.len())? {
            Some(i) => Ok(Rc::make_mut(l).v.remove(i)),
            None => Ok(Deger::Bos),
        },
        Deger::Sozluk(s) => {
            let k = anahtar(p, k)?;
            Ok(Rc::make_mut(s).cikar(&k).unwrap_or(Deger::Bos))
        }
        d => olmaz(p, format!("`çıkar` liste ya da sözlük ister; bu {}", d.tur())),
    }
}

pub fn cagir(y: &mut Yorumcu, p: u32, n: u16, arg: Vec<Deger>, blok: Option<&Blok>) -> R<Deger> {
    let ad = &YERLESIK[n as usize];
    let kullanim = |m: String| Err(Hata::yerde(p, m).ipucu(format!("Kullanım: {}", ad.imza)).into());
    let v = arg.len();
    if v < ad.en_az as usize || v > ad.en_cok as usize {
        return kullanim(format!("`{}`: {}", ad.ad, if v < ad.en_az as usize { "değer eksik" } else { "fazla değer verildi" }));
    }
    match (ad.blok, blok) {
        (0, Some(_)) => return kullanim(format!("`{}` blok almaz", ad.ad)),
        (2, None) => return kullanim(format!("`{}` bir `yap` bloğu ister", ad.ad)),
        _ => {}
    }
    C { y, p, ad }.calis(arg, blok)
}

impl C<'_, '_> {
    fn olmaz<T>(&self, m: impl Into<String>) -> R<T> {
        olmaz(self.p, m)
    }
    fn tur<T>(&self, ne: &str, d: &Deger) -> R<T> {
        Err(Hata::yerde(self.p, format!("`{}` {ne} ister; bu {}", self.ad.ad, d.tur())).ipucu(format!("Kullanım: {}", self.ad.imza)).into())
    }
    fn is<T>(&self, r: crate::Is<T>) -> R<T> {
        r.or_else(|m| self.olmaz(m))
    }
    fn konak(&mut self) -> &mut dyn Konak {
        &mut *self.y.konak
    }

    fn metin(&self, d: &Deger) -> R<Rc<str>> {
        if let Deger::Metin(m) = d { Ok(m.clone()) } else { self.tur("metin", d) }
    }
    fn tam(&self, d: &Deger) -> R<i64> {
        if let Deger::Tam(n) = d { Ok(*n) } else { self.tur("tam sayı", d) }
    }
    fn kac(&self, d: &Deger) -> R<usize> {
        Ok(usize::try_from(self.tam(d)?).unwrap_or(0))
    }
    fn sayi(&self, d: &Deger) -> R<f64> {
        d.sayi().map_or_else(|| self.tur("sayı", d), Ok)
    }
    fn liste(&self, d: &Deger) -> R<Ogeler> {
        match d {
            Deger::Liste(l) => {
                self.y.liste_yeri(self.p, l.v.len())?;
                Ok(l.v.clone())
            }
            Deger::Aralik(a, b) => {
                let n = aralik_boyu(*a, *b);
                self.y.liste_yeri(self.p, n)?;
                Ok((0..n).map(|i| Deger::Tam(a + i as i64)).collect())
            }
            // Metin borularda satır satır işlenir.
            Deger::Metin(m) => self.satirlar(m),
            d => self.tur("liste", d),
        }
    }
    fn satirlar(&self, m: &str) -> R<Ogeler> {
        self.parcala(m, m.lines())
    }
    fn parcala<'s>(&self, m: &str, i: impl Iterator<Item = &'s str> + Clone) -> R<Ogeler> {
        self.y.yer(self.p, m.len() * 2 + i.clone().count().saturating_mul(80))?;
        Ok(i.map(Deger::metin).collect())
    }
    fn yazisi(&self, d: &Deger) -> R<String> {
        let mut s = String::new();
        self.y.deger_ekle(self.p, &mut s, d)?;
        Ok(s)
    }
    fn yeni_metin(&self, boy: usize, f: impl FnOnce() -> String) -> R<Deger> {
        self.y.yer(self.p, boy.saturating_mul(4))?;
        Ok(Deger::metin(f()))
    }
    fn oku(&mut self, yol: &str) -> R<String> {
        let v = self.y.konak.oku(yol);
        let v = self.is(v)?;
        String::from_utf8(v).or_else(|_| self.olmaz(format!("UTF-8 metin değil: {yol}")))
    }

    fn sirala(&mut self, v: Ogeler, blok: Option<&Blok>) -> R<Ogeler> {
        let mut a = Vec::with_capacity(v.len());
        for d in v {
            let k = match blok {
                Some(b) => self.y.blok(self.p, b, core::slice::from_ref(&d))?,
                None => d.clone(),
            };
            a.push((k, d));
        }
        if let Some(w) = a.windows(2).find(|w| w[0].0.sirala(&w[1].0).is_none()) {
            return self.olmaz(format!("{} ile {} sıralanamaz; hepsi sayı ya da hepsi metin olmalı", w[0].0.tur(), w[1].0.tur()));
        }
        // Büyük tam sayılar küsuratlıyla karışınca sıra tutarsız olmasın: hepsi küsuratlı sayılır.
        if a.iter().any(|a| matches!(a.0, Deger::Ondalik(_))) {
            a.sort_by(|a, b| a.0.sayi().unwrap_or(0.0).total_cmp(&b.0.sayi().unwrap_or(0.0)));
        } else {
            a.sort_by(|a, b| a.0.sirala(&b.0).unwrap_or(core::cmp::Ordering::Equal));
        }
        Ok(a.into_iter().map(|a| a.1).collect())
    }

    /// Klasördeki ya da `*.txt` gibi kalıba uyan girdiler.
    fn girdiler(&mut self, yol: Option<&Deger>, klasor: bool, hepsi: bool) -> R<Deger> {
        let yol = yol.map_or(Ok(".".into()), |d| self.metin(d))?;
        let (kok, kalip) = match yol.rsplit_once('/') {
            _ if !yol.contains(['*', '?']) => (&*yol, None),
            Some((k, a)) => (if k.is_empty() { "/" } else { k }, Some(a)),
            None => (".", Some(&*yol)),
        };
        if kok.contains(['*', '?']) {
            return self.olmaz("`*` yalnız yolun son bölümünde olur");
        }
        let mut sirada = Vec::from([self.konak().tam_yol(kok)]);
        let mut out = Vec::new();
        while let Some(k) = sirada.pop() {
            self.y.kes(self.p)?;
            let liste = self.konak().listele(&k);
            let liste = self.is(liste)?;
            let mut alt = Vec::new();
            for g in liste {
                let tam = format!("{}/{}", k.trim_end_matches('/'), g.ad);
                if g.klasor == klasor && kalip.is_none_or(|k| uyar(k, &g.ad)) {
                    self.y.liste_yeri(self.p, out.len() + 64)?;
                    out.push(Deger::sozluk([
                        ("ad", Deger::metin(g.ad.as_str())),
                        ("yol", Deger::metin(tam.as_str())),
                        ("boy", Deger::Tam(g.boy as i64)),
                    ]));
                }
                if hepsi && g.klasor {
                    alt.push(tam);
                }
            }
            alt.reverse();
            sirada.extend(alt);
        }
        Ok(Deger::liste(out))
    }

    fn calis(mut self, arg: Vec<Deger>, blok: Option<&Blok>) -> R<Deger> {
        use Deger::*;
        let p = self.p;
        let a = arg.first().unwrap_or(&Bos);
        let b = arg.get(1);
        let mantik = |b| Ok(Mantik(b));
        match self.ad.ad {
            "yaz" | "yaz_bitişik" => {
                let mut s = String::new();
                for (i, d) in arg.iter().enumerate() {
                    if i > 0 {
                        s.push(' ');
                    }
                    self.y.deger_ekle(p, &mut s, d)?;
                }
                if self.ad.ad == "yaz" {
                    s.push('\n');
                }
                self.konak().yaz(&s);
                Ok(Bos)
            }
            "sor" => {
                if !arg.is_empty() {
                    let s = self.yazisi(a)?;
                    self.konak().yaz(&s);
                }
                let s = self.konak().satir();
                self.y.kes(p)?;
                Ok(s.map_or(Bos, Deger::metin))
            }
            "tür" => Ok(Deger::metin(a.tur())),
            "sayıya" => Ok(match a {
                Metin(m) => sayi_oku(m),
                Tam(_) | Ondalik(_) => a.clone(),
                d => return self.tur("metin", d),
            }),
            "yazıya" => Ok(Deger::metin(self.yazisi(a)?)),
            "tam_sayı_mı" => mantik(matches!(a, Tam(_))),
            "boş_mu" => mantik(match a {
                Bos => true,
                Metin(m) => m.trim().is_empty(),
                Liste(l) => l.v.is_empty(),
                Sozluk(s) => s.v.is_empty(),
                _ => false,
            }),

            "yuvarla" => {
                let n = b.map_or(Ok(0), |b| self.tam(b))?.clamp(0, 15) as i32;
                if let Tam(_) = a {
                    return Ok(a.clone());
                }
                let us = libm::pow(10.0, n as f64);
                let f = self.sayi(a)?;
                let r = libm::round(f * us) / us;
                Ok(if n == 0 && r.abs() < 9e15 { Tam(r as i64) } else if r.is_finite() { Ondalik(r) } else { Ondalik(f) })
            }
            "mutlak" => match a {
                Tam(n) => n.checked_abs().map_or_else(|| self.olmaz("Sayı çok büyük"), |n| Ok(Tam(n))),
                d => Ok(Ondalik(self.sayi(d)?.abs())),
            },
            "karekök" => {
                let f = self.sayi(a)?;
                if f < 0.0 {
                    return self.olmaz("Eksi sayının karekökü yok");
                }
                let k = libm::sqrt(f);
                Ok(if matches!(a, Tam(_)) && libm::floor(k) == k { Tam(k as i64) } else { Ondalik(k) })
            }
            "rastgele" => {
                let (x, y) = (self.tam(a)?, self.tam(b.unwrap_or(&Bos))?);
                if y < x {
                    return self.olmaz("İlk sayı ikinciden büyük olamaz");
                }
                let n = (y.wrapping_sub(x) as u64).wrapping_add(1);
                let r = self.konak().rastgele();
                Ok(Tam(x.wrapping_add(if n == 0 { r } else { r % n } as i64)))
            }
            "kere" => {
                let n = self.tam(a)?;
                for i in 1..=n {
                    match self.y.blok(p, blok.unwrap(), &[Tam(i)]) {
                        Err(Cikis::Dur) => break,
                        r => r?,
                    };
                }
                Ok(Bos)
            }

            "boy" | "say" => Ok(Tam(match a {
                Metin(m) => m.chars().count(),
                Liste(l) => l.v.len(),
                Sozluk(s) => s.v.len(),
                Aralik(x, y) => aralik_boyu(*x, *y),
                d => return self.tur("metin, liste ya da sözlük", d),
            } as i64)),
            "büyük" => {
                let m = self.metin(a)?;
                self.yeni_metin(m.len(), || deger::buyuk(&m))
            }
            "küçük" => {
                let m = self.metin(a)?;
                self.yeni_metin(m.len(), || deger::kucuk(&m))
            }
            "kırp" => Ok(Deger::metin(self.metin(a)?.trim())),
            "böl" => {
                let m = self.metin(a)?;
                Ok(Deger::liste(match b {
                    None => self.parcala(&m, m.split_whitespace())?,
                    Some(b) => match &*self.metin(b)? {
                        "" => return self.olmaz("Ayraç boş olamaz; harflere ayırmak için metin.harfler"),
                        a => self.parcala(&m, m.split(a))?,
                    },
                }))
            }
            "satırlar" => Ok(Deger::liste(self.satirlar(&*self.metin(a)?)?)),
            "harfler" => {
                let m = self.metin(a)?;
                self.y.yer(p, m.len().saturating_mul(80))?;
                Ok(Deger::liste(m.chars().map(|c| Deger::metin(c.encode_utf8(&mut [0; 4]) as &str)).collect()))
            }
            "içerir" => {
                let b = b.unwrap_or(&Bos);
                mantik(match a {
                    Metin(m) => m.contains(&*self.metin(b)?),
                    Liste(l) => l.v.iter().any(|d| d.esit(b)),
                    Sozluk(s) => s.al(&anahtar(p, b)?).is_some(),
                    Aralik(x, y) => matches!(b, Tam(n) if x <= n && n <= y),
                    d => return self.tur("metin, liste ya da sözlük", d),
                })
            }
            "başlar" => mantik(self.metin(a)?.starts_with(&*self.metin(b.unwrap_or(&Bos))?)),
            "biter" => mantik(self.metin(a)?.ends_with(&*self.metin(b.unwrap_or(&Bos))?)),
            "değiştir" => {
                let (m, e, y) = (self.metin(a)?, self.metin(&arg[1])?, self.yazisi(&arg[2])?);
                if e.is_empty() {
                    return self.olmaz("Aranan metin boş olamaz");
                }
                let n = m.matches(&*e).count();
                self.yeni_metin(m.len() + n.saturating_mul(y.len()), || m.replace(&*e, &y))
            }
            "doldur" => {
                let mut s = self.yazisi(a)?;
                let n = self.kac(b.unwrap_or(&Bos))?;
                let bos = n.saturating_sub(s.chars().count());
                self.y.yer(p, bos)?;
                let bosluk = " ".repeat(bos);
                // Sayılar sağa yaslanır.
                if a.sayi().is_some() { s.insert_str(0, &bosluk) } else { s += &bosluk }
                Ok(Deger::metin(s))
            }

            // Değişkende yerinde değiştirir (`Ifade::Degistir`); burada kopyayı döndürür.
            "ekle" => {
                let mut d = a.clone();
                if usize::from(arg[1].derin()) + 1 > usize::from(deger::DERIN) {
                    return self.olmaz("Liste çok iç içe");
                }
                ekle(self.y, p, &mut d, arg[1].clone())?;
                Ok(d)
            }
            "çıkar" => {
                let mut d = a.clone();
                cikar(self.y, p, &mut d, &arg[1])?;
                Ok(d)
            }
            "ilk" | "son" => {
                let ilk = self.ad.ad == "ilk";
                if let (Metin(m), Some(b)) = (a, b)
                    && !m.contains('\n')
                {
                    let (n, k) = (m.chars().count(), self.kac(b)?);
                    let atla = if ilk { 0 } else { n.saturating_sub(k) };
                    return Ok(Deger::metin(m.chars().skip(atla).take(k).collect::<String>()));
                }
                let mut v = self.liste(a)?;
                let Some(b) = b else {
                    return Ok(if ilk { v.into_iter().next() } else { v.pop() }.unwrap_or(Bos));
                };
                let k = self.kac(b)?.min(v.len());
                Ok(Deger::liste(if ilk {
                    v.truncate(k);
                    v
                } else {
                    v.split_off(v.len() - k)
                }))
            }
            "sırala" => {
                let v = self.liste(a)?;
                Ok(Deger::liste(self.sirala(v, blok)?))
            }
            "ters" => {
                if let Metin(m) = a
                    && !m.contains('\n')
                {
                    return Ok(Deger::metin(m.chars().rev().collect::<String>()));
                }
                let mut v = self.liste(a)?;
                v.reverse();
                Ok(Deger::liste(v))
            }
            "benzersiz" => {
                let mut out: Ogeler = Vec::new();
                let mut var = alloc::collections::BTreeSet::new();
                for d in self.liste(a)? {
                    self.y.adim(p)?;
                    let mut k = String::new();
                    _ = d.kaynak(&mut k);
                    if var.insert(k) {
                        out.push(d);
                    }
                }
                Ok(Deger::liste(out))
            }
            "topla" | "ortalama" => {
                let v = self.liste(a)?;
                let n = v.len() as i64;
                let mut t = Tam(0);
                for d in v {
                    self.sayi(&d)?;
                    t = self.y.islem(p, crate::agac::Islec::Topla, &t, &d)?;
                }
                if self.ad.ad == "topla" {
                    return Ok(t);
                }
                if n == 0 { Ok(Bos) } else { self.y.islem(p, crate::agac::Islec::Bol, &t, &Tam(n)) }
            }
            "en_büyük" | "en_küçük" => {
                let v = self.liste(a)?;
                let mut v = self.sirala(v, None)?;
                Ok(if self.ad.ad == "en_büyük" { v.pop() } else { v.into_iter().next() }.unwrap_or(Bos))
            }
            "birleştir" => {
                let ayrac = b.map_or(Ok("".into()), |b| self.metin(b))?;
                let mut s = String::new();
                for (i, d) in self.liste(a)?.iter().enumerate() {
                    if i > 0 {
                        self.y.ekle(p, &mut s, &ayrac)?;
                    }
                    self.y.deger_ekle(p, &mut s, d)?;
                }
                Ok(Deger::metin(s))
            }
            "içeren" | "içermeyen" => {
                let m = self.metin(b.unwrap_or(&Bos))?;
                let istenen = self.ad.ad == "içeren";
                let mut out = Vec::new();
                for d in self.liste(a)? {
                    let var = if let Metin(d) = &d { d.contains(&*m) } else { self.yazisi(&d)?.contains(&*m) };
                    if var == istenen {
                        out.push(d);
                    }
                }
                Ok(Deger::liste(out))
            }
            "seç" | "dönüştür" | "bul" => {
                let (blok, is) = (blok.unwrap(), self.ad.ad);
                // Sözlükte blok anahtarı ve değeri alır; `seç` yine sözlük verir.
                let sozluk = if let Sozluk(s) = a { Some(s.clone()) } else { None };
                let v = match &sozluk {
                    Some(s) => s.v.iter().map(|k| k.1.clone()).collect(),
                    None => self.liste(a)?,
                };
                let (mut out, mut sec) = (Vec::new(), deger::Sozluk::default());
                for (i, d) in v.into_iter().enumerate() {
                    let k = sozluk.as_ref().map(|s| s.v[i].0.clone());
                    let r = match &k {
                        Some(k) => self.y.blok(p, blok, &[Metin(k.clone()), d.clone()]),
                        None => self.y.blok(p, blok, &[d.clone(), Tam(i as i64)]),
                    };
                    let r = match r {
                        Err(Cikis::Dur) => break,
                        r => r?,
                    };
                    match (is, k) {
                        ("dönüştür", _) => out.push(r),
                        _ if !r.dogru() => {}
                        ("bul", None) => return Ok(d),
                        ("bul", Some(k)) => return Ok(Metin(k)),
                        (_, None) => out.push(d),
                        (_, Some(k)) => sec.koy(k, d),
                    }
                }
                match is {
                    "bul" => Ok(Bos),
                    "seç" if sozluk.is_some() => Ok(Sozluk(Rc::new(sec))),
                    _ => {
                        let d = Deger::liste(out);
                        if d.derin() > deger::DERIN { self.olmaz("Liste çok iç içe") } else { Ok(d) }
                    }
                }
            }
            "sırası" => {
                let b = b.unwrap_or(&Bos);
                let i = match a {
                    Metin(m) => {
                        let b = self.metin(b)?;
                        m.find(&*b).map(|i| m[..i].chars().count())
                    }
                    d => self.liste(d)?.iter().position(|d| d.esit(b)),
                };
                Ok(i.map_or(Bos, |i| Tam(i as i64)))
            }
            "anahtarlar" | "değerler" => {
                let Sozluk(s) = a else { return self.tur("sözlük", a) };
                self.y.liste_yeri(p, s.v.len())?;
                let k = self.ad.ad == "anahtarlar";
                Ok(Deger::liste(s.v.iter().map(|(a, d)| if k { Metin(a.clone()) } else { d.clone() }).collect()))
            }

            "oku" => {
                let yol = self.metin(a)?;
                Ok(Deger::metin(self.oku(&yol)?))
            }
            "kaydet" | "sonuna_ekle" => {
                let yol = self.metin(&arg[1])?;
                let mut s = String::new();
                if self.ad.ad == "sonuna_ekle" && self.konak().tur(&yol) == Some(false) {
                    s = self.oku(&yol)?;
                }
                match a {
                    // Liste satır satır yazılır.
                    Liste(l) => {
                        for d in &l.v {
                            self.y.deger_ekle(p, &mut s, d)?;
                            self.y.ekle(p, &mut s, "\n")?;
                        }
                    }
                    d => self.y.deger_ekle(p, &mut s, d)?,
                }
                let r = self.konak().kaydet(&yol, s.as_bytes());
                self.is(r)?;
                Ok(Bos)
            }
            "dosyalar" => self.girdiler(arg.first(), false, false),
            "tüm_dosyalar" => self.girdiler(arg.first(), false, true),
            "klasörler" => self.girdiler(arg.first(), true, false),
            "var_mı" => {
                let yol = self.metin(a)?;
                mantik(self.konak().tur(&yol).is_some())
            }
            "klasör_mü" => {
                let yol = self.metin(a)?;
                mantik(self.konak().tur(&yol) == Some(true))
            }
            "kopyala" | "taşı" => {
                let (e, y) = (self.metin(a)?, self.metin(&arg[1])?);
                // Hedef klasörse içine, aynı adla.
                let y = if self.konak().tur(&y) == Some(true) {
                    format!("{}/{}", y.trim_end_matches('/'), e.trim_end_matches('/').rsplit('/').next().unwrap_or(""))
                } else {
                    y.to_string()
                };
                let r = if self.ad.ad == "taşı" {
                    self.konak().tasi(&e, &y)
                } else if self.konak().tur(&e) == Some(true) {
                    Err(format!("`kopyala` yalnız dosya kopyalar, bu klasör: {e}"))
                } else {
                    let v = self.konak().oku(&e);
                    v.and_then(|v| self.konak().kaydet(&y, &v))
                };
                self.is(r)?;
                Ok(Bos)
            }
            "sil" => {
                let yol = self.metin(a)?;
                let r = self.konak().sil(&yol);
                self.is(r)?;
                Ok(Bos)
            }
            "klasör_aç" => {
                let yol = self.metin(a)?;
                let tam = self.konak().tam_yol(&yol);
                // Üst klasörler de açılır; var olan hata değildir.
                let mut ust = String::new();
                for ad in tam.split('/').filter(|a| !a.is_empty()) {
                    ust = format!("{ust}/{ad}");
                    let r = match self.konak().tur(&ust) {
                        Some(true) => Ok(()),
                        Some(false) => Err(format!("Bu adla bir dosya var: {ust}")),
                        None => self.konak().klasor_ac(&ust),
                    };
                    self.is(r)?;
                }
                Ok(Bos)
            }
            "neredeyim" => Ok(Deger::metin(self.konak().klasor())),
            "klasöre_gir" => {
                let yol = self.metin(a)?;
                let r = self.konak().gir(&yol);
                self.is(r)?;
                Ok(Bos)
            }
            "tam_yol" => {
                let yol = self.metin(a)?;
                Ok(Deger::metin(self.konak().tam_yol(&yol)))
            }
            "dosya_adı" => Ok(Deger::metin(self.metin(a)?.rsplit('/').next().unwrap_or(""))),
            "klasörü" => Ok(Deger::metin(match self.metin(a)?.rsplit_once('/') {
                Some(("", _)) => "/",
                Some((k, _)) => k,
                None => ".",
            })),
            "uzantı" => {
                let m = self.metin(a)?;
                let ad = m.rsplit('/').next().unwrap_or("");
                Ok(Deger::metin(ad.rsplit_once('.').filter(|(a, _)| !a.is_empty()).map_or("", |a| a.1)))
            }

            "tarih" | "saat" | "şimdi" => {
                let z = zaman(self.konak().simdi());
                let [yil, ay, gun, saat, dakika, saniye] = z;
                Ok(match self.ad.ad {
                    "tarih" => Deger::metin(format!("{gun:02}.{ay:02}.{yil}")),
                    "saat" => Deger::metin(format!("{saat:02}:{dakika:02}")),
                    _ => Deger::sozluk([
                        ("yıl", Tam(yil)),
                        ("ay", Tam(ay)),
                        ("gün", Tam(gun)),
                        ("saat", Tam(saat)),
                        ("dakika", Tam(dakika)),
                        ("saniye", Tam(saniye)),
                    ]),
                })
            }
            "bekle" => {
                let s = self.sayi(a)?;
                self.konak().bekle((s.clamp(0.0, 1e9) * 1000.0) as u64);
                self.y.kes(p)?;
                Ok(Bos)
            }
            "indir" => {
                let u = self.metin(a)?;
                let r = self.konak().indir(&u);
                self.y.kes(p)?;
                let v = self.is(r)?;
                self.y.yer(p, v.len() * 3)?;
                Ok(Deger::metin(String::from_utf8_lossy(&v)))
            }
            "çık" => Err(Cikis::Cik(if arg.is_empty() { 0 } else { self.tam(a)? })),
            "hata" => {
                let m = self.yazisi(a)?;
                self.olmaz(m)
            }
            "işlevler" => {
                let mut s = String::new();
                for (i, y) in YERLESIK.iter().enumerate() {
                    s += &format!("{:<36}{}", y.imza, if i % 2 == 1 { "\n" } else { "" });
                }
                self.konak().yaz(&s);
                Ok(Bos)
            }
            ad => self.olmaz(format!("`{ad}` daha yazılmadı")),
        }
    }
}

/// Türkçe virgüllü yazım da sayıdır: "3,5". Sayı değilse `boş`.
fn sayi_oku(m: &str) -> Deger {
    let m = m.trim();
    let m = if m.matches(',').count() == 1 && !m.contains('.') { m.replace(',', ".") } else { m.to_string() };
    if let Ok(n) = m.parse() {
        return Deger::Tam(n);
    }
    match m.parse::<f64>() {
        Ok(f) if f.is_finite() && m.ends_with(|c: char| c.is_ascii_digit()) => Deger::Ondalik(f),
        _ => Deger::Bos,
    }
}

/// `*` her şeye, `?` tek harfe uyar. Harf boyu ve Türkçe harfler olduğu gibi sayılır.
pub fn uyar(kalip: &str, ad: &str) -> bool {
    let (k, a): (Vec<char>, Vec<char>) = (kalip.chars().collect(), ad.chars().collect());
    let (mut i, mut j, mut yildiz) = (0, 0, None);
    while j < a.len() {
        if i < k.len() && k[i] == '*' {
            yildiz = Some((i, j));
            i += 1;
        } else if i < k.len() && (k[i] == '?' || k[i] == a[j]) {
            (i, j) = (i + 1, j + 1);
        } else if let Some((yi, yj)) = yildiz {
            yildiz = Some((yi, yj + 1));
            (i, j) = (yi + 1, yj + 1);
        } else {
            return false;
        }
    }
    k[i..].iter().all(|c| *c == '*')
}

/// Yıl, ay, gün, saat, dakika, saniye.
fn zaman(ms: i64) -> [i64; 6] {
    let s = ms.div_euclid(1000);
    let (gun, t) = (s.div_euclid(86400), s.rem_euclid(86400));
    // Yıl 1 Mart'ta başlar sayılır; artık gün sona gelir.
    let z = gun + 719_468;
    let cag = z.div_euclid(146_097);
    let g = z.rem_euclid(146_097);
    let y = (g - g / 1460 + g / 36_524 - g / 146_096) / 365;
    let yg = g - (365 * y + y / 4 - y / 100);
    let ay = (5 * yg + 2) / 153;
    let ay_ = if ay < 10 { ay + 3 } else { ay - 9 };
    [y + cag * 400 + (ay_ <= 2) as i64, ay_, yg - (153 * ay + 2) / 5 + 1, t / 3600, t / 60 % 60, t % 60]
}
