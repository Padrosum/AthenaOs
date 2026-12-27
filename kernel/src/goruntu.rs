//! Ekran görüntüsü: `/Home/ScreenShot` klasörüne PNG.
//!
//! İstek bırakılır ([`iste`]); görüntüyü, sıradaki kare basılınca pencere yöneticisi alır. Böylece
//! dosyaya giren, o an ekranda görünenin aynısıdır.
use crate::global::Global;
use crate::{arch, gfx, heap};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
use miniz_oxide::deflate::compress_to_vec_zlib;

const KLASOR: &str = "/Home/ScreenShot";
static ISTEK: AtomicBool = AtomicBool::new(false);
static SONUC: Global<Option<Result<String, String>>> = Global::new(None);

pub fn iste() {
    ISTEK.store(true, Relaxed);
}
pub fn bekleyen() -> bool {
    ISTEK.load(Relaxed)
}
/// Son görüntünün yolu ya da hatası; bir kez okunur.
pub fn sonuc() -> Option<Result<String, String>> {
    SONUC.get().take()
}

/// Ekrandaki kareyi kaydeder ve isteği kapatır.
pub fn al() -> Result<String, String> {
    ISTEK.store(false, Relaxed);
    let r = kaydet();
    *SONUC.get() = Some(r.clone());
    r
}

fn kaydet() -> Result<String, String> {
    let g = gfx::get();
    let (w, h) = (gfx::w(), gfx::h());
    // Ham satırlar, sıkışmış hâli ve dosyanın kendisi; sıkıştırıcının da payı var.
    if heap::HEAP.free() < 4 * w * h + (2 << 20) {
        return Err("bellek yetmiyor".into());
    }
    let png = png(w, h, g.kare(), |i| gfx::rgb(i));
    if !hstd::fs::is_dir(KLASOR) {
        hstd::fs::create_dir(KLASOR).map_err(|e| format!("{KLASOR}: {e}"))?;
    }
    let s = arch::unix_ms() / 1000;
    let (y, m, d) = arch::civil(s / 86400);
    let t = s % 86400;
    let ad = format!("{KLASOR}/{y}-{m:02}-{d:02}-{:02}{:02}{:02}", t / 3600, t / 60 % 60, t % 60);
    // Aynı saniyede alınan ikincisi öncekini ezmesin.
    let mut yol = format!("{ad}.png");
    let mut n = 2;
    while hstd::fs::is_file(&yol) {
        yol = format!("{ad}-{n}.png");
        n += 1;
    }
    hstd::fs::write(&yol, png).map_err(|e| format!("{yol}: {e}"))?;
    Ok(yol)
}

/// 256 renkli PNG.
fn png(w: usize, h: usize, px: &[u8], rgb: impl Fn(u8) -> u32) -> Vec<u8> {
    let mut ham = Vec::with_capacity((w + 1) * h);
    for satir in px.chunks_exact(w) {
        ham.push(0); // süzgeçsiz satır
        ham.extend_from_slice(satir);
    }
    let mut bas = Vec::from((w as u32).to_be_bytes());
    bas.extend((h as u32).to_be_bytes());
    bas.extend([8, 3, 0, 0, 0]); // 8 bit, paletli
    let palet: Vec<u8> = (0..=255).flat_map(|i| rgb(i).to_be_bytes().into_iter().skip(1)).collect();
    let mut out = Vec::from(*b"\x89PNG\r\n\x1a\n");
    for (ad, veri) in [(b"IHDR", bas), (b"PLTE", palet), (b"IDAT", compress_to_vec_zlib(&ham, 3)), (b"IEND", Vec::new())] {
        out.extend((veri.len() as u32).to_be_bytes());
        let at = out.len();
        out.extend(ad);
        out.extend(veri);
        let crc = crc32(&out[at..]);
        out.extend(crc.to_be_bytes());
    }
    out
}

fn crc32(d: &[u8]) -> u32 {
    !d.iter().fold(!0, |c, b| (0..8).fold(c ^ *b as u32, |c, _| c >> 1 ^ if c & 1 != 0 { 0xEDB8_8320 } else { 0 }))
}
