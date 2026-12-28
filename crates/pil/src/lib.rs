//! Pil ve fiş durumu. Bilgiyi ürün yazılımının ACPI tablolarındaki `_BST`, `_BIX`/`_BIF` ve `_PSR`
//! yöntemleri verir; onları [`aml`] yorumlar.
#![no_std]
extern crate alloc;

pub mod aml;
pub mod ec;

use alloc::vec::Vec;
use aml::{Aml, Deger, Donanim, Hata, Parca, Sonuc, Yol};

/// Bilinmeyen değerler -1'dir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Durum {
    pub yuzde: i64,
    pub akim: Akim,
    /// mWh
    pub kalan: i64,
    pub dolu: i64,
    pub tasarim: i64,
    /// mW
    pub guc: i64,
    /// Fişe takılı mı: 1, 0 ya da -1.
    pub fis: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Akim {
    Duruyor,
    Bosaliyor,
    Doluyor,
}

impl Durum {
    /// Boşalana ya da dolana kadar dakika; hesaplanamıyorsa -1.
    pub fn dakika(&self) -> i64 {
        let is = match self.akim {
            Akim::Bosaliyor => self.kalan,
            Akim::Doluyor if self.dolu > 0 && self.kalan >= 0 => (self.dolu - self.kalan).max(0),
            _ => -1,
        };
        if is < 0 || self.guc <= 0 { -1 } else { is * 60 / self.guc }
    }
}

/// Değişmeyen bilgi (`_BIX` ya da `_BIF`).
#[derive(Debug, Clone, Copy)]
struct Kimlik {
    dolu: i64,
    tasarim: i64,
    /// Birim mAh ise mWh'ye çeviren gerilim, mV; mWh ise 0.
    mv: i64,
}

pub struct Pil<D> {
    aml: Aml<D>,
    piller: Vec<(Yol, Option<Kimlik>)>,
    fisler: Vec<Yol>,
}

fn alt(yol: &[Parca], ad: &Parca) -> Yol {
    [yol, &[*ad]].concat()
}

/// 32 bitlik ACPI sayısı; hepsi 1 ya da akıl dışı büyükse bilinmiyor.
fn n32(p: &[Deger], i: usize) -> i64 {
    match p.get(i).map(Deger::sayi) {
        Some(Ok(n)) if n as u32 <= 100_000_000 => i64::from(n as u32),
        _ => -1,
    }
}

/// Tablolarda pil kimliği geçiyor mu? Masaüstünde ürün yazılımının kodu hiç yorumlanmasın diye.
pub fn olabilir(tablolar: &[&[u8]]) -> bool {
    let gecer = |t: &[u8], k: &[u8]| t.windows(k.len()).any(|w| w == k);
    tablolar.iter().any(|t| gecer(t, b"PNP0C0A") || gecer(t, &[0x41, 0xD0, 0x0C, 0x0A]))
}

impl<D: Donanim> Pil<D> {
    /// `tablolar`: önce DSDT, sonra SSDT'ler, başlıklarıyla. Pil yoksa `None`.
    pub fn yeni(d: D, tablolar: &[&[u8]]) -> Option<Self> {
        let mut aml = Aml::yeni(d, tablolar.first()?.get(8).copied()?);
        for t in tablolar {
            // Yarıda kalan tablodan o ana kadar tanınanlar yine işe yarar.
            _ = aml.yukle(t.get(36..)?);
        }
        let piller: Vec<_> = aml.aygitlar("PNP0C0A").into_iter().map(|y| (y, None)).collect();
        if piller.is_empty() {
            return None;
        }
        let fisler = aml.aygitlar("ACPI0003");
        Some(Self { aml, piller, fisler })
    }

    pub fn donanim(&mut self) -> &mut D {
        &mut self.aml.d
    }

    /// Denetleyicinin kapılarını bulur ve ürün yazılımına artık onu kullanabileceğini bildirir.
    pub fn ec_ac(&mut self) -> ec::Ec {
        let mut kapi = ec::Ec::default();
        for y in self.aml.aygitlar("PNP0C09") {
            if let Ok(Deger::Tampon(b)) = self.aml.cagir(&alt(&y, b"_CRS"), &[])
                && let Some(e) = ec::Ec::kaynaktan(&b)
            {
                kapi = e;
            }
            let reg = alt(&y, b"_REG");
            if self.aml.var(&reg) {
                _ = self.aml.cagir(&reg, &[aml::EC.into(), 1]);
            }
        }
        kapi
    }

    fn paket(&mut self, yol: &[Parca]) -> Sonuc<Vec<Deger>> {
        match self.aml.cagir(yol, &[])? {
            Deger::Paket(p) => Ok(p),
            _ => Err(Hata::Tur),
        }
    }

    fn kimlik(&mut self, yol: &[Parca]) -> Sonuc<Kimlik> {
        let bix = alt(yol, b"_BIX");
        // _BIX'in başında bir sürüm numarası vardır.
        let (p, i) = match self.aml.var(&bix).then(|| self.paket(&bix)) {
            Some(Ok(p)) => (p, 1),
            _ => (self.paket(&alt(yol, b"_BIF"))?, 0),
        };
        let mv = if n32(&p, i) == 1 { n32(&p, i + 4).max(1) } else { 0 };
        Ok(Kimlik { tasarim: n32(&p, i + 1), dolu: n32(&p, i + 2), mv })
    }

    /// Kimliği yeniden okutur; dolu kapasite zamanla değişir.
    pub fn tazele(&mut self) {
        self.piller.iter_mut().for_each(|p| p.1 = None);
    }

    /// Takılı pillerin toplamı. `Ok(None)`: yuva var, pil takılı değil.
    pub fn oku(&mut self) -> Sonuc<Option<Durum>> {
        let mut t = Durum { yuzde: -1, akim: Akim::Duruyor, kalan: 0, dolu: 0, tasarim: 0, guc: 0, fis: -1 };
        let (mut var, mut hata) = (false, None);
        for i in 0..self.piller.len() {
            match self.bir(i) {
                Ok(Some((k, akim, kalan, guc))) => {
                    var = true;
                    let topla = |a: i64, b: i64| if a < 0 || b < 0 { -1 } else { a + b };
                    let cevir = |n: i64| if n >= 0 && k.mv > 0 { n * k.mv / 1000 } else { n };
                    t.kalan = topla(t.kalan, cevir(kalan));
                    t.dolu = topla(t.dolu, cevir(k.dolu));
                    t.tasarim = topla(t.tasarim, cevir(k.tasarim));
                    t.guc = topla(t.guc, cevir(guc));
                    if akim != Akim::Duruyor {
                        t.akim = akim;
                    }
                }
                Ok(None) => {}
                Err(e) => hata = Some(e),
            }
        }
        if !var {
            return hata.map_or(Ok(None), Err);
        }
        if t.dolu <= 0 {
            t.dolu = t.tasarim;
        }
        if t.dolu > 0 && t.kalan >= 0 {
            t.yuzde = (t.kalan * 100 / t.dolu).min(100);
        }
        for y in self.fisler.clone() {
            if let Ok(n) = self.aml.cagir(&alt(&y, b"_PSR"), &[]).and_then(|d| d.sayi()) {
                t.fis = t.fis.max((n != 0).into());
            }
        }
        Ok(Some(t))
    }

    fn bir(&mut self, i: usize) -> Sonuc<Option<(Kimlik, Akim, i64, i64)>> {
        let yol = self.piller[i].0.clone();
        let sta = alt(&yol, b"_STA");
        if self.aml.var(&sta) && self.aml.cagir(&sta, &[])?.sayi()? & 0x10 == 0 {
            self.piller[i].1 = None;
            return Ok(None);
        }
        let k = match self.piller[i].1 {
            Some(k) => k,
            None => self.kimlik(&yol)?,
        };
        self.piller[i].1 = Some(k);
        let p = self.paket(&alt(&yol, b"_BST"))?;
        let akim = match n32(&p, 0) {
            s if s >= 0 && s & 1 != 0 => Akim::Bosaliyor,
            s if s >= 0 && s & 2 != 0 => Akim::Doluyor,
            _ => Akim::Duruyor,
        };
        Ok(Some((k, akim, n32(&p, 2), n32(&p, 1))))
    }
}
