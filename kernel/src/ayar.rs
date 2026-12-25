//! Kalıcı ayarlar: `/Home/Ayarlar.txt`, her satır `ad=sayı`.
use crate::{gfx, kbd, ses};
use alloc::format;
use alloc::string::String;
use core::sync::atomic::Ordering::Relaxed;

const PATH: &str = "/Home/Ayarlar.txt";
/// Ad ve geçerli değer sayısı.
const ALL: [(&str, i64); 3] = [("tema", gfx::THEMES.len() as i64), ("klavye", 2), ("ses", 2)];

pub fn get(name: &str) -> Result<i64, String> {
    Ok(match name {
        "tema" => gfx::theme() as i64,
        "klavye" => kbd::LAYOUT_US.load(Relaxed) as i64,
        "ses" => !ses::muted() as i64,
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
        _ => ses::mute(n == 0),
    }
    Ok(())
}

/// Uygular ve saklar.
pub fn set(name: &str, n: i64) -> Result<(), String> {
    apply(name, n)?;
    let mut s = String::new();
    for (name, _) in ALL {
        s += &format!("{name}={}\n", get(name)?);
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
            _ = apply(name.trim(), n);
        }
    }
}
