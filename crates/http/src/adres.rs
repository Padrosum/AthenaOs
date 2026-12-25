//! http(s) adresleri: çözümleme ve RFC 3986 birleştirme.
use crate::Sonuc;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

const EN_UZUN: usize = 16 << 10;

/// `yol` hep `/` ile başlar; `yol`, `sorgu` ve `capa` yalnız görünür ASCII içerir.
#[derive(Clone, Debug, PartialEq)]
pub struct Adres {
    pub tls: bool,
    pub ad: String,
    pub kapi: u16,
    pub yol: String,
    pub sorgu: Option<String>,
    pub capa: Option<String>,
}

/// Baştaki ve sondaki boşlukları, içteki sekme ve satır sonlarını atar.
fn temizle(s: &str) -> Sonuc<String> {
    if s.len() > EN_UZUN {
        return Err("Adres çok uzun");
    }
    Ok(s.trim_matches(|c: char| c <= ' ').chars().filter(|c| !matches!(c, '\t' | '\r' | '\n')).collect())
}

/// Adreste duramayan baytları `%XX` yapar; var olan `%`lere dokunmaz.
fn kodla(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_graphic() && !b"\"<>\\^`{|}".contains(&b) {
            o.push(b as char);
        } else {
            o += &format!("%{b:02X}");
        }
    }
    o
}

/// Form alanı: boşluk `+`, ötekiler `%XX`.
pub fn form_kodla(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b' ' => o.push('+'),
            b if b.is_ascii_alphanumeric() || b"*-._".contains(&b) => o.push(b as char),
            b => o += &format!("%{b:02X}"),
        }
    }
    o
}

/// `.` ve `..` parçalarını yutar.
fn sadelestir(yol: &str) -> String {
    let mut p: Vec<&str> = Vec::new();
    let mut it = yol.strip_prefix('/').unwrap_or(yol).split('/').peekable();
    while let Some(s) = it.next() {
        let nokta = matches!(s, "." | "..");
        if s == ".." {
            p.pop();
        }
        if !nokta {
            p.push(s);
        } else if it.peek().is_none() {
            p.push("");
        }
    }
    format!("/{}", p.join("/"))
}

/// `yol?sorgu#çapa`yı böler; sorgudan önceki `\` işareti `/` sayılır.
fn bol(s: &str) -> (String, Option<String>, Option<String>) {
    let (s, capa) = s.split_once('#').map_or((s, None), |(a, b)| (a, Some(kodla(b))));
    let (yol, sorgu) = s.split_once('?').map_or((s, None), |(a, b)| (a, Some(kodla(b))));
    (kodla(&yol.replace('\\', "/")), sorgu, capa)
}

/// Başta şema varsa adı ve kalanı.
fn sema(s: &str) -> Option<(&str, &str)> {
    let (a, b) = s.split_once(':')?;
    let uygun = a.starts_with(|c: char| c.is_ascii_alphabetic())
        && a.bytes().all(|c| c.is_ascii_alphanumeric() || b"+-.".contains(&c));
    uygun.then_some((a, b))
}

fn ad_uygun(ad: &str) -> bool {
    let harf = |c: u8| c.is_ascii_alphanumeric() || c == b'-' || c == b'_';
    let ad = ad.strip_suffix('.').unwrap_or(ad);
    ad.len() <= 253 && ad.split('.').all(|p| (1..=63).contains(&p.len()) && p.bytes().all(harf))
}

impl Adres {
    pub fn coz(s: &str) -> Sonuc<Self> {
        let s = temizle(s)?;
        let (sm, kalan) = sema(&s).ok_or("Adres http:// ya da https:// ile başlamalı")?;
        let tls = match sm.to_ascii_lowercase().as_str() {
            "http" => false,
            "https" => true,
            _ => return Err("Yalnız http ve https adresleri açılır"),
        };
        let cift = |c: char| c == '/' || c == '\\';
        let kalan = kalan.strip_prefix(cift).and_then(|k| k.strip_prefix(cift));
        let kalan = kalan.ok_or("Adres http:// ya da https:// ile başlamalı")?;
        let son = kalan.find(['/', '\\', '?', '#']).unwrap_or(kalan.len());
        let (yetki, yol) = kalan.split_at(son);
        let yetki = yetki.rsplit_once('@').map_or(yetki, |(_, y)| y);
        let (ad, kapi) = match yetki.rsplit_once(':') {
            _ if yetki.starts_with('[') => return Err("IPv6 adresleri desteklenmiyor"),
            Some((ad, "")) => (ad, None),
            Some((ad, k)) => {
                let k = k.bytes().all(|b| b.is_ascii_digit()).then(|| k.parse::<u16>().ok()).flatten();
                (ad, Some(k.filter(|k| *k != 0).ok_or("Adresteki kapı numarası geçersiz")?))
            }
            None => (yetki, None),
        };
        if !ad.is_ascii() {
            return Err("Türkçe harfli alan adı desteklenmiyor (xn-- ile başlayan adını yaz)");
        }
        if !ad_uygun(ad) {
            return Err("Adresteki sunucu adı geçersiz");
        }
        let (yol, sorgu, capa) = bol(yol);
        let kapi = kapi.unwrap_or(if tls { 443 } else { 80 });
        Ok(Self { tls, ad: ad.to_ascii_lowercase(), kapi, yol: sadelestir(&yol), sorgu, capa })
    }

    /// `goreli`yi bu adrese göre çözer; sonuç http(s) değilse `None`.
    pub fn birlestir(&self, goreli: &str) -> Option<Self> {
        let g = temizle(goreli).ok()?;
        if sema(&g).is_some() {
            return Self::coz(&g).ok();
        }
        if g.replace('\\', "/").starts_with("//") {
            return Self::coz(&format!("{}:{g}", if self.tls { "https" } else { "http" })).ok();
        }
        let (yol, sorgu, capa) = bol(&g);
        let mut o = Self { capa, ..self.clone() };
        if yol.is_empty() {
            if sorgu.is_some() {
                o.sorgu = sorgu;
            }
            return Some(o);
        }
        o.sorgu = sorgu;
        o.yol = if yol.starts_with('/') {
            sadelestir(&yol)
        } else {
            let klasor = self.yol.rfind('/').map_or("/", |i| &self.yol[..=i]);
            sadelestir(&format!("{klasor}{yol}"))
        };
        Some(o)
    }

    /// `Host` başlığı: olağan kapı yazılmaz.
    pub fn sunucu(&self) -> String {
        match (self.tls, self.kapi) {
            (true, 443) | (false, 80) => self.ad.clone(),
            _ => format!("{}:{}", self.ad, self.kapi),
        }
    }

    /// İstek satırındaki yol.
    pub fn hedef(&self) -> String {
        self.sorgu.as_ref().map_or(self.yol.clone(), |s| format!("{}?{s}", self.yol))
    }
}

impl fmt::Display for Adres {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "http{}://{}{}", if self.tls { "s" } else { "" }, self.sunucu(), self.hedef())?;
        self.capa.as_ref().map_or(Ok(()), |c| write!(f, "#{c}"))
    }
}
