//! Kalıcı ayarlar: `/Home/Ayarlar.txt`, her satır `ad=sayı`.
use crate::{gfx, kbd, pencere, ses};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

const PATH: &str = "/Home/Ayarlar.txt";
/// Ad ve geçerli değer sayısı; çözünürlüğün değerleri ekrana bağlıdır (`gfx::modes`).
const ALL: [(&str, i64); 4] =
    [("tema", gfx::THEMES.len() as i64), ("klavye", 2), ("ses", 2), ("cozunurluk", i64::MAX)];
/// Saklanan çözünürlük. Bu ekranda bulunmayabilir; o zaman en yakını açılır, seçim yine korunur.
static SCREEN: AtomicUsize = AtomicUsize::new(0);

pub fn get(name: &str) -> Result<i64, String> {
    Ok(match name {
        "tema" => gfx::theme() as i64,
        "klavye" => kbd::LAYOUT_US.load(Relaxed) as i64,
        "ses" => !ses::muted() as i64,
        "cozunurluk" => gfx::mode() as i64,
        _ => return Err(format!("Ayar yok: {name}")),
    })
}

fn apply(name: &str, n: i64) -> Result<(), String> {
    let Some((_, count)) = ALL.iter().find(|a| a.0 == name) else {
        return Err(format!("Ayar yok: {name}"));
    };
    if !(0..*count).contains(&n) {
        return Err(format!("{name} 0-{} arası olmalı", count - 1));
    }
    match name {
        "tema" => gfx::set_theme(n as usize),
        "klavye" => kbd::LAYOUT_US.store(n != 0, Relaxed),
        "ses" => ses::mute(n == 0),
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
    for (name, _) in ALL {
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
