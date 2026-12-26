//! Ayrıştırılmış program.
use crate::deger::Deger;
use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;

/// Ad numarası; adlar `Yorumcu`da durur.
pub type Ad = u32;

pub struct Dugum {
    /// Kaynaktaki yeri (bütün kaynaklar tek bir sayı doğrusundadır).
    pub p: u32,
    /// Ağacın bu düğümden aşağı derinliği; yürütme ve silme özyinelemelidir.
    pub d: u16,
    pub i: Ifade,
}

impl Dugum {
    pub fn yeni(p: u32, i: Ifade) -> Self {
        use Ifade::*;
        let cok = |v: &[Dugum]| v.iter().map(|d| d.d).max().unwrap_or(0);
        let blok = |b: &Option<Box<Blok>>| b.as_ref().map_or(0, |b| derin(&b.govde));
        let d = match &i {
            Sabit(_) | Yerel(_) | Ad(_) => 0,
            Metin(v) | Kabuk(v, _) => v.iter().map(|b| if let Bolum::Deger(d) = b { d.d } else { 0 }).max().unwrap_or(0),
            Liste(v) => cok(v),
            Sozluk(v) => v.iter().map(|(a, b)| a.d.max(b.d)).max().unwrap_or(0),
            Cagri { arg, blok: b, .. } => cok(arg).max(blok(b)),
            Alan(a, _) | Eksi(a) | Degil(a) => a.d,
            Degistir { hedef, arg, .. } => cok(arg).max(cok(&hedef.yol)),
            Dizin(a, b) | Ikili(_, a, b) | Ve(a, b) | Veya(a, b) => a.d.max(b.d),
        };
        Dugum { p, d: d.saturating_add(1), i }
    }
}

pub fn derin(v: &[Deyim]) -> u16 {
    v.iter().map(|d| d.d).max().unwrap_or(0)
}

pub enum Bolum {
    Yazi(Rc<str>),
    Deger(Dugum),
}

pub enum Ifade {
    Sabit(Deger),
    Metin(Vec<Bolum>),
    Liste(Vec<Dugum>),
    Sozluk(Vec<(Dugum, Dugum)>),
    Yerel(u16),
    /// En dıştaki değişken ya da değersiz çağrılan işlev.
    Ad(Ad),
    Cagri { ad: Ad, arg: Vec<Dugum>, blok: Option<Box<Blok>> },
    /// `nesne.ad`: sözlükte alan, yoksa `ad(nesne)`.
    Alan(Box<Dugum>, Ad),
    /// `liste.ekle(x)`, `liste.çıkar(i)`: değişkeni yerinde değiştirir.
    Degistir { hedef: Box<Hedef>, ekle: bool, arg: Vec<Dugum> },
    Dizin(Box<Dugum>, Box<Dugum>),
    Eksi(Box<Dugum>),
    Degil(Box<Dugum>),
    Ikili(Islec, Box<Dugum>, Box<Dugum>),
    Ve(Box<Dugum>, Box<Dugum>),
    Veya(Box<Dugum>, Box<Dugum>),
    Kabuk(Vec<Bolum>, bool),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Islec {
    Topla,
    Cikar,
    Carp,
    Bol,
    TamBol,
    Kalan,
    Us,
    Esit,
    Farkli,
    Kucuk,
    KucukEsit,
    Buyuk,
    BuyukEsit,
    Aralik,
}

#[derive(Clone, Copy)]
pub enum Kok {
    Yerel(u16),
    Genel(Ad),
}

pub struct Hedef {
    pub kok: Kok,
    pub ad: Ad,
    pub yol: Vec<Dugum>,
}

pub struct Blok {
    pub param: Vec<u16>,
    pub govde: Vec<Deyim>,
}

pub struct Deyim {
    pub p: u32,
    pub d: u16,
    pub i: Is,
}

impl Deyim {
    pub fn yeni(p: u32, i: Is) -> Self {
        let d = match &i {
            Is::Ifade(a) => a.d,
            Is::Ata(h, _, a) => h.yol.iter().map(|d| d.d).max().unwrap_or(0).max(a.d),
            Is::Eger(v, y) => v.iter().map(|(k, g)| k.d.max(derin(g))).max().unwrap_or(0).max(derin(y)),
            Is::Iken(a, g) | Is::Her(_, a, g) => a.d.max(derin(g)),
            Is::Dene(a, _, b) => derin(a).max(derin(b)),
            Is::Dondur(a) => a.as_ref().map_or(0, |a| a.d),
            Is::Dur | Is::Gec => 0,
        };
        Deyim { p, d: d.saturating_add(1), i }
    }
}

pub enum Is {
    Ifade(Dugum),
    Ata(Hedef, Option<Islec>, Dugum),
    Eger(Vec<(Dugum, Vec<Deyim>)>, Vec<Deyim>),
    Iken(Dugum, Vec<Deyim>),
    Her(Vec<Kok>, Dugum, Vec<Deyim>),
    Dene(Vec<Deyim>, Option<Kok>, Vec<Deyim>),
    Dondur(Option<Dugum>),
    Dur,
    Gec,
}

pub struct Islev {
    pub ad: Ad,
    /// Parametrelerin adı ve varsayılan değeri; yerleri 0'dan başlar.
    pub param: Vec<(Ad, Option<Dugum>)>,
    pub yer: u16,
    pub govde: Vec<Deyim>,
}
