//! Kasanın içindeki XML. Yalnız KeePass'ın yazdığı kadarı: öğeler, öznitelikler, `&` kaçışları,
//! CDATA; DTD ve ad alanı yoktur.
use crate::{Akis, Alan, Hata, Kasa, Kayit, Sonuc};
use aes::cipher::StreamCipher;
use alloc::string::String;
use alloc::vec::Vec;
use zeroize::Zeroizing;

/// İç içe öğe sınırı.
const DERIN: usize = 200;

enum Parca<'a> {
    /// ad, öznitelikler, kendi kendini kapatan mı
    Ac(&'a str, &'a str, bool),
    Kapat(&'a str),
    Yazi(&'a str, bool),
}

struct Okur<'a>(&'a str);

impl<'a> Okur<'a> {
    /// `son`a kadarını alır, `son`u atlar.
    fn kadar(&mut self, son: &str) -> Sonuc<&'a str> {
        let (a, b) = self.0.split_once(son).ok_or(Hata::Bozuk)?;
        self.0 = b;
        Ok(a)
    }

    fn sonraki(&mut self) -> Sonuc<Option<Parca<'a>>> {
        loop {
            if self.0.is_empty() {
                return Ok(None);
            }
            if !self.0.starts_with('<') {
                let n = self.0.find('<').unwrap_or(self.0.len());
                let (a, b) = self.0.split_at(n);
                self.0 = b;
                return Ok(Some(Parca::Yazi(a, true)));
            }
            if let Some(k) = self.0.strip_prefix("<![CDATA[") {
                self.0 = k;
                return self.kadar("]]>").map(|s| Some(Parca::Yazi(s, false)));
            }
            if self.0.starts_with("<!--") {
                self.kadar("-->")?;
            } else if self.0.starts_with("<?") {
                self.kadar("?>")?;
            } else if self.0.starts_with("<!") {
                return Err(Hata::Bozuk);
            } else {
                self.0 = &self.0[1..];
                let e = self.kadar(">")?;
                if let Some(ad) = e.strip_prefix('/') {
                    return Ok(Some(Parca::Kapat(ad.trim_end())));
                }
                let bos = e.ends_with('/');
                let e = e.strip_suffix('/').unwrap_or(e);
                let (ad, oz) = e.split_once(|c: char| c.is_ascii_whitespace()).unwrap_or((e, ""));
                return Ok(Some(Parca::Ac(ad, oz, bos)));
            }
        }
    }
}

fn kacis(s: &str, out: &mut String) -> Sonuc<()> {
    let mut s = s;
    while let Some((a, b)) = s.split_once('&') {
        out.push_str(a);
        let (k, b) = b.split_once(';').ok_or(Hata::Bozuk)?;
        out.push(match k {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "quot" => '"',
            "apos" => '\'',
            _ => {
                let n = k.strip_prefix('#').ok_or(Hata::Bozuk)?;
                let n = n.strip_prefix('x').map_or_else(|| n.parse(), |h| u32::from_str_radix(h, 16));
                n.ok().and_then(char::from_u32).ok_or(Hata::Bozuk)?
            }
        });
        s = b;
    }
    out.push_str(s);
    Ok(())
}

fn base64(s: &str) -> Sonuc<Zeroizing<Vec<u8>>> {
    let mut out = Zeroizing::new(Vec::with_capacity(s.len() / 4 * 3 + 3));
    let (mut bits, mut n) = (0u32, 0);
    for c in s.trim_end().trim_end_matches('=').bytes().filter(|c| !c.is_ascii_whitespace()) {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err(Hata::Bozuk),
        };
        bits = bits << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    Ok(out)
}

/// Öğenin yazısı. Korumalı değer akıştan her durumda geçirilir: atlanan bir değer sonrakileri bozar.
struct Deger {
    yazi: Zeroizing<String>,
    gizli: bool,
}

/// Açık duran grup.
struct Grup {
    kimlik: String,
    ad: String,
}

pub fn oku(s: &str, mut akis: Akis) -> Sonuc<Kasa> {
    let mut o = Okur(s.trim_start_matches('\u{feff}'));
    let mut yol: Vec<&str> = Vec::new();
    let mut gruplar: Vec<Grup> = Vec::new();
    let mut kasa = Kasa { ad: String::new(), kayitlar: Vec::new() };
    // Kaydın yanında kaldığı grupların kimlikleri: çöp kutusu ancak sonda ayıklanır.
    let mut yer: Vec<Vec<String>> = Vec::new();
    let mut cop = String::new();
    let mut kayit: Option<Kayit> = None;
    let mut gecmis = 0;
    let mut alan = Alan::default();
    let mut d = Deger { yazi: Zeroizing::default(), gizli: false };
    let mut kok = false;
    while let Some(p) = o.sonraki()? {
        let (ad, kapat) = match p {
            Parca::Yazi(y, kacisli) => {
                // Büyürken taşınan yazının eski yeri silinmeden kalırdı.
                if d.yazi.is_empty() {
                    d.yazi = Zeroizing::new(String::with_capacity(y.len()));
                }
                if kacisli { kacis(y, &mut d.yazi)? } else { d.yazi.push_str(y) }
                continue;
            }
            Parca::Ac(ad, oz, bos) => {
                if yol.is_empty() && (ad != "KeePassFile" || kok) || yol.len() >= DERIN {
                    return Err(Hata::Bozuk);
                }
                kok = true;
                d.yazi = Zeroizing::default();
                d.gizli = oz.split_ascii_whitespace().any(|o| o.eq_ignore_ascii_case("Protected=\"True\""));
                match ad {
                    "Group" => gruplar.push(Grup { kimlik: String::new(), ad: String::new() }),
                    "History" => gecmis += 1,
                    "Entry" if gecmis == 0 => {
                        if kayit.is_some() {
                            return Err(Hata::Bozuk);
                        }
                        kayit = Some(Kayit::default());
                    }
                    "String" => alan = Alan::default(),
                    _ => {}
                }
                yol.push(ad);
                (ad, bos)
            }
            Parca::Kapat(ad) => (ad, true),
        };
        if !kapat {
            continue;
        }
        if yol.pop() != Some(ad) {
            return Err(Hata::Bozuk);
        }
        let mut yazi = core::mem::take(&mut d.yazi);
        let gizli = core::mem::take(&mut d.gizli);
        if gizli && !yazi.is_empty() {
            let mut b = base64(&yazi)?;
            akis.try_apply_keystream(&mut b).map_err(|_| Hata::Bozuk)?;
            yazi = Zeroizing::new(core::str::from_utf8(&b).map_err(|_| Hata::Bozuk)?.into());
        }
        let ust = yol.last().copied().unwrap_or("");
        match (ust, ad) {
            ("Meta", "DatabaseName") => kasa.ad = String::from(yazi.trim()),
            ("Meta", "RecycleBinUUID") => cop = String::from(yazi.trim()),
            ("Group", "UUID") => if let Some(g) = gruplar.last_mut() { g.kimlik = String::from(yazi.trim()) },
            ("Group", "Name") => if let Some(g) = gruplar.last_mut() { g.ad = String::from(yazi.trim()) },
            ("String", "Key") => alan.ad = String::from(yazi.as_str()),
            ("String", "Value") => (alan.deger, alan.gizli) = (yazi, gizli),
            (_, "Group") => _ = gruplar.pop(),
            (_, "History") => gecmis -= 1,
            ("Entry", "String") if gecmis == 0 => if let Some(k) = &mut kayit {
                let a = core::mem::take(&mut alan);
                match a.ad.as_str() {
                    "Title" => k.baslik = String::from(a.deger.as_str()),
                    "UserName" => k.kullanici = a.deger,
                    "Password" => k.parola = a.deger,
                    "URL" => k.adres = String::from(a.deger.as_str()),
                    "Notes" => k.not = a.deger,
                    _ => k.diger.push(a),
                }
            },
            (_, "Entry") if gecmis == 0 => if let Some(mut k) = kayit.take() {
                // Kök grubun adı kasanındır, yolda yazılmaz.
                let adlar: Vec<&str> = gruplar.iter().skip(1).map(|g| g.ad.as_str()).collect();
                k.grup = adlar.join("/");
                kasa.kayitlar.push(k);
                yer.push(gruplar.iter().map(|g| g.kimlik.clone()).collect());
            },
            _ => {}
        }
    }
    if !yol.is_empty() || !kok {
        return Err(Hata::Bozuk);
    }
    // Çöp kutusu yoksa kimliği sıfırdır.
    if !cop.is_empty() && cop != "AAAAAAAAAAAAAAAAAAAAAA==" {
        let mut i = 0;
        kasa.kayitlar.retain(|_| {
            i += 1;
            !yer[i - 1].contains(&cop)
        });
    }
    Ok(kasa)
}
