//! WAV çözücü: PCM (8, 16, 24, 32 bit) ve kayan noktalı (32 bit) kayıtları 16 bite indirir.
//! Hız dönüştürme çalarken yapılır ([`ornek`]); böylece bellekte yalnız dosyanın kendi örnekleri durur.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Debug, PartialEq)]
pub struct Wav {
    /// Saniyedeki kare.
    pub hiz: u32,
    /// Doğruysa örnekler sol, sağ diye sıralıdır.
    pub stereo: bool,
    pub veri: Vec<i16>,
}

const PCM: u16 = 1;
const KAYAN: u16 = 3;
const GENIS: u16 = 0xFFFE;

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

pub fn coz(d: &[u8]) -> Result<Wav, String> {
    if d.len() < 12 || &d[..4] != b"RIFF" || &d[8..12] != b"WAVE" {
        return Err("WAV dosyası değil".into());
    }
    let (mut at, mut bicim, mut ses) = (12, None, None);
    while ses.is_none() && d.len() - at >= 8 {
        let ad = &d[at..at + 4];
        let boy = u32_at(d, at + 4) as usize;
        // Yarım inen ya da akıştan yazılan dosyada boy gerçeğinden büyük olabilir.
        let govde = &d[at + 8..][..boy.min(d.len() - at - 8)];
        match ad {
            b"fmt " if govde.len() >= 16 => bicim = Some(govde),
            b"data" => ses = Some(govde),
            _ => {}
        }
        at = (at + 8).saturating_add(boy).saturating_add(boy & 1).min(d.len());
    }
    let (Some(f), Some(ses)) = (bicim, ses) else {
        return Err("WAV dosyası bozuk: ses verisi yok".into());
    };
    let mut tur = u16_at(f, 0);
    if tur == GENIS && f.len() >= 26 {
        tur = u16_at(f, 24);
    }
    let (kanal, hiz, bit) = (u16_at(f, 2) as usize, u32_at(f, 4), u16_at(f, 14));
    if !matches!((tur, bit), (PCM, 8 | 16 | 24 | 32) | (KAYAN, 32)) {
        return Err(format!("bu WAV türü çalınamıyor (biçim {tur}, {bit} bit); 16 bit PCM olarak kaydedin"));
    }
    if !(1..=32).contains(&kanal) || !(1000..=384_000).contains(&hiz) {
        return Err(format!("WAV dosyası bozuk: {kanal} kanal, {hiz} Hz"));
    }
    let bayt = bit as usize / 8;
    let stereo = kanal > 1;
    let kareler = ses.chunks_exact(bayt * kanal);
    let mut veri = Vec::new();
    veri.try_reserve_exact(kareler.len() * (1 + stereo as usize)).map_err(|_| "bellek yetmiyor")?;
    for kare in kareler {
        // İkiden çok kanalda ilk ikisi sol ve sağdır.
        for o in kare.chunks_exact(bayt).take(2) {
            veri.push(match (tur, bayt) {
                (KAYAN, _) => (f32::from_le_bytes([o[0], o[1], o[2], o[3]]) * 32767.0) as i16,
                (_, 1) => (o[0] as i16 - 128) << 8,
                // Küçük uçludur: en anlamlı iki bayt sondadır.
                _ => i16::from_le_bytes([o[bayt - 2], o[bayt - 1]]),
            });
        }
    }
    if veri.is_empty() {
        return Err("WAV dosyasında ses yok".into());
    }
    Ok(Wav { hiz, stereo, veri })
}

/// `hiz`daki kaydı `cikis` hızında çalmak için bir karede ilerlenecek yol, 32.32 sabit nokta.
pub fn adim(hiz: u32, cikis: u32) -> u64 {
    ((hiz as u64) << 32) / cikis as u64
}

/// `yer`deki (32.32 kare) sol ve sağ örnek, iki kare arasında doğrusal; kayıt bittiyse `None`.
/// Kesmeden çağrılır: bellek ayırmaz, kayan nokta kullanmaz.
pub fn ornek(veri: &[i16], stereo: bool, yer: u64) -> Option<(i32, i32)> {
    let k = 1 + stereo as usize;
    let i = (yer >> 32) as usize * k;
    let kesir = (yer as u32 >> 16) as i32;
    let al = |i: usize| {
        let a = *veri.get(i)? as i32;
        let b = veri.get(i + k).map_or(a, |b| *b as i32);
        Some(a + ((b - a) as i64 * kesir as i64 >> 16) as i32)
    };
    Some((al(i)?, al(i + k - 1)?))
}

#[cfg(test)]
mod tests;
