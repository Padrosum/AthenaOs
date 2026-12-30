//! ACPI ile kapatma ve yeniden başlatma: UEFI sıfırlaması işe yaramazsa kullanılır.
//! Tabloların çözümlenmesi `acpi_tablo` sandığında.
use crate::arch;
use alloc::vec::Vec;
use acpi_tablo::{Io, Power, Reg};
use core::arch::asm;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};
use uefi::Guid;
use uefi::table::cfg::{ACPI_GUID, ACPI2_GUID};

static RSDP: AtomicU64 = AtomicU64::new(0);

/// RSDP adresini saklar; `exit_boot_services` öncesi çağrılır.
pub fn init() {
    RSDP.store(tablo_adresi(&[ACPI2_GUID, ACPI_GUID]), Relaxed);
}

/// UEFI tablolarından ilk bulunanın adresi, yoksa 0; `exit_boot_services` öncesi çağrılır.
pub fn tablo_adresi(kimlikler: &[Guid]) -> u64 {
    uefi::system::with_config_table(|t| {
        kimlikler.iter().find_map(|g| t.iter().find(|e| e.guid == *g)).map_or(0, |e| e.address as u64)
    })
}

/// Bellek birebir eşli; akıl dışı adresler okunmaz.
pub fn phys(addr: u64, len: usize) -> Option<&'static [u8]> {
    if addr == 0 || addr.checked_add(len as u64)? > 1 << 46 {
        return None;
    }
    Some(unsafe { core::slice::from_raw_parts(addr as *const u8, len) })
}

fn tables() -> Option<Power> {
    acpi_tablo::parse(&phys, RSDP.load(Relaxed))
}

/// DSDT ve SSDT'ler, başlıklarıyla.
pub fn aml_tablolari() -> Vec<&'static [u8]> {
    let mut v = Vec::new();
    acpi_tablo::aml_tablolari(&phys, RSDP.load(Relaxed), |t| v.push(t));
    v
}

/// ACPI sayacıyla `us` mikrosaniye bekler. Sayaç yoksa ya da ilerlemiyorsa `false`.
pub fn pm_bekle(us: u64) -> bool {
    let Some((r, genis)) = acpi_tablo::pm_sayaci(&phys, RSDP.load(Relaxed)) else { return false };
    let oku = || match r {
        Reg::Port(p) => {
            let v: u32;
            unsafe { asm!("in eax, dx", out("eax") v, in("dx") p, options(nomem, nostack)) }
            v
        }
        Reg::Mem(a) => unsafe { (a as *const u32).read_volatile() },
    };
    let maske = if genis { u32::MAX } else { 0xFF_FFFF };
    let (hedef, mut son, mut gecen, mut c) = (us * 3_579_545 / 1_000_000, oku(), 0, arch::tsc());
    while gecen < hedef {
        let v = oku();
        let d = v.wrapping_sub(son) & maske;
        if d != 0 {
            (son, gecen, c) = (v, gecen + u64::from(d), arch::tsc());
        } else if arch::tsc().wrapping_sub(c) > 100_000_000 {
            return false;
        }
    }
    true
}

struct Hw;

impl Io for Hw {
    fn read(&mut self, r: Reg, bytes: u8) -> u16 {
        match (r, bytes) {
            (Reg::Port(p), 1) => arch::inb(p).into(),
            (Reg::Port(p), _) => {
                let v: u16;
                unsafe { asm!("in ax, dx", out("ax") v, in("dx") p, options(nomem, nostack)) }
                v
            }
            (Reg::Mem(a), 1) => unsafe { (a as *const u8).read_volatile().into() },
            (Reg::Mem(a), _) => unsafe { (a as *const u16).read_volatile() },
        }
    }
    fn write(&mut self, r: Reg, bytes: u8, v: u16) {
        match (r, bytes) {
            (Reg::Port(p), 1) => arch::outb(p, v as u8),
            (Reg::Port(p), _) => unsafe {
                asm!("out dx, ax", in("dx") p, in("ax") v, options(nomem, nostack))
            },
            (Reg::Mem(a), 1) => unsafe { (a as *mut u8).write_volatile(v as u8) },
            (Reg::Mem(a), _) => unsafe { (a as *mut u16).write_volatile(v) },
        }
    }
    fn us(&mut self) -> u64 {
        arch::tsc_us(arch::tsc())
    }
}

/// Kesmeler kapalıyken de çalışan bekleme.
fn wait_ms(ms: u64) {
    let start = Hw.us();
    while Hw.us().saturating_sub(start) < ms * 1000 {
        core::hint::spin_loop();
    }
}

/// S5'e geçer. Geri dönerse makine kapanmamıştır.
pub fn power_off() {
    if tables().is_some_and(|p| p.power_off(&mut Hw)) {
        wait_ms(3000);
    }
}

/// FADT sıfırlama yazmacı, klavye denetleyicisi, en son üçlü hata.
pub fn reboot() -> ! {
    if tables().is_some_and(|p| p.reboot(&mut Hw)) {
        wait_ms(500);
    }
    for _ in 0..100_000 {
        if arch::inb(0x64) & 2 == 0 {
            break;
        }
    }
    arch::outb(0x64, 0xFE);
    wait_ms(500);
    // Boş IDT: kesme noktası çifte, ardından üçlü hataya dönüşür.
    let empty = [0u8; 10];
    unsafe { asm!("lidt [{}]", "int3", in(reg) &empty) }
    arch::halt()
}
