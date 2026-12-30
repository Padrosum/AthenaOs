//! Kalıcı ayarlar: `/Home/Ayarlar.txt`, her satır `ad=sayı`.
use crate::{arch, gfx, kbd, pencere, ses};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicI64, AtomicUsize, Ordering::Relaxed};

const PATH: &str = "/Home/Ayarlar.txt";
/// Ad, en küçük ve en büyük değer; çözünürlüğün değerleri ekrana bağlıdır (`gfx::modes`).
/// `dilim`: UTC'den dakika farkı. `saatfark`: donanım saatine eklenen saniye, en çok yüz yıl.
const ALL: [(&str, i64, i64); 8] = [
    ("tema", 0, gfx::THEMES.len() as i64 - 1),
    ("klavye", 0, 1),
    ("ses", 0, 1),
    ("duzey", 0, 100),
    ("acilis", 0, 1),
    ("cozunurluk", 0, i64::MAX),
    ("dilim", -720, 840),
    ("saatfark", -3_200_000_000, 3_200_000_000),
];
/// Açılışta kısa ezgi çalınsın mı; çalan `/Adam.HC`.
static ACILIS: AtomicI64 = AtomicI64::new(0);
/// Saklanan çözünürlük. Bu ekranda bulunmayabilir; o zaman en yakını açılır, seçim yine korunur.
static SCREEN: AtomicUsize = AtomicUsize::new(0);

pub fn get(name: &str) -> Result<i64, String> {
    Ok(match name {
        "tema" => gfx::theme() as i64,
        "klavye" => kbd::LAYOUT_US.load(Relaxed) as i64,
        "ses" => !ses::muted() as i64,
        "duzey" => ses::duzey(),
        "acilis" => ACILIS.load(Relaxed),
        "cozunurluk" => gfx::mode() as i64,
        "dilim" => arch::DILIM.load(Relaxed),
        "saatfark" => arch::FARK.load(Relaxed),
        _ => return Err(format!("Ayar yok: {name}")),
    })
}

fn apply(name: &str, n: i64) -> Result<(), String> {
    let Some(&(_, min, max)) = ALL.iter().find(|a| a.0 == name) else {
        return Err(format!("Ayar yok: {name}"));
    };
    if !(min..=max).contains(&n) {
        return Err(format!("{name} {min}-{max} arası olmalı"));
    }
    match name {
        "tema" => gfx::set_theme(n as usize),
        "klavye" => kbd::LAYOUT_US.store(n != 0, Relaxed),
        "ses" => ses::mute(n == 0),
        "duzey" => ses::duzey_yap(n),
        "acilis" => ACILIS.store(n, Relaxed),
        "dilim" => arch::DILIM.store(n, Relaxed),
        "saatfark" => arch::FARK.store(n, Relaxed),
        _ => {
            let all = gfx::modes();
            let Some(m) = all.iter().find(|m| m.id as i64 == n) else {
                let ids: Vec<_> = all.iter().map(|m| format!("{}", m.id)).collect();
                return Err(format!("{name} bu ekranda şunlardan biri olmalı: {}", ids.join(" ")));
            };
            pencere::set_screen(m)?;
            SCREEN.store(m.id, Relaxed);
        }
    }
    Ok(())
}

/// Uygular ve saklar.
pub fn set(name: &str, n: i64) -> Result<(), String> {
    apply(name, n)?;
    let mut s = String::new();
    for (name, ..) in ALL {
        let n = if name == "cozunurluk" { SCREEN.load(Relaxed) as i64 } else { get(name)? };
        s += &format!("{name}={n}\n");
    }
    hstd::fs::write(PATH, s.into_bytes()).map_err(|e| format!("{PATH}: {e}"))
}

/// Açılışta; bozuk ya da bilinmeyen satır atlanır.
pub fn load() {
    let Ok(data) = hstd::fs::read(PATH) else { return };
    for line in String::from_utf8_lossy(&data).lines() {
        if let Some((name, n)) = line.split_once('=')
            && let Ok(n) = n.trim().parse()
        {
            match name.trim() {
                "cozunurluk" => load_screen(n),
                name => _ = apply(name, n),
            }
        }
    }
}

/// Bellek başka bir bilgisayarda açılmış olabilir: seçilen büyütme burada yoksa en yakını açılır.
fn load_screen(n: i64) {
    let Ok(want @ (0 | 2..=64)) = usize::try_from(n) else { return };
    let near = gfx::modes().into_iter().filter(|m| (m.id == 0) == (want == 0));
    if let Some(m) = near.min_by_key(|m| m.id.abs_diff(want)) {
        _ = pencere::set_screen(&m);
    }
    SCREEN.store(want, Relaxed);
}
