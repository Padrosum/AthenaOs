//! Gömülü denetleyici (EC): dizüstünde pili izleyen küçük işlemci. İki kapıdan, bayt bayt konuşulur.

pub trait Kapilar {
    fn oku(&mut self, kapi: u16) -> u8;
    fn yaz(&mut self, kapi: u16, v: u8);
    /// Kısa bir süre bekler; `false`: bu iş için ayrılan süre doldu.
    fn bekle(&mut self) -> bool;
}

const DOLU: u8 = 1; // okunacak bayt var
const MESGUL: u8 = 2; // son yazılanı daha almadı

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ec {
    pub veri: u16,
    pub komut: u16,
}

impl Default for Ec {
    fn default() -> Self {
        Self { veri: 0x62, komut: 0x66 }
    }
}

impl Ec {
    /// `_CRS`'deki ilk iki G/Ç kapısı: veri, sonra komut.
    pub fn kaynaktan(b: &[u8]) -> Option<Self> {
        let mut kapi = [0u16; 2];
        let (mut n, mut b) = (0, b);
        while let Some(&etiket) = b.first() {
            let boy = if etiket & 0x80 == 0 {
                1 + usize::from(etiket & 7)
            } else {
                3 + usize::from(u16::from_le_bytes([*b.get(1)?, *b.get(2)?]))
            };
            match (etiket >> 3, b.get(..boy)?) {
                (8, [_, _, a, c, ..]) if n < 2 => {
                    kapi[n] = u16::from_le_bytes([*a, *c]);
                    n += 1;
                }
                (15, _) => break,
                _ => {}
            }
            b = &b[boy..];
        }
        (n == 2 && kapi[0] != 0 && kapi[1] != 0).then_some(Self { veri: kapi[0], komut: kapi[1] })
    }

    fn hazir(self, k: &mut impl Kapilar, bit: u8, olsun: bool) -> Option<()> {
        while (k.oku(self.komut) & bit != 0) != olsun {
            if !k.bekle() {
                return None;
            }
        }
        Some(())
    }
    fn gonder(self, k: &mut impl Kapilar, kapi: u16, v: u8) -> Option<()> {
        self.hazir(k, MESGUL, false)?;
        k.yaz(kapi, v);
        Some(())
    }
    pub fn oku(self, k: &mut impl Kapilar, adres: u8) -> Option<u8> {
        // Yarıda kalmış eski bir yanıt varsa atılır. Kapıda aygıt yoksa bütün bitler 1 okunur.
        for _ in 0..8 {
            if k.oku(self.komut) & DOLU == 0 {
                break;
            }
            k.oku(self.veri);
        }
        self.gonder(k, self.komut, 0x80)?;
        self.gonder(k, self.veri, adres)?;
        self.hazir(k, DOLU, true)?;
        Some(k.oku(self.veri))
    }
    pub fn yaz(self, k: &mut impl Kapilar, adres: u8, v: u8) -> Option<()> {
        self.gonder(k, self.komut, 0x81)?;
        self.gonder(k, self.veri, adres)?;
        self.gonder(k, self.veri, v)?;
        self.hazir(k, MESGUL, false)
    }
}
