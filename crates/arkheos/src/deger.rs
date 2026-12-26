//! Değerler ve hatalar.
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::fmt::{self, Write};

/// İç içe liste ve sözlüklerin en çok derinliği; yazma ve silme özyinelemelidir.
pub const DERIN: u16 = 200;

#[derive(Clone, Debug)]
pub enum Deger {
    Bos,
    Mantik(bool),
    Tam(i64),
    Ondalik(f64),
    Metin(Rc<str>),
    Liste(Rc<Liste>),
    Sozluk(Rc<Sozluk>),
    /// `1..10`, iki ucu da içinde.
    Aralik(i64, i64),
}
use Deger::*;

#[derive(Clone, Default, Debug)]
pub struct Liste {
    pub v: Vec<Deger>,
    pub derin: u16,
}

/// Ekleme sırasını korur.
#[derive(Clone, Default, Debug)]
pub struct Sozluk {
    pub v: Vec<(Rc<str>, Deger)>,
    yer: BTreeMap<Rc<str>, usize>,
    pub derin: u16,
}

impl Sozluk {
    pub fn al(&self, k: &str) -> Option<&Deger> {
        self.yer.get(k).map(|i| &self.v[*i].1)
    }
    pub fn al_mut(&mut self, k: &str) -> Option<&mut Deger> {
        self.yer.get(k).map(|i| &mut self.v[*i].1)
    }
    pub fn koy(&mut self, k: Rc<str>, d: Deger) {
        self.derin = self.derin.max(d.derin() + 1);
        match self.yer.get(&k) {
            Some(i) => self.v[*i].1 = d,
            None => {
                self.yer.insert(k.clone(), self.v.len());
                self.v.push((k, d));
            }
        }
    }
    pub fn cikar(&mut self, k: &str) -> Option<Deger> {
        let i = self.yer.remove(k)?;
        self.yer.values_mut().filter(|y| **y > i).for_each(|y| *y -= 1);
        Some(self.v.remove(i).1)
    }
}

impl Deger {
    pub fn metin(s: impl Into<Rc<str>>) -> Self {
        Metin(s.into())
    }
    pub fn liste(v: Vec<Deger>) -> Self {
        let derin = 1 + v.iter().map(Deger::derin).max().unwrap_or(0);
        Liste(Rc::new(self::Liste { v, derin }))
    }
    pub fn sozluk(v: impl IntoIterator<Item = (&'static str, Deger)>) -> Self {
        let mut s = self::Sozluk::default();
        v.into_iter().for_each(|(k, d)| s.koy(k.into(), d));
        Sozluk(Rc::new(s))
    }
    pub fn derin(&self) -> u16 {
        match self {
            Liste(l) => l.derin.max(1),
            Sozluk(s) => s.derin.max(1),
            _ => 0,
        }
    }
    pub fn dogru(&self) -> bool {
        !matches!(self, Bos | Mantik(false))
    }
    pub fn tur(&self) -> &'static str {
        match self {
            Bos => "boş",
            Mantik(_) => "mantık",
            Tam(_) | Ondalik(_) => "sayı",
            Metin(_) => "metin",
            Liste(_) => "liste",
            Sozluk(_) => "sözlük",
            Aralik(..) => "aralık",
        }
    }
    pub fn sayi(&self) -> Option<f64> {
        match self {
            Tam(n) => Some(*n as f64),
            Ondalik(f) => Some(*f),
            _ => None,
        }
    }
    pub fn esit(&self, o: &Deger) -> bool {
        match (self, o) {
            (Bos, Bos) => true,
            (Mantik(a), Mantik(b)) => a == b,
            (Tam(a), Tam(b)) => a == b,
            (Tam(_) | Ondalik(_), Tam(_) | Ondalik(_)) => self.sayi() == o.sayi(),
            (Metin(a), Metin(b)) => a == b,
            (Aralik(a, b), Aralik(c, d)) => (a, b) == (c, d),
            (Liste(a), Liste(b)) => a.v.len() == b.v.len() && a.v.iter().zip(&b.v).all(|(a, b)| a.esit(b)),
            (Sozluk(a), Sozluk(b)) => {
                a.v.len() == b.v.len() && a.v.iter().all(|(k, d)| b.al(k).is_some_and(|e| d.esit(e)))
            }
            _ => false,
        }
    }
    /// Yalnız iki sayı ya da iki metin karşılaştırılır.
    pub fn sirala(&self, o: &Deger) -> Option<Ordering> {
        match (self, o) {
            (Tam(a), Tam(b)) => Some(a.cmp(b)),
            (Metin(a), Metin(b)) => Some(turkce_sira(a, b)),
            _ => self.sayi()?.partial_cmp(&o.sayi()?),
        }
    }
}

/// Listenin içinde metin tırnaklı görünür, tek başına tırnaksız.
impl fmt::Display for Deger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Metin(s) => f.write_str(s),
            d => d.kaynak(f),
        }
    }
}

impl Deger {
    pub fn kaynak(&self, f: &mut dyn Write) -> fmt::Result {
        match self {
            Bos => f.write_str("boş"),
            Mantik(b) => f.write_str(if *b { "doğru" } else { "yanlış" }),
            Tam(n) => write!(f, "{n}"),
            Ondalik(n) => write!(f, "{n}"),
            Aralik(a, b) => write!(f, "{a}..{b}"),
            Metin(s) => tirnakli(s, f),
            Liste(l) => {
                f.write_str("[")?;
                for (i, d) in l.v.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    d.kaynak(f)?;
                }
                f.write_str("]")
            }
            Sozluk(s) => {
                f.write_str("{")?;
                for (i, (k, d)) in s.v.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    tirnakli(k, f)?;
                    f.write_str(": ")?;
                    d.kaynak(f)?;
                }
                f.write_str("}")
            }
        }
    }
}

fn tirnakli(s: &str, f: &mut dyn Write) -> fmt::Result {
    f.write_str("\"")?;
    for c in s.chars() {
        match c {
            '\n' => f.write_str("\\n")?,
            '\t' => f.write_str("\\t")?,
            '"' | '\\' => {
                f.write_str("\\")?;
                f.write_char(c)?;
            }
            c => f.write_char(c)?,
        }
    }
    f.write_str("\"")
}

pub fn buyuk(s: &str) -> String {
    s.chars().flat_map(|c| if c == 'i' { 'İ' } else { c }.to_uppercase()).collect()
}
pub fn kucuk(s: &str) -> String {
    let c = |c| match c {
        'I' => 'ı',
        'İ' => 'i',
        c => c,
    };
    s.chars().flat_map(|x| c(x).to_lowercase()).collect()
}

/// Sözlük sırası: c, ç, d ... ı, i; harf boyu yalnız eşitlikte sayılır.
fn turkce_sira(a: &str, b: &str) -> Ordering {
    const ABC: &str = "abcçdefgğhıijklmnoöpqrsştuüvwxyz";
    fn sira(c: char) -> u32 {
        let c = match c {
            'I' => 'ı',
            'İ' => 'i',
            c => c.to_lowercase().next().unwrap_or(c),
        };
        if let Some(i) = ABC.chars().position(|x| x == c) {
            return 0x100 + i as u32;
        }
        if c.is_ascii() { c as u32 } else { 0x1000 + c as u32 }
    }
    a.chars().map(sira).cmp(b.chars().map(sira)).then_with(|| a.cmp(b))
}

#[derive(Debug, Clone, Default)]
pub struct Hata {
    pub mesaj: String,
    pub ipucu: Option<String>,
    pub yer: Option<u32>,
    /// Kaynak yarım: kabuk devam satırı ister.
    pub eksik: bool,
    /// Kullanıcı kesti; `dene` yakalamaz.
    pub kesildi: bool,
}

impl Hata {
    pub fn yeni(m: impl Into<String>) -> Self {
        Hata { mesaj: m.into(), ..Default::default() }
    }
    pub fn yerde(yer: u32, m: impl Into<String>) -> Self {
        Hata { yer: Some(yer), ..Self::yeni(m) }
    }
    pub fn ipucu(mut self, m: impl Into<String>) -> Self {
        self.ipucu = Some(m.into());
        self
    }
}
