//! WAV çalma: aynı anda [`SES`] kayıt, notalarla karışarak ses kartından çıkar.
//!
//! Kayıtları görevler başlatır ve durdurur, örnekleri saat kesmesi ([`kare`]) okur. Paylaşılan her şey
//! atomiktir. Belleği yalnız görevler verir ve geri alır: tek işlemcide kesme yarıda kalmadığından
//! `CALAN` kapandıktan sonra o kayda kimse bakmaz.
use crate::global::Global;
use crate::{hda, pencere};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize, Ordering::*};

const SES: usize = 8;

struct Kanal {
    calan: AtomicBool,
    veri: AtomicPtr<i16>,
    boy: AtomicUsize,
    stereo: AtomicBool,
    adim: AtomicU64,
    yer: AtomicU64,
    /// Başlatan pencere.
    sahip: AtomicU32,
    /// Başlama sırası: yer kalmayınca en eskisi susar.
    sira: AtomicU64,
}

static KANAL: [Kanal; SES] = [const {
    Kanal {
        calan: AtomicBool::new(false),
        veri: AtomicPtr::new(null_mut()),
        boy: AtomicUsize::new(0),
        stereo: AtomicBool::new(false),
        adim: AtomicU64::new(0),
        yer: AtomicU64::new(0),
        sahip: AtomicU32::new(0),
        sira: AtomicU64::new(0),
    }
}; SES];
/// `KANAL`daki göstericilerin sahibi; kesme buna dokunmaz.
static BELLEK: Global<[Vec<i16>; SES]> = Global::new([const { Vec::new() }; SES]);

/// Dosyayı arkada çalmaya başlar ve kanal numarasını verir; ses kartı yoksa -1.
pub fn cal(yol: &str) -> Result<i64, String> {
    static SIRA: AtomicU64 = AtomicU64::new(0);
    let hata = |e: String| format!("{yol}: {e}");
    let w = wav::coz(&hstd::fs::read(yol).map_err(|e| hata(format!("{e}")))?).map_err(hata)?;
    if !hda::var() {
        return Ok(-1);
    }
    let i = (0..SES).min_by_key(|&i| (KANAL[i].calan.load(Acquire), KANAL[i].sira.load(Relaxed))).unwrap_or(0);
    let k = &KANAL[i];
    k.calan.store(false, SeqCst);
    let veri = &mut BELLEK.get()[i];
    *veri = w.veri;
    k.veri.store(veri.as_mut_ptr(), Relaxed);
    k.boy.store(veri.len(), Relaxed);
    k.stereo.store(w.stereo, Relaxed);
    k.adim.store(wav::adim(w.hiz, hda::HIZ), Relaxed);
    k.yer.store(0, Relaxed);
    k.sahip.store(pencere::cur().id, Relaxed);
    k.sira.store(SIRA.fetch_add(1, Relaxed) + 1, Relaxed);
    k.calan.store(true, SeqCst);
    Ok(i as i64)
}

/// Kanal çalıyor mu? -1 herhangi birini sorar.
pub fn caliyor(no: i64) -> bool {
    KANAL.iter().enumerate().any(|(i, k)| (no == -1 || no == i as i64) && k.calan.load(Acquire))
}

/// Kanalı susturur; -1 hepsini.
pub fn dur(no: i64) {
    for (i, k) in KANAL.iter().enumerate() {
        if no == -1 || no == i as i64 {
            k.calan.store(false, SeqCst);
        }
    }
}

pub fn dur_pencerenin(win: u32) {
    for k in KANAL.iter().filter(|k| k.sahip.load(Relaxed) == win) {
        k.calan.store(false, SeqCst);
    }
}

/// Biten kayıtların belleğini geri verir. Zamanlayıcı döngüsünden.
pub fn topla() {
    for (k, b) in KANAL.iter().zip(BELLEK.get()) {
        if b.capacity() > 0 && !k.calan.load(SeqCst) {
            *b = Vec::new();
        }
    }
}

/// Çalan kayıtların toplamı, sol ve sağ; hepsi bir kare ilerler. Yalnız saat kesmesinden.
pub fn kare() -> (i32, i32) {
    let (mut sol, mut sag) = (0, 0);
    for k in KANAL.iter().filter(|k| k.calan.load(Acquire)) {
        let veri = unsafe { core::slice::from_raw_parts(k.veri.load(Relaxed), k.boy.load(Relaxed)) };
        let yer = k.yer.load(Relaxed);
        match wav::ornek(veri, k.stereo.load(Relaxed), yer) {
            Some((a, b)) => {
                (sol, sag) = (sol + a, sag + b);
                k.yer.store(yer + k.adim.load(Relaxed), Relaxed);
            }
            None => k.calan.store(false, Release),
        }
    }
    (sol, sag)
}
