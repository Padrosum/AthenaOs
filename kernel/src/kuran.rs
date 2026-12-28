//! Kur'an okuma penceresinin (`/Kuran.HC`) çekirdekteki yarısı: metin ilk istendiğinde açılır.
use crate::global::Global;
use kuran::Kuran;

static KURAN: Global<Option<Kuran>> = Global::new(None);

fn al() -> Option<&'static Kuran> {
    let k = KURAN.get();
    if k.is_none() {
        *k = Kuran::ac();
    }
    k.as_ref()
}

fn n(v: i64) -> usize {
    usize::try_from(v).unwrap_or(0)
}

/// Yer tek sayıda taşınır: sure * 1000 + ayet.
fn paket(yer: Option<(usize, usize)>) -> i64 {
    yer.map_or(0, |(s, a)| (s * 1000 + a) as i64)
}

/// 0: sure sayısı, 1: surenin ayet sayısı, 2: Medine'de mi indi. Metin açılamadıysa ya da sure yoksa 0.
pub fn sayi(ne: i64, sure: i64) -> i64 {
    let Some(k) = al() else { return 0 };
    let s = n(sure).checked_sub(1).and_then(|i| k.sureler.get(i));
    match ne {
        0 => k.sureler.len() as i64,
        1 => s.map_or(0, |s| s.ayet as i64),
        _ => s.is_some_and(|s| s.medine) as i64,
    }
}

/// 0: sure adı, 1: Arapça sure adı, 2: ayet, 3: meal, 4: surenin başındaki besmele. Yoksa boş.
pub fn yazi(ne: i64, sure: i64, ayet: i64) -> &'static str {
    let Some(k) = al() else { return "" };
    let s = n(sure).checked_sub(1).and_then(|i| k.sureler.get(i));
    match ne {
        0 => s.map_or("", |s| s.ad),
        1 => s.map_or("", |s| s.arapca),
        2 => k.ayet(n(sure), n(ayet)),
        3 => k.meal(n(sure), n(ayet)),
        _ => k.besmele(n(sure)),
    }
}

pub fn yer(s: &str) -> i64 {
    paket(al().and_then(|k| k.yer(s)))
}

pub fn ara(s: &str, sonra: i64) -> i64 {
    paket(al().and_then(|k| k.ara(s, (n(sonra / 1000), n(sonra % 1000)))))
}
