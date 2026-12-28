//! Kur'an metni ve Elmalılı Hamdi Yazır meali. Metinler sıkıştırılmış gömülüdür, [`Kuran::ac`] açar.
//! Kaynakları ve kullanım koşulları `veri/KAYNAK.md` dosyasındadır.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
use core::ops::Range;

static ARAPCA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/arapca.z"));
static MEAL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/meal.z"));
static SURELER: &str = include_str!("../veri/sureler.txt");

pub const SURE: usize = 114;
pub const AYET: usize = 6236;

pub struct Sure {
    pub ad: &'static str,
    pub arapca: &'static str,
    pub ayet: usize,
    pub medine: bool,
    /// Öncesindeki ayetlerin sayısı.
    ilk: usize,
}

/// Bir metin ve ayetlerin içindeki yeri.
struct Metin {
    s: String,
    yer: Vec<Range<usize>>,
}

pub struct Kuran {
    pub sureler: Vec<Sure>,
    arapca: Metin,
    meal: Metin,
}

impl Metin {
    /// Her satır `sure|ayet|metin`; `#` ile başlayan ve boş satırlar atlanır.
    fn ac(z: &[u8]) -> Option<Self> {
        let s = String::from_utf8(miniz_oxide::inflate::decompress_to_vec(z).ok()?).ok()?;
        let mut yer = Vec::with_capacity(AYET);
        let mut at = 0;
        for l in s.split_inclusive('\n') {
            if !l.starts_with('#') && let Some((i, _)) = l.match_indices('|').nth(1) {
                yer.push(at + i + 1..at + l.trim_end().len());
            }
            at += l.len();
        }
        (yer.len() == AYET).then_some(Self { s, yer })
    }

    fn al(&self, i: usize) -> &str {
        &self.s[self.yer[i].clone()]
    }
}

/// Aramada ayrı sayılmayan yazımları birleştirir: büyük küçük harf, şapka, kesme imi, Türkçe harfin
/// noktasızı. Sonuç `out`a yazılır.
pub fn katla(s: &str, out: &mut String) {
    out.clear();
    for c in s.chars() {
        out.push(match c {
            '\'' | '’' | '‘' | '`' | '\u{307}' => continue,
            'I' | 'İ' | 'ı' | 'î' | 'Î' => 'i',
            'â' | 'Â' => 'a',
            'û' | 'Û' | 'ü' | 'Ü' => 'u',
            'ö' | 'Ö' => 'o',
            'ş' | 'Ş' => 's',
            'ç' | 'Ç' => 'c',
            'ğ' | 'Ğ' => 'g',
            c => c.to_ascii_lowercase(),
        });
    }
}

impl Kuran {
    /// `None`: bellek yetmedi ya da gömülü veri bozuk.
    pub fn ac() -> Option<Self> {
        let mut ilk = 0;
        let sureler: Vec<_> = SURELER.lines().filter_map(|l| {
            let mut p = l.split('|').skip(1);
            let ayet = p.next()?.parse().ok()?;
            let s = Sure { ayet, medine: p.next()? == "medine", ad: p.next()?, arapca: p.next()?, ilk };
            ilk += ayet;
            Some(s)
        }).collect();
        (sureler.len() == SURE && ilk == AYET).then_some(())?;
        Some(Self { sureler, arapca: Metin::ac(ARAPCA)?, meal: Metin::ac(MEAL)? })
    }

    /// Sıradaki yeri; sure ve ayet 1'den sayılır.
    fn sira(&self, sure: usize, ayet: usize) -> Option<usize> {
        let s = self.sureler.get(sure.checked_sub(1)?)?;
        (1..=s.ayet).contains(&ayet).then(|| s.ilk + ayet - 1)
    }

    /// Metinde ilk ayetin başına yazılan besmelenin boyu. Fâtiha'da besmele ayetin kendisidir,
    /// Tevbe'de yoktur.
    fn besmele_boyu(&self, sure: usize) -> usize {
        match self.sira(sure, 1) {
            Some(i) if sure != 1 && sure != 9 => self.arapca.al(i).match_indices(' ').nth(3).map_or(0, |b| b.0 + 1),
            _ => 0,
        }
    }

    /// Surenin başındaki besmele; Fâtiha ve Tevbe'de boş.
    pub fn besmele(&self, sure: usize) -> &str {
        self.sira(sure, 1).map_or("", |i| self.arapca.al(i)[..self.besmele_boyu(sure)].trim_end())
    }

    /// Ayetin Arapçası; ilk ayetin önündeki besmele [`Kuran::besmele`]dedir.
    pub fn ayet(&self, sure: usize, ayet: usize) -> &str {
        let bas = if ayet == 1 { self.besmele_boyu(sure) } else { 0 };
        self.sira(sure, ayet).map_or("", |i| &self.arapca.al(i)[bas..])
    }

    pub fn meal(&self, sure: usize, ayet: usize) -> &str {
        self.sira(sure, ayet).map_or("", |i| self.meal.al(i))
    }

    /// `2`, `2:255`, `bakara 255`, `ali imran`: sure ve ayet. Ayet yazılmadıysa 1.
    pub fn yer(&self, s: &str) -> Option<(usize, usize)> {
        let mut k = String::new();
        katla(s, &mut k);
        let mut p: Vec<&str> = k.split([' ', ':', '/', ',', '.', '-']).filter(|x| !x.is_empty() && *x != "suresi").collect();
        let ayet = match p.last()?.parse::<usize>() {
            Ok(n) if p.len() > 1 => {
                p.pop();
                n
            }
            _ => 1,
        };
        let ad = p.concat();
        let sure = ad.parse::<usize>().ok().or_else(|| {
            let mut adlar: Vec<String> = Vec::new();
            for s in &self.sureler {
                katla(s.ad, &mut k);
                adlar.push(k.chars().filter(|c| !matches!(c, ' ' | '-')).collect());
            }
            let bul = |f: &dyn Fn(&str) -> bool| adlar.iter().position(|a| f(a));
            bul(&|a| a == ad).or_else(|| bul(&|a| a.starts_with(&ad))).or_else(|| bul(&|a| a.contains(&ad))).map(|i| i + 1)
        })?;
        self.sira(sure, ayet).map(|_| (sure, ayet))
    }

    /// Mealinde `s` geçen, verilen yerden sonraki ilk ayet. Baştan aramak için `(0, 0)`.
    pub fn ara(&self, s: &str, sonra: (usize, usize)) -> Option<(usize, usize)> {
        let (mut aranan, mut m) = (String::new(), String::new());
        katla(s.trim(), &mut aranan);
        if aranan.is_empty() {
            return None;
        }
        let bas = self.sira(sonra.0, sonra.1).map_or(0, |i| i + 1);
        let i = (bas..AYET).find(|i| {
            katla(self.meal.al(*i), &mut m);
            m.contains(&aranan)
        })?;
        let sure = self.sureler.partition_point(|s| s.ilk <= i);
        Some((sure, i - self.sureler[sure - 1].ilk + 1))
    }
}
