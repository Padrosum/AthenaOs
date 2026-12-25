//! Şifreleme için rastgele sayılar: işlemcinin üreteci (RDSEED, RDRAND) ve saat titremesi
//! SHA-256 ile karıştırılır. İşlemcide üreteç yoksa hiçbir şey verilmez, https açılmaz.
use crate::arch;
use crate::global::Global;
use core::arch::asm;
use core::arch::x86_64::{__cpuid, __cpuid_count};
use sha2::{Digest, Sha256};

/// `None`: güvenilir kaynak yok ya da daha aranmadı.
static ANAHTAR: Global<Option<[u8; 32]>> = Global::new(None);

fn rdseed() -> Option<u64> {
    (0..1000).find_map(|_| {
        let (v, ok): (u64, u8);
        unsafe { asm!("rdseed {}", "setc {}", out(reg) v, out(reg_byte) ok, options(nomem, nostack)) }
        core::hint::spin_loop();
        (ok != 0).then_some(v)
    })
}

fn rdrand() -> Option<u64> {
    (0..10).find_map(|_| {
        let (v, ok): (u64, u8);
        unsafe { asm!("rdrand {}", "setc {}", out(reg) v, out(reg_byte) ok, options(nomem, nostack)) }
        (ok != 0).then_some(v)
    })
}

/// İşlemciden 256 bit. Bozuk üreteç (hep aynı ya da hep 0/1 bitleri) yok sayılır.
fn donanim() -> Option<[u64; 4]> {
    let seed = __cpuid(0).eax >= 7 && __cpuid_count(7, 0).ebx & 1 << 18 != 0;
    let rand = __cpuid(1).ecx & 1 << 30 != 0;
    let mut o = [0; 4];
    for i in 0..4 {
        let v = seed.then(rdseed).flatten().or_else(|| rand.then(rdrand).flatten())?;
        if v == 0 || v == !0 || o[..i].contains(&v) {
            return None;
        }
        o[i] = v;
    }
    Some(o)
}

/// Anahtarı yeni donanım bitleri ve saatle ilerletir.
fn karistir(eski: &[u8; 32], bitler: &[u64]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"tohum");
    h.update(eski);
    bitler.iter().for_each(|b| h.update(b.to_le_bytes()));
    h.update(arch::unix_ms().to_le_bytes());
    // Saat kesmeleriyle ve bellekle aradaki süre her turda biraz oynar.
    for _ in 0..16 {
        h.update(arch::tsc().to_le_bytes());
    }
    h.finalize().into()
}

/// Kaynağı bir kez arar; https kullanılabilir mi?
pub fn hazir() -> bool {
    if ANAHTAR.get().is_none() {
        *ANAHTAR.get() = donanim().map(|d| karistir(&[0; 32], &d));
    }
    ANAHTAR.get().is_some()
}

/// Kaynak yoksa `false`, `o` değişmez.
pub fn doldur(o: &mut [u8]) -> bool {
    if !hazir() {
        return false;
    }
    let Some(k) = ANAHTAR.get() else { return false };
    // Donanım sonradan susarsa eski anahtar yine tahmin edilemez.
    *k = karistir(k, donanim().as_ref().map_or(&[], |d| d));
    let ozet = |ad: &[u8], n: u64| -> [u8; 32] {
        let h = Sha256::new().chain_update(ad).chain_update(*k).chain_update(n.to_le_bytes());
        h.finalize().into()
    };
    for (i, p) in o.chunks_mut(32).enumerate() {
        p.copy_from_slice(&ozet(b"cikti", i as u64)[..p.len()]);
    }
    // Bellek sonradan okunsa da verilmiş sayılar geri hesaplanamaz.
    *k = ozet(b"ileri", 0);
    true
}

/// Güvenlik gerektirmeyen yerler (TCP kapısı, sıra numarası) için.
pub fn sayi() -> u64 {
    let mut b = [0; 8];
    if doldur(&mut b) { u64::from_le_bytes(b) } else { arch::tsc().wrapping_mul(0x9E37_79B9_7F4A_7C15) }
}

/// rustls ve RustCrypto'nun kullandığı `getrandom` buraya bağlıdır (.cargo/config.toml).
#[unsafe(no_mangle)]
unsafe extern "Rust" fn __getrandom_v03_custom(p: *mut u8, n: usize) -> Result<(), getrandom::Error> {
    unsafe { p.write_bytes(0, n) };
    let o = unsafe { core::slice::from_raw_parts_mut(p, n) };
    if doldur(o) { Ok(()) } else { Err(getrandom::Error::UNSUPPORTED) }
}
