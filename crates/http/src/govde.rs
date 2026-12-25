//! Gövdenin sınırı: uzunlukla, parça parça ya da bağlantı kapanınca.
use crate::Sonuc;

const BOZUK: &str = "Parçalı yanıt bozuk";
/// İki veri arasındaki uzantı, satır sonu ve alanlar için üst sınır.
const EN_COK_FAZLA: usize = 16 << 10;

#[derive(Debug)]
enum Hal {
    Uzunluk(u64),
    Kapanis,
    /// Parçanın boyu okunuyor: değer, hane sayısı, uzantıda mıyız?
    Boy(u64, u8, bool),
    Veri(u64),
    /// Parçadan sonraki satır sonu.
    VeriSonu,
    /// Son parçadan sonraki alanlar; satırda şimdiye dek görülen bayt.
    Kuyruk(usize),
    Bitti,
}

#[derive(Debug)]
pub struct Govde {
    hal: Hal,
    fazla: usize,
}

impl Govde {
    pub fn uzunluk(n: u64) -> Self {
        Self { hal: if n == 0 { Hal::Bitti } else { Hal::Uzunluk(n) }, fazla: 0 }
    }
    pub fn parcali() -> Self {
        Self { hal: Hal::Boy(0, 0, false), fazla: 0 }
    }
    pub fn kapanisa_dek() -> Self {
        Self { hal: Hal::Kapanis, fazla: 0 }
    }
    /// Bilinen boy; ötekilerde `None`.
    pub fn boy(&self) -> Option<u64> {
        match self.hal {
            Hal::Uzunluk(n) => Some(n),
            Hal::Bitti => Some(0),
            _ => None,
        }
    }
    pub fn bitti(&self) -> bool {
        matches!(self.hal, Hal::Bitti)
    }
    /// Bağlantı kapandı: gövde burada bitebilir miydi?
    pub fn kapandi(&self) -> Sonuc<()> {
        match self.hal {
            Hal::Bitti | Hal::Kapanis => Ok(()),
            _ => Err("Bağlantı yarıda kesildi"),
        }
    }

    /// Bir adım: tüketilen bayt sayısı ve içindeki veri. `buf` boş değil ve gövde bitmemişse
    /// en az bir bayt tüketir.
    pub fn adim<'a>(&mut self, buf: &'a [u8]) -> Sonuc<(usize, &'a [u8])> {
        let al = |n: u64| &buf[..buf.len().min(usize::try_from(n).unwrap_or(usize::MAX))];
        match &mut self.hal {
            Hal::Bitti => return Ok((0, &[])),
            Hal::Kapanis => return Ok((buf.len(), buf)),
            Hal::Uzunluk(n) => {
                let v = al(*n);
                *n -= v.len() as u64;
                if *n == 0 {
                    self.hal = Hal::Bitti;
                }
                return Ok((v.len(), v));
            }
            Hal::Veri(n) => {
                let v = al(*n);
                *n -= v.len() as u64;
                if *n == 0 {
                    self.hal = Hal::VeriSonu;
                }
                return Ok((v.len(), v));
            }
            _ => {}
        }
        for (i, b) in buf.iter().enumerate() {
            match &mut self.hal {
                Hal::Boy(n, hane, uzanti) => match b {
                    b'\n' if *hane == 0 => return Err(BOZUK),
                    b'\n' => self.hal = if *n == 0 { Hal::Kuyruk(0) } else { Hal::Veri(*n) },
                    _ if *uzanti => self.fazla += 1,
                    b';' | b' ' | b'\t' | b'\r' if *hane > 0 => *uzanti = true,
                    _ => {
                        let r = (*b as char).to_digit(16).filter(|_| *hane < 15).ok_or(BOZUK)?;
                        (*n, *hane) = (*n << 4 | r as u64, *hane + 1);
                    }
                },
                Hal::VeriSonu => match b {
                    b'\r' => self.fazla += 1,
                    b'\n' => self.hal = Hal::Boy(0, 0, false),
                    _ => return Err(BOZUK),
                },
                Hal::Kuyruk(n) => match b {
                    b'\n' if *n == 0 => self.hal = Hal::Bitti,
                    b'\n' => *n = 0,
                    b'\r' => self.fazla += 1,
                    _ => (*n, self.fazla) = (*n + 1, self.fazla + 1),
                },
                _ => return Ok((i, &[])),
            }
            if matches!(self.hal, Hal::Veri(_)) {
                self.fazla = 0;
            }
            if self.fazla > EN_COK_FAZLA {
                return Err(BOZUK);
            }
        }
        Ok((buf.len(), &[]))
    }
}
