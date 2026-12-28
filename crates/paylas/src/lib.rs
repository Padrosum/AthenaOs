//! `paylas` komutunun HTTP sunucusu: isteği çözer, neyin istendiğine karar verir, sayfayı yazar.
//!
//! Ağdan gelen hiçbir şeye güvenilmez. Her adres 6 haneli kodla başlar; yol parçaları `..`, `/` ve
//! denetim karakteri taşıyamaz; gelen dosyanın adı yeniden yazılır.
#![no_std]
extern crate alloc;

mod qr;
pub use qr::Qr;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// İstek başlığının en büyük boyu.
pub const EN_BUYUK_BAS: usize = 16 << 10;
const EN_UZUN_AD: usize = 120;

#[derive(Debug, PartialEq, Eq)]
pub struct Istek {
    pub gonderme: bool,
    pub hedef: String,
    pub boy: Option<u64>,
    /// İstemci gövdeyi yollamadan "100 Continue" bekliyor.
    pub bekliyor: bool,
}

/// Başlık bitmediyse `None`; bitince istek ve başlığın boyu. Hata: yanıtın durumu.
pub fn oku(buf: &[u8]) -> Result<Option<(Istek, usize)>, u16> {
    let Some(n) = buf.windows(4).position(|w| w == b"\r\n\r\n") else {
        return if buf.len() >= EN_BUYUK_BAS { Err(431) } else { Ok(None) };
    };
    let metin = core::str::from_utf8(&buf[..n]).map_err(|_| 400u16)?;
    let mut satir = metin.split("\r\n");
    let mut ilk = satir.next().unwrap_or("").split(' ');
    let (Some(yontem), Some(hedef), Some(surum), None) = (ilk.next(), ilk.next(), ilk.next(), ilk.next()) else {
        return Err(400);
    };
    if !surum.starts_with("HTTP/1.") || !hedef.starts_with('/') {
        return Err(400);
    }
    let gonderme = match yontem {
        "GET" => false,
        "POST" => true,
        _ => return Err(405),
    };
    let mut i = Istek { gonderme, hedef: hedef.into(), boy: None, bekliyor: false };
    for s in satir {
        let (ad, deger) = s.split_once(':').ok_or(400u16)?;
        let deger = deger.trim();
        if ad.eq_ignore_ascii_case("content-length") {
            // Çelişen iki boy ya da işaretli sayı kabul edilmez.
            if i.boy.is_some() || deger.is_empty() || !deger.bytes().all(|b| b.is_ascii_digit()) {
                return Err(400);
            }
            i.boy = Some(deger.parse().map_err(|_| 413u16)?);
        } else if ad.eq_ignore_ascii_case("transfer-encoding") {
            return Err(411);
        } else if ad.eq_ignore_ascii_case("expect") {
            i.bekliyor = deger.eq_ignore_ascii_case("100-continue");
        }
    }
    Ok(Some((i, n + 4)))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Yer {
    /// Kod soran sayfa.
    Giris,
    /// Doğru kod yazıldı; paylaşım sayfasına gidilir.
    Gir,
    YanlisKod,
    /// Paylaşılan klasörün içindeki klasör; kök boştur.
    Klasor(String),
    Dosya(String),
    /// Gelen dosyanın temizlenmiş adı.
    Gelen(String),
    Yok,
}

pub fn yer(i: &Istek, kod: &str) -> Yer {
    let (yol, soru) = i.hedef.split_once('?').unwrap_or((&i.hedef, ""));
    let alan = |ad: &str| soru.split('&').find_map(|p| p.strip_prefix(ad)?.strip_prefix('=')).unwrap_or("");
    let yol = &yol[1..];
    match (i.gonderme, yol) {
        (false, "") => return Yer::Giris,
        (false, "gir") => {
            let k: String = coz(alan("k")).unwrap_or_default().chars().filter(char::is_ascii_digit).collect();
            return if k == kod { Yer::Gir } else { Yer::YanlisKod };
        }
        _ => {}
    }
    let (bas, kalan) = yol.split_once('/').unwrap_or((yol, ""));
    if bas != kod {
        // Tarayıcının kendiliğinden istediği simge gibi adresler kod denemesi değildir.
        let deneme = !bas.is_empty() && bas.bytes().all(|b| b.is_ascii_digit());
        return if deneme { Yer::YanlisKod } else { Yer::Yok };
    }
    let ic = |s: &str| ic_yol(s);
    if i.gonderme {
        return if kalan == "g" { coz(alan("ad")).map_or(Yer::Yok, |a| Yer::Gelen(temiz_ad(&a))) } else { Yer::Yok };
    }
    if kalan.is_empty() {
        return Yer::Klasor(String::new());
    }
    match kalan.split_once('/') {
        Some(("k", y)) => ic(y).map_or(Yer::Yok, Yer::Klasor),
        Some(("d", y)) => ic(y).filter(|y| !y.is_empty()).map_or(Yer::Yok, Yer::Dosya),
        _ => Yer::Yok,
    }
}

/// `%XX` çözülmüş yazı; bozuksa `None`.
fn coz(s: &str) -> Option<String> {
    let mut o = Vec::with_capacity(s.len());
    let mut b = s.bytes();
    while let Some(c) = b.next() {
        o.push(match c {
            b'%' => {
                let mut hane = || (b.next()? as char).to_digit(16);
                (hane()? << 4 | hane()?) as u8
            }
            b'+' => b' ',
            c => c,
        });
    }
    String::from_utf8(o).ok()
}

/// Paylaşılan klasörün içinde kalan yol; parçalar ayrı ayrı çözülür, `%2F` ayırıcı sayılmaz.
fn ic_yol(s: &str) -> Option<String> {
    let mut o = String::new();
    for p in s.trim_end_matches('/').split('/') {
        // Yolda '+' boşluk değil, kendisidir.
        let p = coz(&p.replace('+', "%2B"))?;
        if p.is_empty() && s.trim_end_matches('/').is_empty() {
            return Some(o);
        }
        if p.is_empty() || p == "." || p == ".." || p.contains(|c: char| c == '/' || c == '\\' || c.is_control()) {
            return None;
        }
        if !o.is_empty() {
            o.push('/');
        }
        o += &p;
    }
    Some(o)
}

/// Gelen dosyaya güvenli ad: klasörü atılır, FAT'in tanımadığı karakterler `_` olur.
pub fn temiz_ad(ad: &str) -> String {
    let ad = ad.rsplit(['/', '\\']).next().unwrap_or("");
    let mut o: String = ad.chars().map(|c| if c.is_control() || "\"*:<>?|$".contains(c) { '_' } else { c }).collect();
    o = o.trim_matches(|c: char| c == '.' || c.is_whitespace()).into();
    if o.len() > EN_UZUN_AD {
        let uzanti = o.rfind('.').map(|i| o[i..].to_string()).filter(|u| u.len() <= 12).unwrap_or_default();
        o.truncate(o.floor_char_boundary(EN_UZUN_AD - uzanti.len()));
        o = format!("{}{uzanti}", o.trim_end());
    }
    if o.is_empty() { "dosya".into() } else { o }
}

/// Aynı ad varsa `resim (2).png`; `var` klasörde öyle bir şey var mı diye bakar.
pub fn bos_ad(ad: &str, var: impl Fn(&str) -> bool) -> Option<String> {
    if !var(ad) {
        return Some(ad.into());
    }
    let (govde, uzanti) = ad.rfind('.').filter(|i| *i > 0).map_or((ad, ""), |i| ad.split_at(i));
    (2..1000).map(|n| format!("{govde} ({n}){uzanti}")).find(|a| !var(a))
}

fn yuzdele(s: &str, o: &mut String) {
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            o.push(b as char);
        } else {
            *o += &format!("%{b:02X}");
        }
    }
}

fn kacis(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o += "&amp;",
            '<' => o += "&lt;",
            '>' => o += "&gt;",
            '"' => o += "&quot;",
            '\'' => o += "&#39;",
            c => o.push(c),
        }
    }
    o
}

pub fn boy_yaz(n: u64) -> String {
    let ondalik = |b: u64| format!("{},{}", n / b, n % b * 10 / b);
    match n {
        0..1024 => format!("{n} bayt"),
        1024..1_048_576 => format!("{} KB", n >> 10),
        1_048_576..1_073_741_824 => format!("{} MB", ondalik(1 << 20)),
        _ => format!("{} GB", ondalik(1 << 30)),
    }
}

// --------------------------------------------------------------------- Yanıt

fn durum_adi(d: u16) -> &'static str {
    match d {
        200 => "OK",
        303 => "See Other",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        411 => "Length Required",
        413 => "Content Too Large",
        431 => "Request Header Fields Too Large",
        507 => "Insufficient Storage",
        _ => "Error",
    }
}

const GUVENLIK: &str = "Connection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
    Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'\r\n";

/// Sayfa ya da kısa yazı.
pub fn sayfa(durum: u16, html: &str) -> Vec<u8> {
    let bas = format!(
        "HTTP/1.1 {durum} {}\r\n{GUVENLIK}Content-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n",
        durum_adi(durum),
        html.len()
    );
    [bas.as_bytes(), html.as_bytes()].concat()
}

pub fn yonlendir(kod: &str) -> Vec<u8> {
    format!("HTTP/1.1 303 See Other\r\n{GUVENLIK}Location: /{kod}/\r\nContent-Length: 0\r\n\r\n").into_bytes()
}

/// İndirilen dosyanın başlığı. Tarayıcı içeriği hiç açmaz, hep kaydeder.
pub fn dosya_basi(ad: &str, boy: u64) -> Vec<u8> {
    let mut y = String::new();
    yuzdele(&ad.replace('/', "_"), &mut y);
    format!(
        "HTTP/1.1 200 OK\r\n{GUVENLIK}Content-Type: application/octet-stream\r\nContent-Disposition: attachment; filename*=UTF-8''{y}\r\nContent-Length: {boy}\r\n\r\n"
    )
    .into_bytes()
}

const STIL: &str = "<!DOCTYPE html><html lang=tr><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'><title>KatharsisOS paylaşımı</title><style>\
:root{color-scheme:light dark;--k:#7a1024;--c:#7a102433}@media(prefers-color-scheme:dark){:root{--k:#ff7a6b;--c:#ff7a6b33}}\
body{font:17px/1.5 system-ui,sans-serif;max-width:40rem;margin:0 auto;padding:1.2rem}h1{font-size:1.3rem;color:var(--k);overflow-wrap:anywhere}h2{font-size:1.05rem;margin-top:2rem}\
a{color:var(--k)}ul{list-style:none;padding:0}li a{display:flex;gap:1rem;justify-content:space-between;padding:.75rem .2rem;border-bottom:1px solid var(--c);text-decoration:none}\
li span:first-child{overflow-wrap:anywhere}li span+span{white-space:nowrap;opacity:.7}\
input,button{font:inherit;padding:.7rem;width:100%;box-sizing:border-box;margin:.3rem 0}#o div{padding:.3rem 0;overflow-wrap:anywhere}</style>";

pub fn giris_sayfasi(yanlis: bool) -> String {
    let n = if yanlis { "<p><b>Kod yanlış.</b> Ekrandaki 6 haneli koda yeniden bak.</p>" } else { "" };
    format!(
        "{STIL}<h1>KatharsisOS paylaşımı</h1>{n}<form action=/gir><label for=k>Bilgisayarın ekranındaki kod</label>\
         <input id=k name=k inputmode=numeric autocomplete=off maxlength=6 pattern='[0-9]{{6}}' required autofocus><button>Gir</button></form>"
    )
}

pub fn bildiri(yazi: &str) -> String {
    format!("{STIL}<h1>KatharsisOS paylaşımı</h1><p>{}</p>", kacis(yazi))
}

pub struct Girdi {
    pub ad: String,
    pub klasor: bool,
    pub boy: u64,
}

/// `yol`: paylaşılan klasörün içindeki yer, kökte boş. `sinir`: gönderilebilecek en büyük dosya.
pub fn liste_sayfasi(kod: &str, baslik: &str, yol: &str, girdiler: &[Girdi], sinir: u64) -> String {
    let mut h = format!("{STIL}<h1>{}</h1>", kacis(if yol.is_empty() { baslik } else { yol }));
    if !yol.is_empty() {
        let ust = yol.rsplit_once('/').map_or("", |u| u.0);
        h += &format!("<p><a href='/{kod}/k/");
        yuzdele(ust, &mut h);
        h += "'>‹ Üst klasör</a></p>";
    }
    h += "<ul>";
    for g in girdiler {
        h += &format!("<li><a href='/{kod}/{}/", if g.klasor { 'k' } else { 'd' });
        if !yol.is_empty() {
            yuzdele(yol, &mut h);
            h.push('/');
        }
        yuzdele(&g.ad, &mut h);
        let boy = if g.klasor { "klasör ›".into() } else { boy_yaz(g.boy) };
        h += &format!("'><span>{}</span><span>{boy}</span></a></li>", kacis(&g.ad));
    }
    h += "</ul>";
    if girdiler.is_empty() {
        h += "<p>Burada dosya yok.</p>";
    }
    h += &format!(
        "<h2>Bilgisayara dosya gönder</h2><p>En çok {}. Gelenler /Home/Gelen klasörüne konur.</p>\
         <input type=file id=f multiple aria-label='Gönderilecek dosyalar'><div id=o role=status></div><noscript>Göndermek için JavaScript açık olmalı.</noscript>\
         <script>const f=document.getElementById('f'),o=document.getElementById('o');f.onchange=async()=>{{f.disabled=true;for(const d of f.files){{const s=document.createElement('div');o.append(s);\
         const y=t=>s.textContent=d.name+': '+t;if(d.size>{sinir}){{y('çok büyük');continue}}y('gönderiliyor');\
         await new Promise(b=>{{const x=new XMLHttpRequest;x.open('POST','/{kod}/g?ad='+encodeURIComponent(d.name));\
         x.upload.onprogress=e=>y('%'+Math.floor(e.loaded*100/(e.total||1)));x.onload=()=>{{y(x.status==200?'gönderildi':(x.responseText||'olmadı'));b()}};\
         x.onerror=()=>{{y('bağlantı koptu, paylaşım açık mı?');b()}};x.send(d)}})}}f.value='';f.disabled=false}}</script>",
        boy_yaz(sinir)
    );
    h
}

/// Gönderme isteğine düz yazı yanıt; sayfadaki betik bunu gösterir.
pub fn yazi(durum: u16, s: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {durum} {}\r\n{GUVENLIK}Content-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n{s}",
        durum_adi(durum),
        s.len()
    )
    .into_bytes()
}
