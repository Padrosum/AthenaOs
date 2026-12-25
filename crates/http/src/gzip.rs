//! gzip açma (RFC 1952), parça parça.
use crate::Sonuc;
use alloc::boxed::Box;
use alloc::vec::Vec;
use miniz_oxide::inflate::stream::{InflateState, inflate};
use miniz_oxide::{DataFormat, MZError, MZFlush, MZStatus};

const BOZUK: &str = "Sıkıştırılmış yanıt bozuk";
const EN_BUYUK_BAS: usize = 64 << 10;

const CRC: [u32; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let (mut c, mut k) = (i as u32, 0);
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ c >> 1 } else { c >> 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
};

enum Hal {
    Bas,
    Veri,
    Son,
    Bitti,
}

pub struct Gzip {
    hal: Hal,
    /// Yarım başlık ya da son 8 bayt.
    bek: Vec<u8>,
    ic: Box<InflateState>,
    crc: u32,
    boy: u32,
}

impl Default for Gzip {
    fn default() -> Self {
        Self {
            hal: Hal::Bas,
            bek: Vec::new(),
            ic: Box::new(InflateState::new(DataFormat::Raw)),
            crc: !0,
            boy: 0,
        }
    }
}

/// Başlığın uzunluğu; tamamlanmadıysa `None`.
fn bas_boyu(b: &[u8]) -> Sonuc<Option<usize>> {
    let imza = [0x1F, 0x8B, 8];
    if !imza.starts_with(&b[..b.len().min(3)]) {
        return Err(BOZUK);
    }
    let Some(&bayrak) = b.get(3) else { return Ok(None) };
    let mut n = 10;
    if bayrak & 4 != 0 {
        let Some(x) = b.get(n..n + 2) else { return Ok(None) };
        n += 2 + u16::from_le_bytes([x[0], x[1]]) as usize;
    }
    for bit in [8, 16] {
        if bayrak & bit != 0 {
            let Some(i) = b.get(n..).and_then(|s| s.iter().position(|c| *c == 0)) else { return Ok(None) };
            n += i + 1;
        }
    }
    n += (bayrak & 2) as usize;
    Ok((b.len() >= n).then_some(n))
}

impl Gzip {
    pub fn bitti(&self) -> bool {
        matches!(self.hal, Hal::Bitti)
    }

    /// Bir adım: (tüketilen, `cikti`ya yazılan). İkisi de 0 ise daha çok girdi gerekir.
    /// Sonraki baytlar (ikinci üye, dolgu) yok sayılır.
    pub fn adim(&mut self, girdi: &[u8], cikti: &mut [u8]) -> Sonuc<(usize, usize)> {
        match self.hal {
            Hal::Bitti => Ok((girdi.len(), 0)),
            Hal::Bas => {
                let eski = self.bek.len();
                self.bek.extend_from_slice(girdi);
                match bas_boyu(&self.bek)? {
                    Some(n) => {
                        self.bek = Vec::new();
                        self.hal = Hal::Veri;
                        Ok((n.saturating_sub(eski), 0))
                    }
                    None if self.bek.len() > EN_BUYUK_BAS => Err(BOZUK),
                    None => Ok((girdi.len(), 0)),
                }
            }
            Hal::Veri => {
                let r = inflate(&mut self.ic, girdi, cikti, MZFlush::None);
                let yeni = cikti.get(..r.bytes_written).ok_or(BOZUK)?;
                for b in yeni {
                    self.crc = CRC[(self.crc as u8 ^ b) as usize] ^ self.crc >> 8;
                }
                self.boy = self.boy.wrapping_add(yeni.len() as u32);
                match r.status {
                    Ok(MZStatus::StreamEnd) => self.hal = Hal::Son,
                    Ok(_) | Err(MZError::Buf) => {}
                    Err(_) => return Err(BOZUK),
                }
                Ok((r.bytes_consumed, r.bytes_written))
            }
            Hal::Son => {
                let n = girdi.len().min(8 - self.bek.len());
                self.bek.extend_from_slice(&girdi[..n]);
                if self.bek.len() == 8 {
                    let ok = self.bek[..4] == (!self.crc).to_le_bytes() && self.bek[4..] == self.boy.to_le_bytes();
                    if !ok {
                        return Err(BOZUK);
                    }
                    self.hal = Hal::Bitti;
                }
                Ok((n, 0))
            }
        }
    }
}
