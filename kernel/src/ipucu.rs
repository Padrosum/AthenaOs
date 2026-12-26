//! Hata iletisinin altındaki ipucu: doğru komut, yakın ad ya da işlevin kullanımı.
use crate::{ALONE, WITH_ARG};
use alloc::format;
use alloc::string::String;
use holyp::{Error, ReplSession, yardim};
use metin::oneri;

/// Bu sözcüklerle başlayan satır komut değil HolyP'dir.
const DIL: [&str; 16] = [
    "if", "else", "for", "while", "do", "switch", "case", "return", "break", "class", "union", "goto", "try", "catch",
    "start", "end",
];

/// `Komut`: hata iletisinin yerine geçer. `Ek`: iletinin altına yazılır.
pub enum Ipucu {
    Komut(String),
    Ek(String),
}

/// `satir`, kabuğa elle yazılan metindir; dosyadan çalışan programda boş verilir.
pub fn bul(s: &ReplSession, satir: &str, e: &Error) -> Option<Ipucu> {
    let m = e.message.as_str();
    if let Some(ad) = m.split_once(" in call to ").map(|p| p.1).filter(|_| m.starts_with("too few") || m.starts_with("missing")) {
        return kullanim(s, ad).map(|k| Ipucu::Ek(format!("Kullanım:  {k}")));
    }
    let var = |ad: &str| s.adlar().any(|a| a == ad);
    let elle = !satir.trim().contains('\n') && e.span.as_ref().is_none_or(|s| s.file.starts_with('<'));
    let satir = satir.trim();
    let ilk = satir.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
    let bilinmeyen = elle && !ilk.is_empty() && !var(ilk) && !DIL.contains(&ilk);
    if bilinmeyen && let Some(k) = oneri::komut(satir) {
        return Some(Ipucu::Komut(format!("`{ilk}` diye bir komut yok. Şunu dene:  {k}")));
    }
    let tanimsiz = m.strip_prefix("undefined function `").or(m.strip_prefix("undefined `")).and_then(|r| r.strip_suffix('`'));
    if bilinmeyen && tanimsiz.is_none_or(|t| t == ilk) {
        let kalan = satir[ilk.len()..].trim_end_matches(';').trim_end();
        // `clera`, `mkdri Yeni`: kısa komutlar; `Tyep("a")` ise HolyP'dir.
        let kisa = ALONE.iter().chain(&WITH_ARG).map(|k| k.0);
        if (kalan.is_empty() || kalan.starts_with(' '))
            && !kalan.trim_start().starts_with(|c| "=(+-*<>&|!?^%,[".contains(c))
            && let Some(k) = oneri::yakin(ilk, kisa)
        {
            return Some(Ipucu::Komut(format!("`{ilk}` diye bir komut yok. Şunu dene:  {k}{kalan}")));
        }
    }
    let ad = tanimsiz?;
    let k = oneri::yakin(ad, s.adlar())?;
    Some(Ipucu::Ek(format!("Şunu mu demek istedin:  {}", kullanim(s, k).unwrap_or_else(|| k.into()))))
}

/// İmza HolyP işlevinde kaynağından, çekirdek işlevinde sistemin belgelerinden okunur.
fn kullanim(s: &ReplSession, ad: &str) -> Option<String> {
    if let Some(i) = s.imza(ad) {
        return Some(i);
    }
    let n = yardim::yerlesik(ad)?;
    if n == 0 {
        return Some(format!("{ad};"));
    }
    let mut dosyalar = hstd::fs::read_dir("/Doc").unwrap_or_default();
    // Dersler örnek doludur; başvuru sayfaları önce bakılır.
    dosyalar.sort_by_key(|(d, _)| (d.starts_with("Ders"), d.clone()));
    for (d, klasor) in dosyalar {
        let yol = format!("/Doc/{d}");
        if !klasor
            && d.ends_with(".DD")
            && let Ok(t) = hstd::fs::read_to_string(&yol)
            && let Some(k) = oneri::kullanim(&t, ad, usize::from(n))
        {
            return Some(format!("{k}    DocOpen(\"{yol}\");"));
        }
    }
    Some(format!("{ad} {n} değer ister"))
}
