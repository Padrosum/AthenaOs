//! AML yorumlayıcısı: yalnız pil ve fiş yöntemlerinin gerektirdiği kadarı.
//!
//! Ürün yazılımının kodu bozuk ya da beklenmedik olabilir. Bu yüzden panik etmez: tanımadığı her
//! şeyde [`Hata`] döner, adım ve derinlik sayılıdır. Donanıma yalnız [`Donanim`] üzerinden dokunur;
//! neyin yazılabileceğine o karar verir. `_INI` yöntemleri çalıştırılmaz.
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

pub type Parca = [u8; 4];
pub type Yol = Vec<Parca>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hata {
    /// Kod beklenmedik yerde bitti ya da anlamsız.
    Bozuk,
    /// Tanınmayan işlem.
    Desteksiz(u16),
    /// Ad bulunamadı.
    Yok(Parca),
    /// Değer beklenen türde değil.
    Tur,
    /// Adres uzayına erişilemedi ya da izin verilmedi.
    Erisim(u8),
    /// Adım, derinlik ya da boy sınırı aşıldı.
    Sinir,
}
pub type Sonuc<T> = Result<T, Hata>;

/// Adres uzayları (ACPI numaraları).
pub const BELLEK: u8 = 0;
pub const KAPI: u8 = 1;
pub const EC: u8 = 3;

pub trait Donanim {
    /// `bayt`: 1, 2, 4 ya da 8. Okunamıyorsa `None`.
    fn oku(&mut self, uzay: u8, adres: u64, bayt: u8) -> Option<u64>;
    fn yaz(&mut self, uzay: u8, adres: u64, bayt: u8, deger: u64) -> Option<()>;
    fn bekle(&mut self, us: u64);
    /// Uzun işin arasında sık sık çağrılır: sırası dolan görev burada yol verir.
    fn nefes(&mut self) {}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deger {
    Yok,
    Sayi(u64),
    Yazi(Vec<u8>),
    Tampon(Vec<u8>),
    Paket(Vec<Deger>),
    /// Paketteki ad; okununca aranır.
    Ad(Yol, Isim),
    Ref(Box<Hedef>),
}

/// Kodda yazıldığı haliyle ad.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Isim {
    kok: bool,
    ust: usize,
    parca: Yol,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hedef {
    Hic,
    Yerel(usize),
    Arg(usize),
    Nesne(Yol),
    Ic(Box<Hedef>, usize),
    Gecici(Deger),
}

#[derive(Debug, Clone)]
enum Kaynak {
    Bolge(Yol),
    Dizin(Yol, Yol),
    Banka(Yol, Yol, u64),
}

#[derive(Debug, Clone)]
struct Alan {
    kaynak: Kaynak,
    bit: u64,
    boy: u64,
    /// Bit 0-3 erişim boyu, 5-6 yazarken kalan bitler.
    bayrak: u8,
}

#[derive(Debug, Clone)]
enum Nesne {
    Deger(Deger),
    Yontem { tablo: usize, bas: usize, son: usize, arg: usize },
    Alan(Alan),
    Bolge { uzay: u8, adres: u64, boy: u64 },
    TamponAlan { kaynak: Hedef, bit: usize, boy: usize },
    Diger,
}

/// Çalışan yöntem.
#[derive(Default)]
struct Kare {
    tablo: usize,
    kapsam: Yol,
    yerel: [Option<Deger>; 8],
    /// Değer ve varsa geldiği nesne: paketin içine yazan yöntem asıl nesneyi de değiştirir.
    arg: Vec<(Deger, Option<Yol>)>,
    /// Yöntem bitince silinecek adlar.
    adlar: Vec<Yol>,
    yukleme: bool,
}

enum Akis {
    Devam,
    Don(Deger),
    Kir,
    Surdur,
}

const DERIN: u32 = 160;
const EN_BUYUK: usize = 64 << 10;

pub struct Aml<D> {
    pub d: D,
    tablo: Vec<Vec<u8>>,
    ad: BTreeMap<Yol, Nesne>,
    adim: u32,
    derin: u32,
    /// Bir çağrının toplam bekleyebileceği süre, µs.
    sure: u64,
    /// Eski DSDT'de sayılar 32 bittir.
    maske: u64,
}

impl Deger {
    pub fn sayi(&self) -> Sonuc<u64> {
        Ok(match self {
            Deger::Sayi(n) => *n,
            Deger::Tampon(b) => b.iter().take(8).rev().fold(0, |a, x| a << 8 | u64::from(*x)),
            Deger::Yazi(s) => {
                let s = s.strip_prefix(b"0x").unwrap_or(s);
                let hane = s.iter().map_while(|c| (*c as char).to_digit(16)).take(16);
                hane.fold(0, |a, x| a << 4 | u64::from(x))
            }
            _ => return Err(Hata::Tur),
        })
    }
    fn baytlar(&self) -> Sonuc<Vec<u8>> {
        Ok(match self {
            Deger::Sayi(n) => n.to_le_bytes().into(),
            Deger::Tampon(b) => b.clone(),
            Deger::Yazi(s) => {
                let mut b = s.clone();
                b.push(0);
                b
            }
            _ => return Err(Hata::Tur),
        })
    }
}

/// PkgLength ile başlayan, bu yüzden atlanabilen işlemler.
fn paketli(op: u16) -> bool {
    matches!(op, 0x10 | 0x14 | 0xA0 | 0xA1 | 0xA2 | 0x5B81..=0x5B87)
}

fn ad_basi(b: u8) -> bool {
    b.is_ascii_uppercase() || matches!(b, b'_' | b'\\' | b'^' | b'.' | b'/')
}

impl<D: Donanim> Aml<D> {
    pub fn yeni(d: D, dsdt_surumu: u8) -> Self {
        let maske = if dsdt_surumu < 2 { u32::MAX.into() } else { u64::MAX };
        let mut a = Self { d, tablo: Vec::new(), ad: BTreeMap::new(), adim: 0, derin: 0, sure: 0, maske };
        a.ad.insert(vec![*b"_REV"], Nesne::Deger(Deger::Sayi(2)));
        a.ad.insert(vec![*b"_OS_"], Nesne::Deger(Deger::Yazi(b"Microsoft Windows NT".into())));
        a.ad.insert(vec![*b"_GL_"], Nesne::Diger);
        a
    }

    /// Başlıksız tablo gövdesini yükler. Anlaşılmayan parçalar atlanır; dönen sayı onlardır.
    pub fn yukle(&mut self, kod: &[u8]) -> Sonuc<()> {
        self.tablo.push(kod.into());
        (self.adim, self.derin, self.sure) = (2_000_000, 0, 0);
        let mut k = Kare { tablo: self.tablo.len() - 1, yukleme: true, ..Kare::default() };
        self.blok(&mut k, &mut 0, kod.len()).map(|_| ())
    }

    /// Yöntemi çağırır ya da nesnenin değerini okur.
    pub fn cagir(&mut self, yol: &[Parca], arg: &[u64]) -> Sonuc<Deger> {
        (self.adim, self.derin, self.sure) = (200_000, 0, 12_000_000);
        let arg = arg.iter().map(|n| (Deger::Sayi(*n), None)).collect();
        self.yontem(&yol.to_vec(), arg)
    }

    pub fn var(&self, yol: &[Parca]) -> bool {
        self.ad.contains_key(yol)
    }

    /// `_HID` ya da `_CID`'si verilen kimlik olan aygıtlar. Kimliği hesaplayan yöntemler çalıştırılmaz.
    pub fn aygitlar(&self, kimlik: &str) -> Vec<Yol> {
        let uyar = |d: &Deger| match d {
            Deger::Sayi(n) => eisa(kimlik) == Some(*n as u32),
            Deger::Yazi(s) => s == kimlik.as_bytes(),
            _ => false,
        };
        let mut v: Vec<Yol> = Vec::new();
        for (yol, n) in &self.ad {
            let (Some((son, ust)), Nesne::Deger(d)) = (yol.split_last(), n) else { continue };
            let ok = match d {
                Deger::Paket(p) => p.iter().any(uyar),
                d => uyar(d),
            };
            if (son == b"_HID" || son == b"_CID") && ok && v.last().is_none_or(|y| y != ust) {
                v.push(ust.into());
            }
        }
        v
    }

    // ------------------------------------------------------------------ Okuma

    fn bayt(&self, k: &Kare, p: &mut usize, son: usize) -> Sonuc<u8> {
        let b = self.tablo.get(k.tablo).and_then(|t| t.get(*p)).filter(|_| *p < son).ok_or(Hata::Bozuk)?;
        *p += 1;
        Ok(*b)
    }
    fn bak(&self, k: &Kare, p: usize, son: usize) -> Option<u8> {
        self.bayt(k, &mut { p }, son).ok()
    }
    fn tam(&self, k: &Kare, p: &mut usize, son: usize, n: u32) -> Sonuc<u64> {
        (0..n).try_fold(0, |a, i| Ok(a | u64::from(self.bayt(k, p, son)?) << (8 * i)))
    }
    /// Paketin bittiği yer.
    fn paket(&self, k: &Kare, p: &mut usize, son: usize) -> Sonuc<usize> {
        let bas = *p;
        let b = self.bayt(k, p, son)?;
        let ek = u32::from(b >> 6);
        let mut n = u64::from(b & if ek == 0 { 0x3F } else { 0x0F });
        n |= self.tam(k, p, son, ek)? << 4;
        let uc = bas + n as usize;
        if uc < *p || uc > son { Err(Hata::Bozuk) } else { Ok(uc) }
    }
    fn isim(&self, k: &Kare, p: &mut usize, son: usize) -> Sonuc<Isim> {
        let mut i = Isim { kok: false, ust: 0, parca: Vec::new() };
        let mut b = self.bayt(k, p, son)?;
        if b == b'\\' {
            i.kok = true;
            b = self.bayt(k, p, son)?;
        }
        while b == b'^' {
            i.ust += 1;
            b = self.bayt(k, p, son)?;
        }
        let n = match b {
            0 => return Ok(i),
            b'.' => 2,
            b'/' => self.bayt(k, p, son)?.into(),
            _ => {
                *p -= 1;
                1
            }
        };
        for _ in 0..n {
            let q = self.tam(k, p, son, 4)? as u32;
            let q = q.to_le_bytes();
            if !q.iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b'_') {
                return Err(Hata::Bozuk);
            }
            i.parca.push(q);
        }
        Ok(i)
    }

    // -------------------------------------------------------------------- Ad

    /// Tanımlanacak adın yolu.
    fn yer(kapsam: &[Parca], i: &Isim) -> Sonuc<Yol> {
        let mut y: Yol = if i.kok { Vec::new() } else { kapsam.into() };
        if i.ust > y.len() {
            return Err(Hata::Bozuk);
        }
        y.truncate(y.len() - i.ust);
        y.extend(&i.parca);
        Ok(y)
    }
    /// Var olan nesne; tek parçalı ad üst kapsamlarda da aranır.
    fn ara(&self, kapsam: &[Parca], i: &Isim) -> Sonuc<Yol> {
        let y = Self::yer(kapsam, i)?;
        if self.ad.contains_key(&y) {
            return Ok(y);
        }
        let yok = Hata::Yok(i.parca.last().copied().unwrap_or_default());
        if i.kok || i.ust > 0 || i.parca.len() != 1 {
            return Err(yok);
        }
        let aday = (0..kapsam.len()).rev().map(|n| [&kapsam[..n], &i.parca[..]].concat());
        aday.into_iter().find(|y| self.ad.contains_key(y)).ok_or(yok)
    }
    fn tanimla(&mut self, k: &mut Kare, yol: Yol, n: Nesne) {
        if !k.yukleme {
            k.adlar.push(yol.clone());
        }
        self.ad.insert(yol, n);
    }

    // ---------------------------------------------------------------- Alanlar

    fn bolge(&self, yol: &Yol) -> Sonuc<(u8, u64, u64)> {
        match self.ad.get(yol) {
            Some(Nesne::Bolge { uzay, adres, boy }) => Ok((*uzay, *adres, *boy)),
            _ => Err(Hata::Tur),
        }
    }
    /// Alanın `yer`inci erişim birimi; `yeni` varsa yazılır.
    fn birim(&mut self, a: &Alan, bayt: u8, yer: u64, yeni: Option<u64>) -> Sonuc<u64> {
        let kay = yer.checked_mul(bayt.into()).ok_or(Hata::Sinir)?;
        let yol = match &a.kaynak {
            Kaynak::Bolge(y) => y,
            Kaynak::Banka(y, banka, deger) => {
                self.nesne_yaz(banka, Deger::Sayi(*deger))?;
                y
            }
            Kaynak::Dizin(dizin, veri) => {
                self.nesne_yaz(dizin, Deger::Sayi(kay))?;
                return match yeni {
                    Some(v) => self.nesne_yaz(veri, Deger::Sayi(v)).map(|_| 0),
                    None => self.nesne_oku(veri)?.sayi(),
                };
            }
        };
        let (uzay, adres, boy) = self.bolge(yol)?;
        if kay + u64::from(bayt) > boy {
            return Err(Hata::Erisim(uzay));
        }
        let adres = adres.checked_add(kay).ok_or(Hata::Erisim(uzay))?;
        match yeni {
            Some(v) => self.d.yaz(uzay, adres, bayt, v).map(|_| 0),
            None => self.d.oku(uzay, adres, bayt),
        }
        .ok_or(Hata::Erisim(uzay))
    }
    fn alan_bayti(&self, a: &Alan) -> Sonuc<u8> {
        if a.boy == 0 || a.boy > 8 * 1024 {
            return Err(Hata::Sinir);
        }
        let uzay = match &a.kaynak {
            Kaynak::Bolge(y) | Kaynak::Banka(y, ..) => self.bolge(y)?.0,
            Kaynak::Dizin(..) => EC,
        };
        Ok(match a.bayrak & 15 {
            _ if uzay == EC => 1,
            0 | 1 => 1,
            2 => 2,
            3 => 4,
            4 => 8,
            _ => return Err(Hata::Desteksiz(0x5B81)),
        })
    }
    fn alan_oku(&mut self, a: &Alan) -> Sonuc<Deger> {
        let bayt = self.alan_bayti(a)?;
        let en = u64::from(bayt) * 8;
        let mut b = vec![0u8; a.boy.div_ceil(8) as usize];
        let mut elde = (u64::MAX, 0);
        for i in 0..a.boy {
            let at = a.bit + i;
            if at / en != elde.0 {
                elde = (at / en, self.birim(a, bayt, at / en, None)?);
            }
            b[i as usize / 8] |= ((elde.1 >> (at % en) & 1) as u8) << (i % 8);
        }
        let t = Deger::Tampon(b);
        if a.boy <= 64 { t.sayi().map(Deger::Sayi) } else { Ok(t) }
    }
    fn alan_yaz(&mut self, a: &Alan, v: &Deger) -> Sonuc<()> {
        let bayt = self.alan_bayti(a)?;
        let en = u64::from(bayt) * 8;
        let b = v.baytlar()?;
        for birim in a.bit / en..=(a.bit + a.boy - 1) / en {
            let ic = |j: u64| (a.bit..a.bit + a.boy).contains(&(birim * en + j));
            let mut n = match a.bayrak >> 5 & 3 {
                _ if (0..en).all(ic) => 0,
                0 => self.birim(a, bayt, birim, None)?,
                1 => u64::MAX,
                _ => 0,
            };
            for j in (0..en).filter(|j| ic(*j)) {
                let i = birim * en + j - a.bit;
                let bit = b.get(i as usize / 8).map_or(0, |x| x >> (i % 8) & 1);
                n = n & !(1 << j) | u64::from(bit) << j;
            }
            self.birim(a, bayt, birim, Some(n))?;
        }
        Ok(())
    }

    // --------------------------------------------------------------- Nesneler

    fn nesne_oku(&mut self, yol: &Yol) -> Sonuc<Deger> {
        self.nesne_oku_k(&Kare::default(), yol)
    }
    fn nesne_oku_k(&mut self, k: &Kare, yol: &Yol) -> Sonuc<Deger> {
        self.derinles(|s| match s.ad.get(yol).cloned() {
            Some(Nesne::Deger(d)) => Ok(d),
            Some(Nesne::Alan(a)) => s.alan_oku(&a),
            Some(Nesne::TamponAlan { kaynak, bit, boy }) => {
                let b = s.oku(k, &kaynak)?.baytlar()?;
                let mut out = vec![0u8; boy.div_ceil(8)];
                for i in 0..boy {
                    let x = b.get((bit + i) / 8).ok_or(Hata::Sinir)?;
                    out[i / 8] |= (x >> ((bit + i) % 8) & 1) << (i % 8);
                }
                let t = Deger::Tampon(out);
                if boy <= 64 { t.sayi().map(Deger::Sayi) } else { Ok(t) }
            }
            Some(_) => Err(Hata::Tur),
            None => Err(Hata::Yok(yol.last().copied().unwrap_or_default())),
        })
    }
    fn nesne_yaz(&mut self, yol: &Yol, v: Deger) -> Sonuc<()> {
        self.nesne_yaz_k(&mut Kare::default(), yol, v)
    }
    fn nesne_yaz_k(&mut self, k: &mut Kare, yol: &Yol, v: Deger) -> Sonuc<()> {
        self.derinles(|s| match s.ad.get(yol).cloned() {
            Some(Nesne::Deger(eski)) => {
                // Adın türü korunur.
                let yeni = match (eski, v) {
                    (Deger::Sayi(_), v @ (Deger::Yazi(_) | Deger::Tampon(_))) => Deger::Sayi(v.sayi()?),
                    (Deger::Tampon(mut b), v @ (Deger::Sayi(_) | Deger::Tampon(_) | Deger::Yazi(_))) if !b.is_empty() => {
                        let y = v.baytlar()?;
                        b.iter_mut().enumerate().for_each(|(i, x)| *x = y.get(i).copied().unwrap_or(0));
                        Deger::Tampon(b)
                    }
                    (_, v) => v,
                };
                s.ad.insert(yol.clone(), Nesne::Deger(yeni));
                Ok(())
            }
            Some(Nesne::Alan(a)) => s.alan_yaz(&a, &v),
            Some(Nesne::TamponAlan { kaynak, bit, boy }) => {
                let mut b = s.oku(k, &kaynak)?;
                let Deger::Tampon(t) = &mut b else { return Err(Hata::Tur) };
                let y = v.baytlar()?;
                for i in 0..boy {
                    let x = t.get_mut((bit + i) / 8).ok_or(Hata::Sinir)?;
                    let d = y.get(i / 8).map_or(0, |x| x >> (i % 8) & 1);
                    *x = *x & !(1 << ((bit + i) % 8)) | d << ((bit + i) % 8);
                }
                s.yaz(k, &kaynak, b)
            }
            Some(_) => Err(Hata::Tur),
            None => Err(Hata::Yok(yol.last().copied().unwrap_or_default())),
        })
    }

    fn oku(&mut self, k: &Kare, h: &Hedef) -> Sonuc<Deger> {
        self.derinles(|s| match h {
            Hedef::Hic => Err(Hata::Tur),
            Hedef::Yerel(i) => k.yerel.get(*i).cloned().flatten().ok_or(Hata::Tur),
            Hedef::Arg(i) => k.arg.get(*i).map(|a| a.0.clone()).ok_or(Hata::Tur),
            Hedef::Nesne(y) => s.nesne_oku_k(k, y),
            Hedef::Gecici(d) => Ok(d.clone()),
            Hedef::Ic(h, i) => match s.oku(k, h)? {
                Deger::Paket(p) => match p.get(*i).cloned().ok_or(Hata::Sinir)? {
                    Deger::Ad(kapsam, ad) => {
                        let y = s.ara(&kapsam, &ad)?;
                        s.nesne_oku_k(k, &y)
                    }
                    d => Ok(d),
                },
                Deger::Tampon(b) | Deger::Yazi(b) => {
                    b.get(*i).map(|x| Deger::Sayi((*x).into())).ok_or(Hata::Sinir)
                }
                Deger::Ref(r) => s.oku(k, &Hedef::Ic(r, *i)),
                _ => Err(Hata::Tur),
            },
        })
    }
    fn yaz(&mut self, k: &mut Kare, h: &Hedef, v: Deger) -> Sonuc<()> {
        self.derinles(|s| match h {
            Hedef::Hic | Hedef::Gecici(_) => Ok(()),
            Hedef::Yerel(i) => k.yerel.get_mut(*i).map(|y| *y = Some(v)).ok_or(Hata::Bozuk),
            Hedef::Arg(i) => {
                if let Some((Deger::Ref(r), _)) = k.arg.get(*i).cloned() {
                    return s.yaz(k, &r, v);
                }
                k.arg.get_mut(*i).map(|a| *a = (v, None)).ok_or(Hata::Bozuk)
            }
            Hedef::Nesne(y) => s.nesne_yaz_k(k, y, v),
            Hedef::Ic(ic, i) => {
                let mut b = s.oku(k, ic)?;
                match &mut b {
                    Deger::Paket(p) => *p.get_mut(*i).ok_or(Hata::Sinir)? = v,
                    Deger::Tampon(b) | Deger::Yazi(b) => *b.get_mut(*i).ok_or(Hata::Sinir)? = v.sayi()? as u8,
                    Deger::Ref(r) => return s.yaz(k, &Hedef::Ic(r.clone(), *i), v),
                    _ => return Err(Hata::Tur),
                }
                if let Hedef::Arg(a) = **ic {
                    let arg = k.arg.get_mut(a).ok_or(Hata::Bozuk)?;
                    arg.0 = b.clone();
                    return match arg.1.clone() {
                        Some(y) => s.nesne_yaz_k(k, &y, b),
                        None => Ok(()),
                    };
                }
                s.yaz(k, ic, b)
            }
        })
    }

    // ----------------------------------------------------------------- Yöntem

    fn derinles<T>(&mut self, f: impl FnOnce(&mut Self) -> Sonuc<T>) -> Sonuc<T> {
        if self.derin >= DERIN || self.adim == 0 {
            return Err(Hata::Sinir);
        }
        self.derin += 1;
        self.adim -= 1;
        if self.adim.is_multiple_of(64) {
            self.d.nefes();
        }
        let r = f(self);
        self.derin -= 1;
        r
    }

    fn yontem(&mut self, yol: &Yol, arg: Vec<(Deger, Option<Yol>)>) -> Sonuc<Deger> {
        let Some(&Nesne::Yontem { tablo, bas, son, .. }) = self.ad.get(yol) else {
            return self.nesne_oku(yol);
        };
        self.derinles(|s| {
            let mut k = Box::new(Kare { tablo, kapsam: yol.clone(), arg, ..Kare::default() });
            let r = s.blok(&mut k, &mut { bas }, son);
            for y in &k.adlar {
                s.ad.remove(y);
            }
            match r? {
                // Yerel değişkeni gösteren başvuru yöntemin dışında anlamsızdır.
                Akis::Don(Deger::Ref(r)) => s.oku(&k, &r),
                Akis::Don(d) => Ok(d),
                _ => Ok(Deger::Yok),
            }
        })
    }

    fn blok(&mut self, k: &mut Kare, p: &mut usize, son: usize) -> Sonuc<Akis> {
        while *p < son {
            let bas = *p;
            let mut op = u16::from(self.bayt(k, &mut { bas }, son)?);
            let mut ic = bas + 1;
            if op == 0x5B {
                op = 0x5B00 | u16::from(self.bayt(k, &mut ic, son)?);
            }
            let uc = if paketli(op) { Some(self.paket(k, &mut { ic }, son)?) } else { None };
            match self.derinles(|s| s.deyim(k, p, son)) {
                Ok(Akis::Devam) => {}
                Ok(a) => return Ok(a),
                Err(e) => match uc {
                    // Yüklerken anlaşılmayan parça atlanır; gerisi yine tanınsın.
                    Some(uc) if k.yukleme && self.adim > 0 => *p = uc,
                    _ => return Err(e),
                },
            }
        }
        Ok(Akis::Devam)
    }

    fn deyim(&mut self, k: &mut Kare, p: &mut usize, son: usize) -> Sonuc<Akis> {
        let bas = *p;
        match self.bayt(k, p, son)? {
            0xA0 => {
                let uc = self.paket(k, p, son)?;
                let evet = self.sayi(k, p, uc)? != 0;
                let r = if evet { self.blok(k, p, uc)? } else { Akis::Devam };
                *p = uc;
                if self.bak(k, uc, son) == Some(0xA1) {
                    *p += 1;
                    let uc = self.paket(k, p, son)?;
                    let r = if evet { r } else { self.blok(k, p, uc)? };
                    *p = uc;
                    return Ok(r);
                }
                return Ok(r);
            }
            0xA2 => {
                let uc = self.paket(k, p, son)?;
                let kosul = *p;
                loop {
                    *p = kosul;
                    self.derinles(|_| Ok(()))?; // her tur bir adım sayılır
                    if self.sayi(k, p, uc)? == 0 {
                        break;
                    }
                    match self.blok(k, p, uc)? {
                        Akis::Kir => break,
                        r @ Akis::Don(_) => return Ok(r),
                        _ => {}
                    }
                }
                *p = uc;
            }
            0x9F => return Ok(Akis::Surdur),
            0xA5 => return Ok(Akis::Kir),
            0xA4 => return self.terim(k, p, son).map(Akis::Don),
            0xA3 | 0xCC => {}
            0x86 => {
                self.hedef(k, p, son)?;
                self.sayi(k, p, son)?;
            }
            0x06 => {
                let (a, b) = (self.isim(k, p, son)?, self.isim(k, p, son)?);
                let yol = Self::yer(&k.kapsam, &b)?;
                if let Ok(n) = self.ara(&k.kapsam, &a).map(|y| self.ad[&y].clone()) {
                    self.tanimla(k, yol, n);
                }
            }
            0x08 => {
                let i = self.isim(k, p, son)?;
                let yol = Self::yer(&k.kapsam, &i)?;
                let d = self.terim(k, p, son)?;
                self.tanimla(k, yol, Nesne::Deger(d));
            }
            0x15 => {
                self.isim(k, p, son)?;
                self.tam(k, p, son, 2)?;
            }
            0x10 => {
                let uc = self.paket(k, p, son)?;
                let i = self.isim(k, p, uc)?;
                let yol = if i.parca.is_empty() { Self::yer(&k.kapsam, &i) } else { self.ara(&k.kapsam, &i).or_else(|_| Self::yer(&k.kapsam, &i)) }?;
                self.kapsamda(k, yol, p, uc)?;
            }
            0x14 => {
                let uc = self.paket(k, p, son)?;
                let i = self.isim(k, p, uc)?;
                let arg = usize::from(self.bayt(k, p, uc)? & 7);
                let yol = Self::yer(&k.kapsam, &i)?;
                self.tanimla(k, yol, Nesne::Yontem { tablo: k.tablo, bas: *p, son: uc, arg });
                *p = uc;
            }
            op @ 0x8A..=0x8D | op @ 0x8F => {
                let kaynak = self.kap(k, p, son)?;
                let yer = self.sayi(k, p, son)? as usize;
                let boy = match op { 0x8A => 32, 0x8B => 16, 0x8C => 8, 0x8D => 1, _ => 64 };
                self.tampon_alani(k, p, son, kaynak, if op == 0x8D { yer } else { yer.saturating_mul(8) }, boy)?;
            }
            0x5B => return self.uzun_deyim(k, p, son),
            _ => {
                *p = bas;
                self.terim(k, p, son)?;
            }
        }
        Ok(Akis::Devam)
    }

    fn kapsamda(&mut self, k: &mut Kare, yol: Yol, p: &mut usize, uc: usize) -> Sonuc<()> {
        let eski = core::mem::replace(&mut k.kapsam, yol);
        let r = self.blok(k, p, uc);
        k.kapsam = eski;
        *p = uc;
        r.map(|_| ())
    }

    fn tampon_alani(&mut self, k: &mut Kare, p: &mut usize, son: usize, kaynak: Hedef, bit: usize, boy: usize) -> Sonuc<()> {
        let i = self.isim(k, p, son)?;
        if boy == 0 || boy > 8 * EN_BUYUK || bit > 8 * EN_BUYUK {
            return Err(Hata::Sinir);
        }
        let yol = Self::yer(&k.kapsam, &i)?;
        self.tanimla(k, yol, Nesne::TamponAlan { kaynak, bit, boy });
        Ok(())
    }

    fn uzun_deyim(&mut self, k: &mut Kare, p: &mut usize, son: usize) -> Sonuc<Akis> {
        let bas = *p - 1;
        match self.bayt(k, p, son)? {
            0x01 | 0x02 => {
                let ek = self.bak(k, *p - 1, son) == Some(1);
                let i = self.isim(k, p, son)?;
                if ek {
                    self.bayt(k, p, son)?;
                }
                let yol = Self::yer(&k.kapsam, &i)?;
                self.tanimla(k, yol, Nesne::Diger);
            }
            0x13 => {
                let kaynak = self.kap(k, p, son)?;
                let (bit, boy) = (self.sayi(k, p, son)? as usize, self.sayi(k, p, son)? as usize);
                self.tampon_alani(k, p, son, kaynak, bit, boy)?;
            }
            0x21 => {
                let us = self.sayi(k, p, son)?;
                self.bekle(us)?;
            }
            0x22 => {
                let ms = self.sayi(k, p, son)?;
                self.bekle(ms.saturating_mul(1000))?;
            }
            0x24 | 0x26 | 0x27 => _ = self.hedef(k, p, son)?,
            0x80 => {
                let i = self.isim(k, p, son)?;
                let uzay = self.bayt(k, p, son)?;
                let (adres, boy) = (self.sayi(k, p, son)?, self.sayi(k, p, son)?);
                let yol = Self::yer(&k.kapsam, &i)?;
                self.tanimla(k, yol, Nesne::Bolge { uzay, adres, boy });
            }
            0x81 => {
                let uc = self.paket(k, p, son)?;
                let i = self.isim(k, p, uc)?;
                let y = self.ara(&k.kapsam, &i)?;
                self.alanlar(k, p, uc, Kaynak::Bolge(y))?;
            }
            0x86 => {
                let uc = self.paket(k, p, son)?;
                let (a, b) = (self.isim(k, p, uc)?, self.isim(k, p, uc)?);
                let (a, b) = (self.ara(&k.kapsam, &a)?, self.ara(&k.kapsam, &b)?);
                self.alanlar(k, p, uc, Kaynak::Dizin(a, b))?;
            }
            0x87 => {
                let uc = self.paket(k, p, son)?;
                let (a, b) = (self.isim(k, p, uc)?, self.isim(k, p, uc)?);
                let (a, b) = (self.ara(&k.kapsam, &a)?, self.ara(&k.kapsam, &b)?);
                let deger = self.sayi(k, p, uc)?;
                self.alanlar(k, p, uc, Kaynak::Banka(a, b, deger))?;
            }
            op @ (0x82..=0x85) => {
                let uc = self.paket(k, p, son)?;
                let i = self.isim(k, p, uc)?;
                self.tam(k, p, uc, match op { 0x83 => 6, 0x84 => 3, _ => 0 })?;
                let yol = Self::yer(&k.kapsam, &i)?;
                self.tanimla(k, yol.clone(), Nesne::Diger);
                self.kapsamda(k, yol, p, uc)?;
            }
            0x88 => {
                self.isim(k, p, son)?;
                for _ in 0..3 {
                    self.terim(k, p, son)?;
                }
            }
            _ => {
                *p = bas;
                self.terim(k, p, son)?;
            }
        }
        Ok(Akis::Devam)
    }

    fn bekle(&mut self, us: u64) -> Sonuc<()> {
        self.sure = self.sure.checked_sub(us).ok_or(Hata::Sinir)?;
        self.d.bekle(us);
        Ok(())
    }

    fn alanlar(&mut self, k: &mut Kare, p: &mut usize, uc: usize, kaynak: Kaynak) -> Sonuc<()> {
        let mut bayrak = self.bayt(k, p, uc)?;
        let mut bit = 0u64;
        while *p < uc {
            let (ad, bas) = match self.bak(k, *p, uc) {
                Some(1) => {
                    *p += 1;
                    bayrak = bayrak & 0xF0 | self.bayt(k, p, uc)? & 15;
                    self.bayt(k, p, uc)?;
                    continue;
                }
                Some(0) => {
                    *p += 1;
                    (None, *p)
                }
                Some(2 | 3) | None => return Err(Hata::Desteksiz(0x5B81)),
                Some(_) => (Some((self.tam(k, p, uc, 4)? as u32).to_le_bytes()), *p),
            };
            // Boy, PkgLength gibi kodlanır ama paket boyu değildir.
            *p = bas;
            let b = self.bayt(k, p, uc)?;
            let ek = u32::from(b >> 6);
            let boy = u64::from(b & if ek == 0 { 0x3F } else { 0x0F }) | self.tam(k, p, uc, ek)? << 4;
            if let Some(ad) = ad {
                let yol = [&k.kapsam[..], &[ad]].concat();
                self.tanimla(k, yol, Nesne::Alan(Alan { kaynak: kaynak.clone(), bit, boy, bayrak }));
            }
            bit += boy;
        }
        Ok(())
    }

    // ----------------------------------------------------------------- Değer

    fn sayi(&mut self, k: &mut Kare, p: &mut usize, son: usize) -> Sonuc<u64> {
        self.terim(k, p, son)?.sayi()
    }

    /// `Index` ve `CreateField`in kaynağı: yazılabilsin diye yeriyle birlikte.
    fn kap(&mut self, k: &mut Kare, p: &mut usize, son: usize) -> Sonuc<Hedef> {
        let b = self.bak(k, *p, son).ok_or(Hata::Bozuk)?;
        if (0x60..=0x6E).contains(&b) {
            return self.hedef(k, p, son);
        }
        if ad_basi(b) {
            let i = self.isim(k, &mut { *p }, son)?;
            let y = self.ara(&k.kapsam, &i)?;
            if !matches!(self.ad.get(&y), Some(Nesne::Yontem { .. })) {
                self.isim(k, p, son)?;
                return Ok(Hedef::Nesne(y));
            }
        }
        match self.terim(k, p, son)? {
            Deger::Ref(r) => Ok(*r),
            d => Ok(Hedef::Gecici(d)),
        }
    }

    fn hedef(&mut self, k: &mut Kare, p: &mut usize, son: usize) -> Sonuc<Hedef> {
        let b = self.bak(k, *p, son).ok_or(Hata::Bozuk)?;
        Ok(match b {
            0 => {
                *p += 1;
                Hedef::Hic
            }
            0x60..=0x67 => {
                *p += 1;
                Hedef::Yerel(usize::from(b - 0x60))
            }
            0x68..=0x6E => {
                *p += 1;
                Hedef::Arg(usize::from(b - 0x68))
            }
            0x5B if self.bak(k, *p + 1, son) == Some(0x31) => {
                *p += 2;
                Hedef::Hic // Debug
            }
            b if ad_basi(b) => {
                let i = self.isim(k, p, son)?;
                Hedef::Nesne(self.ara(&k.kapsam, &i)?)
            }
            0x71 | 0x83 | 0x88 => match self.terim(k, p, son)? {
                Deger::Ref(r) => *r,
                _ => return Err(Hata::Tur),
            },
            b => return Err(Hata::Desteksiz(b.into())),
        })
    }

    /// Sonucu hedefe yazar ve döndürür.
    fn koy(&mut self, k: &mut Kare, p: &mut usize, son: usize, v: Deger) -> Sonuc<Deger> {
        let h = self.hedef(k, p, son)?;
        self.yaz(k, &h, v.clone())?;
        Ok(v)
    }

    fn terim(&mut self, k: &mut Kare, p: &mut usize, son: usize) -> Sonuc<Deger> {
        self.derinles(|s| s.terim_ic(k, p, son))
    }

    fn terim_ic(&mut self, k: &mut Kare, p: &mut usize, son: usize) -> Sonuc<Deger> {
        let op = self.bayt(k, p, son)?;
        let dogru = |b: bool| Deger::Sayi(if b { u64::MAX } else { 0 });
        let m = self.maske;
        Ok(match op {
            0x00 | 0x01 => Deger::Sayi(op.into()),
            0xFF => Deger::Sayi(m),
            0x0A => Deger::Sayi(self.tam(k, p, son, 1)?),
            0x0B => Deger::Sayi(self.tam(k, p, son, 2)?),
            0x0C => Deger::Sayi(self.tam(k, p, son, 4)?),
            0x0E => Deger::Sayi(self.tam(k, p, son, 8)?),
            0x0D => {
                let mut s = Vec::new();
                loop {
                    match self.bayt(k, p, son)? {
                        0 => break Deger::Yazi(s),
                        c => s.push(c),
                    }
                }
            }
            0x11 => {
                let uc = self.paket(k, p, son)?;
                let boy = self.sayi(k, p, uc)? as usize;
                let veri = self.tablo.get(k.tablo).and_then(|t| t.get(*p..uc)).ok_or(Hata::Bozuk)?;
                let boy = boy.max(veri.len());
                if boy > EN_BUYUK {
                    return Err(Hata::Sinir);
                }
                let mut b = veri.to_vec();
                b.resize(boy, 0);
                *p = uc;
                Deger::Tampon(b)
            }
            0x12 | 0x13 => {
                let uc = self.paket(k, p, son)?;
                let n = if op == 0x12 { self.bayt(k, p, uc)?.into() } else { self.sayi(k, p, uc)? as usize };
                if n > 4096 {
                    return Err(Hata::Sinir);
                }
                let mut v = Vec::new();
                while *p < uc && v.len() < n {
                    v.push(if self.bak(k, *p, uc).is_some_and(ad_basi) {
                        Deger::Ad(k.kapsam.clone(), self.isim(k, p, uc)?)
                    } else {
                        self.terim(k, p, uc)?
                    });
                }
                v.resize(n, Deger::Yok);
                *p = uc;
                Deger::Paket(v)
            }
            0x60..=0x6E => {
                *p -= 1;
                let h = self.hedef(k, p, son)?;
                self.oku(k, &h)?
            }
            b if ad_basi(b) => {
                *p -= 1;
                return self.adli(k, p, son);
            }
            0x70 | 0x9D => {
                let v = self.terim(k, p, son)?;
                self.koy(k, p, son, v)?
            }
            0x71 => Deger::Ref(Box::new(self.hedef(k, p, son)?)),
            0x72 | 0x74 | 0x77 | 0x79..=0x7F | 0x85 => {
                let (a, b) = (self.sayi(k, p, son)?, self.sayi(k, p, son)?);
                let kay = u32::try_from(b).unwrap_or(u32::MAX);
                let v = match op {
                    0x72 => a.wrapping_add(b),
                    0x74 => a.wrapping_sub(b),
                    0x77 => a.wrapping_mul(b),
                    0x79 => a.checked_shl(kay).unwrap_or(0),
                    0x7A => a.checked_shr(kay).unwrap_or(0),
                    0x7B => a & b,
                    0x7C => !(a & b),
                    0x7D => a | b,
                    0x7E => !(a | b),
                    0x7F => a ^ b,
                    _ => a.checked_rem(b).ok_or(Hata::Bozuk)?,
                };
                self.koy(k, p, son, Deger::Sayi(v & m))?
            }
            0x78 => {
                let (a, b) = (self.sayi(k, p, son)?, self.sayi(k, p, son)?);
                let kalan = a.checked_rem(b).ok_or(Hata::Bozuk)?;
                self.koy(k, p, son, Deger::Sayi(kalan))?;
                self.koy(k, p, son, Deger::Sayi(a / b))?
            }
            0x75 | 0x76 => {
                let h = self.hedef(k, p, son)?;
                let a = self.oku(k, &h)?.sayi()?;
                let v = Deger::Sayi(if op == 0x75 { a.wrapping_add(1) } else { a.wrapping_sub(1) } & m);
                self.yaz(k, &h, v.clone())?;
                v
            }
            0x80..=0x82 => {
                let a = self.sayi(k, p, son)?;
                let v = match op {
                    0x80 => !a & m,
                    0x81 => (64 - a.leading_zeros()).into(),
                    _ => if a == 0 { 0 } else { u64::from(a.trailing_zeros()) + 1 },
                };
                self.koy(k, p, son, Deger::Sayi(v))?
            }
            0x83 => match self.terim(k, p, son)? {
                Deger::Ref(r) => self.oku(k, &r)?,
                Deger::Ad(kapsam, i) => {
                    let y = self.ara(&kapsam, &i)?;
                    self.nesne_oku_k(k, &y)?
                }
                _ => return Err(Hata::Tur),
            },
            0x87 => {
                let h = self.kap(k, p, son)?;
                Deger::Sayi(match self.oku(k, &h)? {
                    Deger::Paket(v) => v.len(),
                    Deger::Tampon(v) | Deger::Yazi(v) => v.len(),
                    _ => return Err(Hata::Tur),
                } as u64)
            }
            0x88 => {
                let h = self.kap(k, p, son)?;
                let i = self.sayi(k, p, son)? as usize;
                self.koy(k, p, son, Deger::Ref(Box::new(Hedef::Ic(Box::new(h), i))))?
            }
            0x8E => {
                let h = self.kap(k, p, son)?;
                Deger::Sayi(match self.oku(k, &h) {
                    Ok(Deger::Sayi(_)) => 1,
                    Ok(Deger::Yazi(_)) => 2,
                    Ok(Deger::Tampon(_)) => 3,
                    Ok(Deger::Paket(_)) => 4,
                    _ => 0,
                })
            }
            0x90 | 0x91 => {
                let (a, b) = (self.sayi(k, p, son)? != 0, self.sayi(k, p, son)? != 0);
                dogru(if op == 0x90 { a && b } else { a || b })
            }
            0x92 => dogru(self.sayi(k, p, son)? == 0),
            0x93..=0x95 => {
                let (a, b) = (self.terim(k, p, son)?, self.terim(k, p, son)?);
                let sira = match (&a, &b) {
                    (Deger::Yazi(a), Deger::Yazi(b)) | (Deger::Tampon(a), Deger::Tampon(b)) => a.cmp(b),
                    _ => a.sayi()?.cmp(&b.sayi()?),
                };
                dogru(match op { 0x93 => sira.is_eq(), 0x94 => sira.is_gt(), _ => sira.is_lt() })
            }
            0x73 => {
                let (a, b) = (self.terim(k, p, son)?, self.terim(k, p, son)?);
                let v = match (a, b) {
                    (Deger::Yazi(mut a), b) => {
                        a.extend(match b { Deger::Yazi(b) => b, b => format!("{:X}", b.sayi()?).into_bytes() });
                        Deger::Yazi(a)
                    }
                    (a, b) => Deger::Tampon([a.baytlar()?, b.baytlar()?].concat()),
                };
                if matches!(&v, Deger::Yazi(b) | Deger::Tampon(b) if b.len() > EN_BUYUK) {
                    return Err(Hata::Sinir);
                }
                self.koy(k, p, son, v)?
            }
            0x96..=0x99 => {
                let a = self.terim(k, p, son)?;
                let v = match op {
                    0x96 => Deger::Tampon(a.baytlar()?),
                    0x97 => Deger::Yazi(format!("{}", a.sayi()?).into_bytes()),
                    0x98 => Deger::Yazi(format!("{:X}", a.sayi()?).into_bytes()),
                    _ => match &a {
                        Deger::Yazi(s) if !s.starts_with(b"0x") => {
                            let hane = s.iter().map_while(|c| (*c as char).to_digit(10)).take(19);
                            Deger::Sayi(hane.fold(0, |a, x| a * 10 + u64::from(x)))
                        }
                        a => Deger::Sayi(a.sayi()?),
                    },
                };
                self.koy(k, p, son, v)?
            }
            0x9C => {
                let (b, n) = (self.terim(k, p, son)?.baytlar()?, self.sayi(k, p, son)?);
                let n = usize::try_from(n).unwrap_or(usize::MAX);
                let s = b.into_iter().take(n).take_while(|c| *c != 0).collect();
                self.koy(k, p, son, Deger::Yazi(s))?
            }
            0x9E => {
                let a = self.terim(k, p, son)?;
                let (bas, n) = (self.sayi(k, p, son)? as usize, self.sayi(k, p, son)? as usize);
                let kes = |b: Vec<u8>| b.into_iter().skip(bas).take(n).collect();
                let v = match a {
                    Deger::Yazi(s) => Deger::Yazi(kes(s)),
                    a => Deger::Tampon(kes(a.baytlar()?)),
                };
                self.koy(k, p, son, v)?
            }
            0x5B => match self.bayt(k, p, son)? {
                0x12 => {
                    let r = self.hedef(k, p, son);
                    match r {
                        Ok(h) => {
                            self.koy(k, p, son, Deger::Ref(Box::new(h)))?;
                            dogru(true)
                        }
                        Err(Hata::Yok(_)) => {
                            self.hedef(k, p, son)?;
                            dogru(false)
                        }
                        Err(e) => return Err(e),
                    }
                }
                0x23 => {
                    self.hedef(k, p, son)?;
                    self.tam(k, p, son, 2)?;
                    Deger::Sayi(0) // tek görev çalışır, kilit hep alınır
                }
                0x30 => Deger::Sayi(1),
                0x33 => Deger::Sayi(0),
                b => return Err(Hata::Desteksiz(0x5B00 | u16::from(b))),
            },
            b => return Err(Hata::Desteksiz(b.into())),
        })
    }

    /// Adın değeri; yöntemse çağrılır.
    fn adli(&mut self, k: &mut Kare, p: &mut usize, son: usize) -> Sonuc<Deger> {
        let i = self.isim(k, p, son)?;
        if i.parca.last() == Some(b"_OSI") {
            let s = self.terim(k, p, son)?;
            let var = matches!(&s, Deger::Yazi(s) if s.starts_with(b"Windows 20"));
            return Ok(Deger::Sayi(if var { self.maske } else { 0 }));
        }
        let yol = self.ara(&k.kapsam, &i)?;
        let Some(&Nesne::Yontem { arg: n, .. }) = self.ad.get(&yol) else {
            return self.nesne_oku_k(k, &yol);
        };
        let mut arg = Vec::with_capacity(n);
        for _ in 0..n {
            let ad = self.bak(k, *p, son).filter(|b| ad_basi(*b)).and_then(|_| self.isim(k, &mut { *p }, son).ok());
            let asil = ad.and_then(|i| self.ara(&k.kapsam, &i).ok());
            let asil = asil.filter(|y| matches!(self.ad.get(y), Some(Nesne::Deger(Deger::Paket(_) | Deger::Tampon(_)))));
            let d = match self.terim(k, p, son)? {
                Deger::Ref(r) if !kalici(&r) => self.oku(k, &r)?,
                d => d,
            };
            arg.push((d, asil));
        }
        self.yontem(&yol, arg)
    }
}

/// Başvuru başka yöntemde de geçerli mi?
fn kalici(h: &Hedef) -> bool {
    match h {
        Hedef::Nesne(_) => true,
        Hedef::Ic(h, _) => kalici(h),
        _ => false,
    }
}

/// `PNP0C0A` gibi bir kimliğin sıkıştırılmış hali.
fn eisa(s: &str) -> Option<u32> {
    let b: [u8; 7] = s.as_bytes().try_into().ok()?;
    let harf = |i: usize| b[i].checked_sub(0x40).filter(|h| *h < 32).map(u32::from);
    let bas = harf(0)? << 10 | harf(1)? << 5 | harf(2)?;
    let no = u32::from_str_radix(core::str::from_utf8(&b[3..]).ok()?, 16).ok()?;
    Some((bas << 16 | no).swap_bytes())
}
