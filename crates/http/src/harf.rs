//! Metni UTF-8'e çevirme.
use alloc::string::String;
use alloc::vec::Vec;

/// WHATWG gibi: iso-8859-1 windows-1252, iso-8859-9 windows-1254 sayılır.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kod {
    Utf8,
    W1252,
    W1254,
}

const W80: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}', '\u{90}', '‘',
    '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
];

/// Bu kadar baştan `<meta charset>` aranır.
pub const META: usize = 4096;

fn adindan(ad: &str) -> Option<Kod> {
    Some(match ad.trim_matches(|c: char| c.is_ascii_whitespace() || c == '"' || c == '\'').to_ascii_lowercase().as_str() {
        "utf-8" | "utf8" => Kod::Utf8,
        "iso-8859-1" | "iso8859-1" | "latin1" | "windows-1252" | "cp1252" | "us-ascii" | "ascii" => Kod::W1252,
        "iso-8859-9" | "iso8859-9" | "latin5" | "windows-1254" | "cp1254" => Kod::W1254,
        _ => return None,
    })
}

/// `charset=` değerini bulur; `s` küçük harfli olmalı.
fn charset(s: &str) -> Option<Kod> {
    let mut s = s;
    while let Some(i) = s.find("charset") {
        s = &s[i + 7..];
        if let Some(v) = s.trim_start().strip_prefix('=') {
            let v = v.trim_start_matches([' ', '"', '\'']);
            return adindan(v.split([';', '"', '\'', ' ', '/', '>']).next()?);
        }
    }
    None
}

/// `Content-Type` metin mi? Tür yoksa içinde NUL olmayan başlangıç metin sayılır.
pub fn metin_mi(tur: &str, bas: &[u8]) -> bool {
    let t = tur.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    match t.as_str() {
        "" => !bas[..bas.len().min(512)].contains(&0),
        t => t.starts_with("text/") || t.ends_with("+xml") || t == "application/xml",
    }
}

impl Kod {
    /// Sıra: bayt imzası, başlık, `<meta>`; hiçbiri yoksa UTF-8.
    pub fn bul(tur: &str, bas: &[u8]) -> Self {
        if bas.starts_with(b"\xEF\xBB\xBF") {
            return Self::Utf8;
        }
        if let Some(k) = charset(&tur.to_ascii_lowercase()) {
            return k;
        }
        let s = String::from_utf8_lossy(&bas[..bas.len().min(META)]).to_ascii_lowercase();
        let etiketler = s.split("<meta").skip(1).filter_map(|m| m.split('>').next());
        etiketler.filter_map(charset).next().unwrap_or(Self::Utf8)
    }
}

/// Parça parça çevirir; NUL boşluk olur, bozuk UTF-8 `U+FFFD`.
pub struct Cevirici {
    kod: Kod,
    /// Parçanın sonunda yarım kalan UTF-8 harfi.
    yarim: Vec<u8>,
    ilk: bool,
}

impl Cevirici {
    pub fn new(kod: Kod) -> Self {
        Self { kod, yarim: Vec::new(), ilk: true }
    }

    pub fn ekle(&mut self, girdi: &[u8], o: &mut Vec<u8>) {
        let bas = o.len();
        if self.kod == Kod::Utf8 {
            let birlesik;
            let mut s = if self.yarim.is_empty() {
                girdi
            } else {
                self.yarim.extend_from_slice(girdi);
                birlesik = core::mem::take(&mut self.yarim);
                &birlesik
            };
            loop {
                match core::str::from_utf8(s) {
                    Ok(_) => {
                        o.extend_from_slice(s);
                        break;
                    }
                    Err(e) => {
                        let (iyi, kalan) = s.split_at(e.valid_up_to());
                        o.extend_from_slice(iyi);
                        let Some(n) = e.error_len() else {
                            self.yarim = kalan.to_vec();
                            break;
                        };
                        o.extend_from_slice("\u{FFFD}".as_bytes());
                        s = &kalan[n..];
                    }
                }
            }
        } else {
            for &b in girdi {
                let c = match (b, self.kod) {
                    (0..0x80, _) => {
                        o.push(b);
                        continue;
                    }
                    (0x8E | 0x9E, Kod::W1254) => b as char,
                    (0x80..0xA0, _) => W80[b as usize - 0x80],
                    (0xD0, Kod::W1254) => 'Ğ',
                    (0xDD, Kod::W1254) => 'İ',
                    (0xDE, Kod::W1254) => 'Ş',
                    (0xF0, Kod::W1254) => 'ğ',
                    (0xFD, Kod::W1254) => 'ı',
                    (0xFE, Kod::W1254) => 'ş',
                    _ => b as char,
                };
                o.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
            }
        }
        for b in &mut o[bas..] {
            if *b == 0 {
                *b = b' ';
            }
        }
        // Bayt imzası metnin parçası değildir.
        if self.ilk && o.len() - bas >= 3 {
            self.ilk = false;
            if o[bas..].starts_with(b"\xEF\xBB\xBF") {
                o.drain(bas..bas + 3);
            }
        }
    }

    pub fn bitir(self, o: &mut Vec<u8>) {
        if !self.yarim.is_empty() {
            o.extend_from_slice("\u{FFFD}".as_bytes());
        }
    }
}
