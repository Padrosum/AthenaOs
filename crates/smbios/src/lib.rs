//! SMBIOS tabloları: yalnız donanım raporuna girenler.
//!
//! Tablolarda seri numarası, UUID ve demirbaş etiketi de vardır; bunlar kişiyi ele verebileceği için
//! hiç okunmaz. Ürün yazılımının tabloları yanlış olabilir: her uzunluk sınırlanır, bozuk girdide
//! panik yerine eksik bilgi döner.
#![no_std]
extern crate alloc;

#[cfg(test)]
mod tests;

use alloc::string::String;

/// Kabul edilen en büyük tablo.
const MAX_TABLO: usize = 1 << 20;
/// Bir yazının en çok bu kadarı alınır.
const MAX_YAZI: usize = 64;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Bilgi {
    pub uretici: String,
    pub urun: String,
    pub surum: String,
    pub anakart_uretici: String,
    pub anakart: String,
    pub bios_uretici: String,
    pub bios: String,
    pub bios_tarih: String,
    /// Takılı belleğin toplamı, MB; bilinmiyorsa 0.
    pub bellek_mb: u64,
}

fn dizi<const N: usize>(b: &[u8], at: usize) -> Option<[u8; N]> {
    b.get(at..at.checked_add(N)?)?.try_into().ok()
}
fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    dizi(b, at).map(u16::from_le_bytes)
}
fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    dizi(b, at).map(u32::from_le_bytes)
}

/// Giriş noktasından tablonun adresi ve boyu. `oku`, fiziksel adresten bayt verir.
fn tablo<'a>(oku: &impl Fn(u64, usize) -> Option<&'a [u8]>, giris: u64) -> Option<&'a [u8]> {
    let bas = oku(giris, 24)?;
    let (uc, boy) = if bas.starts_with(b"_SM3_") { (true, bas[6]) } else { (false, bas[5]) };
    if !uc && !bas.starts_with(b"_SM_") || boy < if uc { 0x18 } else { 0x1E } {
        return None;
    }
    let g = oku(giris, boy.into())?;
    if g.iter().fold(0u8, |t, b| t.wrapping_add(*b)) != 0 {
        return None;
    }
    let (adres, uzunluk) = if uc {
        (u64::from_le_bytes(dizi(g, 0x10)?), u32_at(g, 0x0C)? as usize)
    } else {
        (u32_at(g, 0x18)?.into(), u16_at(g, 0x16)?.into())
    };
    oku(adres, uzunluk.min(MAX_TABLO))
}

/// Yapının 1'den başlayan `no`'lu yazısı; yoksa boş.
fn yazi(yazilar: &[u8], no: Option<&u8>) -> String {
    let Some(no) = no.and_then(|n| usize::from(*n).checked_sub(1)) else { return String::new() };
    let s = yazilar.split(|b| *b == 0).nth(no).unwrap_or_default();
    let s: String = s.iter().take(MAX_YAZI).map(|b| if matches!(b, b' '..=b'~') { *b as char } else { ' ' }).collect();
    s.trim().into()
}

/// Bellek yuvasındaki modülün boyu, MB.
fn modul(s: &[u8]) -> u64 {
    match u16_at(s, 0x0C) {
        None | Some(0 | 0xFFFF) => 0,
        Some(0x7FFF) => u32_at(s, 0x1C).map_or(0, |b| (b & 0x7FFF_FFFF).into()),
        Some(b) if b & 0x8000 != 0 => u64::from(b & 0x7FFF) / 1024,
        Some(b) => b.into(),
    }
}

/// `giris`, UEFI'nin verdiği SMBIOS giriş noktasıdır (2.x ya da 3.x).
pub fn coz<'a>(oku: &impl Fn(u64, usize) -> Option<&'a [u8]>, giris: u64) -> Option<Bilgi> {
    let mut t = tablo(oku, giris)?;
    let mut b = Bilgi::default();
    let mut goruldu = [false; 3];
    while let (Some(&tur), Some(&boy)) = (t.first(), t.get(1)) {
        let boy = usize::from(boy);
        if boy < 4 || tur == 127 || t.len() < boy {
            break;
        }
        let (s, kalan) = t.split_at(boy);
        // Yazılar çift sıfırla biter; hiç yazı yoksa yalnız iki sıfır vardır.
        let son = kalan.windows(2).position(|w| w == [0, 0]).unwrap_or(kalan.len());
        let y = |at: usize| yazi(&kalan[..son], s.get(at));
        // Aynı türden birkaç yapı olabilir (ör. ikinci anakart); ilki esastır.
        let ilk = goruldu.get_mut(usize::from(tur)).is_some_and(|g| !core::mem::replace(g, true));
        match tur {
            0 if ilk => (b.bios_uretici, b.bios, b.bios_tarih) = (y(4), y(5), y(8)),
            1 if ilk => (b.uretici, b.urun, b.surum) = (y(4), y(5), y(6)),
            2 if ilk => (b.anakart_uretici, b.anakart) = (y(4), y(5)),
            17 => b.bellek_mb += modul(s),
            _ => {}
        }
        t = kalan.get(son + 2..).unwrap_or_default();
    }
    Some(b)
}
