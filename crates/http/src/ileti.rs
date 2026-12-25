//! İstek yazma ve yanıt başlığı okuma.
use crate::{Adres, Govde, Sonuc};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// Yanıt başlığının tamamı en çok bu kadar.
pub const EN_BUYUK_BAS: usize = 64 << 10;
const EN_COK_ALAN: usize = 256;

#[derive(Debug, Default)]
pub struct Bas {
    pub durum: u16,
    alanlar: Vec<(String, String)>,
}

/// Boş satırın sonrası; başlık daha bitmediyse `None`.
fn son(buf: &[u8]) -> Option<usize> {
    let mut bas = 0;
    for (i, _) in buf.iter().enumerate().filter(|(_, b)| **b == b'\n') {
        if matches!(&buf[bas..i], b"" | b"\r") && bas > 0 {
            return Some(i + 1);
        }
        bas = i + 1;
    }
    None
}

impl Bas {
    /// Başlık tamsa onu ve uzunluğunu verir, daha gelecekse `None`.
    pub fn oku(buf: &[u8]) -> Sonuc<Option<(Self, usize)>> {
        const HTTP: &[u8] = b"HTTP/1.";
        if !HTTP.starts_with(&buf[..buf.len().min(HTTP.len())]) {
            return Err("Sunucu HTTP konuşmuyor");
        }
        let buyuk = "Yanıt başlığı çok büyük";
        let Some(n) = son(&buf[..buf.len().min(EN_BUYUK_BAS)]) else {
            return if buf.len() >= EN_BUYUK_BAS { Err(buyuk) } else { Ok(None) };
        };
        let metin = String::from_utf8_lossy(&buf[..n]);
        let mut satirlar = metin.split('\n').map(|s| s.strip_suffix('\r').unwrap_or(s));
        let durum = satirlar.next().unwrap_or("").get(HTTP.len() + 1..).unwrap_or("");
        let durum = durum.strip_prefix(' ').unwrap_or("").split(' ').next().unwrap_or("");
        let durum = match durum.parse() {
            Ok(d @ 100..=999) if durum.len() == 3 => d,
            _ => return Err("Yanıtın durum satırı bozuk"),
        };
        let mut o = Self { durum, alanlar: Vec::new() };
        for s in satirlar.take_while(|s| !s.is_empty()) {
            if s.starts_with([' ', '\t']) {
                // Eski usul katlanmış satır: öncekinin sürüyor hali.
                if let Some((_, v)) = o.alanlar.last_mut() {
                    v.push(' ');
                    v.push_str(s.trim());
                }
                continue;
            }
            let Some((ad, deger)) = s.split_once(':') else { continue };
            if o.alanlar.len() == EN_COK_ALAN {
                return Err(buyuk);
            }
            o.alanlar.push((ad.trim_end().to_string(), deger.trim().to_string()));
        }
        Ok(Some((o, n)))
    }

    fn hepsi<'a>(&'a self, ad: &'a str) -> impl Iterator<Item = &'a str> {
        self.alanlar.iter().filter(move |(a, _)| a.eq_ignore_ascii_case(ad)).map(|(_, v)| v.as_str())
    }

    /// Alanın değeri; yinelenmişse virgülle birleşik, yoksa boş.
    pub fn alan(&self, ad: &str) -> String {
        self.hepsi(ad).collect::<Vec<_>>().join(", ")
    }

    /// Gövdenin nerede biteceği (RFC 9112, 6.3).
    pub fn govde(&self) -> Sonuc<Govde> {
        if matches!(self.durum, 100..=199 | 204 | 304) {
            return Ok(Govde::uzunluk(0));
        }
        let te = self.alan("Transfer-Encoding");
        if te.eq_ignore_ascii_case("chunked") {
            return Ok(Govde::parcali());
        }
        if !te.is_empty() && !te.eq_ignore_ascii_case("identity") {
            return Err("Desteklenmeyen aktarım kodlaması");
        }
        let cl = self.alan("Content-Length");
        if cl.is_empty() {
            return Ok(Govde::kapanisa_dek());
        }
        let bozuk = "Content-Length bozuk";
        let mut boylar = cl.split(',').map(|s| {
            let s = s.trim();
            let sayi = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
            sayi.then(|| s.parse::<u64>().ok()).flatten().ok_or(bozuk)
        });
        let ilk = boylar.next().ok_or(bozuk)??;
        for b in boylar {
            if b? != ilk {
                return Err(bozuk);
            }
        }
        Ok(Govde::uzunluk(ilk))
    }

    /// Gövde gzip'li mi? Başka sıkıştırma istenmez, gelirse hatadır.
    pub fn gzip(&self) -> Sonuc<bool> {
        match self.alan("Content-Encoding").to_ascii_lowercase().as_str() {
            "" | "identity" => Ok(false),
            "gzip" | "x-gzip" => Ok(true),
            _ => Err("Desteklenmeyen sıkıştırma"),
        }
    }
}

/// Gönderilecek isteğin tamamı. `govde`: içerik ve türü; varsa POST olur.
pub fn istek(a: &Adres, ajan: &str, govde: Option<(&[u8], &str)>) -> Vec<u8> {
    let mut s = format!(
        "{} {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {ajan}\r\nAccept: text/html,text/*;q=0.9,*/*;q=0.5\r\n\
         Accept-Language: tr,en;q=0.5\r\nAccept-Encoding: gzip\r\nConnection: close\r\n",
        if govde.is_some() { "POST" } else { "GET" },
        a.hedef(),
        a.sunucu(),
    );
    let mut veri: &[u8] = &[];
    if let Some((v, tur)) = govde {
        // Türün içindeki satır sonu yeni başlık açamasın.
        let tur: String = tur.chars().filter(|c| (' '..='~').contains(c)).collect();
        let tur = if tur.is_empty() { "application/x-www-form-urlencoded" } else { &tur };
        s += &format!("Content-Type: {tur}\r\nContent-Length: {}\r\n", v.len());
        veri = v;
    }
    s += "\r\n";
    let mut o = s.into_bytes();
    o.extend_from_slice(veri);
    o
}

/// Yanıt yönlendiriyorsa yeni adres ve gövdenin (POST) korunup korunmayacağı.
pub fn yonlendirme(a: &Adres, b: &Bas) -> Sonuc<Option<(Adres, bool)>> {
    if !matches!(b.durum, 301 | 302 | 303 | 307 | 308) {
        return Ok(None);
    }
    let Some(yer) = b.hepsi("Location").next().filter(|y| !y.is_empty()) else { return Ok(None) };
    let mut yeni = a.birlestir(yer).ok_or("Yönlendirilen adres açılamıyor")?;
    if yeni.capa.is_none() {
        yeni.capa = a.capa.clone();
    }
    Ok(Some((yeni, matches!(b.durum, 307 | 308))))
}
