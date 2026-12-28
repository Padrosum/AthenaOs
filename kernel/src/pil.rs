//! Pil göstergesi: ürün yazılımının ACPI kodunu arkada, kendi görevinde çalıştırır.
//!
//! O kod donanıma serbestçe dokunamaz. Belleğimize, eşlenmemiş adreslere ve çekirdeğin kullandığı
//! denetleyicilerin (kesme, saat, klavye, CMOS, PCI) kapılarına erişemez.
use crate::global::Global;
use crate::gorev::{self, Task};
use crate::{acpi, arch, heap, pencere};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use core::arch::asm;
use pil::aml::{self, Donanim};
use pil::ec::{Ec, Kapilar};
use pil::{Akim, Durum};
use uefi::boot::MemoryType;
use uefi::mem::memory_map::MemoryMap;

/// İki okuma arası, ms.
const ARA: u64 = 10_000;
/// Bu yüzdenin altında bir kez uyarılır.
const AZ: i64 = 10;

enum Hal {
    Yok,
    Okunuyor,
    TakiliDegil,
    Var(Durum),
    Hata(String),
}

static GOREV: Global<Option<Task>> = Global::new(None);
static HAL: Global<Hal> = Global::new(Hal::Yok);

pub fn durum() -> Option<&'static Durum> {
    match HAL.get() {
        Hal::Var(d) => Some(d),
        _ => None,
    }
}

/// `PilGet`.
pub fn al(no: i64) -> i64 {
    let Some(d) = durum() else { return -1 };
    match no {
        0 => d.yuzde,
        1 => match d.akim {
            Akim::Duruyor => 0,
            Akim::Bosaliyor => 1,
            Akim::Doluyor => 2,
        },
        2 => d.dakika(),
        3 => d.kalan,
        4 => d.dolu,
        5 => d.tasarim,
        6 => d.guc,
        7 => d.fis,
        _ => -1,
    }
}

/// Bir satırlık durum; pilsiz bilgisayarda boş.
pub fn mesaj() -> String {
    let d = match HAL.get() {
        Hal::Yok => return String::new(),
        Hal::Okunuyor => return "okunuyor".into(),
        Hal::TakiliDegil => return "takılı değil".into(),
        Hal::Hata(e) => return format!("okunamadı ({e})"),
        Hal::Var(d) => d,
    };
    let yuzde = if d.yuzde < 0 { "?".into() } else { format!("%{}", d.yuzde) };
    let akim = match d.akim {
        Akim::Bosaliyor => "boşalıyor",
        Akim::Doluyor => "doluyor",
        Akim::Duruyor if d.fis == 1 => "fişe takılı",
        Akim::Duruyor => "duruyor",
    };
    format!("{yuzde}, {akim}")
}

/// Üst çubuktaki yazı; `+` dolduğunu gösterir.
pub fn cubuk() -> String {
    match durum() {
        Some(d) if d.yuzde >= 0 => {
            format!("%{}{}  ", d.yuzde, if d.akim == Akim::Doluyor { "+" } else { "" })
        }
        _ => String::new(),
    }
}

// --------------------------------------------------------------------- Görev

pub fn baslat() {
    let tablolar = acpi::aml_tablolari();
    if !pil::olabilir(&tablolar) || heap::HEAP.free() < gorev::STACK + (16 << 20) {
        return;
    }
    let is = move || {
        let kapi = Donanimimiz { ec: Ec::default(), son: 0, bozuk: 0 };
        let Some(mut p) = pil::Pil::yeni(kapi, &tablolar) else {
            *HAL.get() = Hal::Yok;
            return;
        };
        drop(tablolar);
        let ec = p.ec_ac();
        p.donanim().ec = ec;
        let (mut tur, mut uyarildi) = (0u32, false);
        loop {
            p.donanim().bozuk = 0;
            if tur.is_multiple_of(60) {
                p.tazele();
            }
            tur = tur.wrapping_add(1);
            let yeni = match p.oku() {
                Ok(Some(d)) => Hal::Var(d),
                Ok(None) => Hal::TakiliDegil,
                Err(e) => Hal::Hata(neden(&e)),
            };
            // Tek bir başarısız okuma göstergeyi silmesin; üst üste ikincisi siler.
            let ilk_hata = matches!((&yeni, HAL.get()), (Hal::Hata(_), Hal::Var(_))) && p.donanim().ust_uste();
            if !ilk_hata {
                if !matches!(yeni, Hal::Hata(_)) {
                    p.donanim().son = 0;
                }
                *HAL.get() = yeni;
            }
            if let Some(d) = durum() {
                let az = d.akim == Akim::Bosaliyor && (0..=AZ).contains(&d.yuzde);
                if az && !uyarildi {
                    pencere::notice(&format!("Pil azaldı: %{}. Fişe tak.", d.yuzde));
                }
                uyarildi = az;
            }
            gorev::sleep_until(arch::ticks() + ARA);
        }
    };
    if let Some(t) = Task::new(Box::new(is)) {
        *HAL.get() = Hal::Okunuyor;
        *GOREV.get() = Some(t);
    }
}

/// Zamanlayıcıdan.
pub fn tur(now: u64, next: u64) {
    let Some(t) = GOREV.get().as_mut().filter(|t| t.wake <= now).map(|t| &raw mut *t) else { return };
    gorev::resume(t, next);
    if GOREV.get().as_ref().is_some_and(|t| t.done) {
        *GOREV.get() = None;
    }
}

fn neden(e: &aml::Hata) -> String {
    use aml::Hata::*;
    match e {
        Bozuk => "ACPI kodu bozuk".into(),
        Desteksiz(n) => format!("ACPI işlemi {n:x} desteklenmiyor"),
        Yok(ad) => format!("ACPI adı {} yok", String::from_utf8_lossy(ad)),
        Tur => "ACPI değeri beklenen türde değil".into(),
        Erisim(aml::EC) => "pil denetleyicisi yanıt vermiyor".into(),
        Erisim(n) => format!("ACPI adres uzayı {n} kapalı"),
        Sinir => "ACPI kodu bitmedi".into(),
    }
}

// ------------------------------------------------------------------- Donanım

struct Donanimimiz {
    ec: Ec,
    /// Üst üste başarısız okuma.
    son: u32,
    /// Bu okumada yanıtsız kalan EC istekleri.
    bozuk: u32,
}

impl Donanimimiz {
    fn ust_uste(&mut self) -> bool {
        self.son += 1;
        self.son < 2
    }
    fn ec<T>(&mut self, f: impl FnOnce(Ec, &mut EcKapi) -> Option<T>) -> Option<T> {
        // Ölü denetleyici her baytta ayrı ayrı beklenmesin.
        if self.bozuk >= 3 {
            return None;
        }
        gorev::check();
        let r = f(self.ec, &mut EcKapi { son: us() + 20_000 });
        self.bozuk = if r.is_some() { 0 } else { self.bozuk + 1 };
        r
    }
}

fn us() -> u64 {
    arch::tsc_us(arch::tsc())
}

fn dur(sure: u64) {
    let bas = us();
    while us().saturating_sub(bas) < sure {
        core::hint::spin_loop();
    }
}

struct EcKapi {
    son: u64,
}

impl Kapilar for EcKapi {
    fn oku(&mut self, kapi: u16) -> u8 {
        arch::inb(kapi)
    }
    fn yaz(&mut self, kapi: u16, v: u8) {
        arch::outb(kapi, v);
    }
    fn bekle(&mut self) -> bool {
        dur(5);
        us() < self.son
    }
}

/// Çekirdeğin sürdüğü denetleyiciler: DMA, kesme, saat, klavye, CMOS, PCI ayarı.
fn kapi_acik(kapi: u64, bayt: u8) -> bool {
    let kapali = [0x00..=0x0F, 0x20..=0x21, 0x40..=0x43, 0x60..=0x61, 0x64..=0x64, 0x70..=0x71, 0x81..=0x8F, 0xA0..=0xA1, 0xC0..=0xDF, 0xCF8..=0xCFF];
    let son = kapi + u64::from(bayt) - 1;
    son <= 0xFFFF && !kapali.iter().any(|r| kapi <= *r.end() && son >= *r.start())
}

impl Donanim for Donanimimiz {
    fn oku(&mut self, uzay: u8, adres: u64, bayt: u8) -> Option<u64> {
        match uzay {
            aml::EC => {
                let a = u8::try_from(adres).ok()?;
                self.ec(|e, k| e.oku(k, a)).map(u64::from)
            }
            aml::BELLEK if bellek_acik(adres, bayt, false) => Some(unsafe {
                match bayt {
                    1 => (adres as *const u8).read_volatile().into(),
                    2 => (adres as *const u16).read_volatile().into(),
                    4 => (adres as *const u32).read_volatile().into(),
                    _ => (adres as *const u64).read_volatile(),
                }
            }),
            aml::KAPI if kapi_acik(adres, bayt) => {
                let p = adres as u16;
                Some(match bayt {
                    1 => arch::inb(p).into(),
                    2 => {
                        let v: u16;
                        unsafe { asm!("in ax, dx", out("ax") v, in("dx") p, options(nomem, nostack)) }
                        v.into()
                    }
                    4 => {
                        let v: u32;
                        unsafe { asm!("in eax, dx", out("eax") v, in("dx") p, options(nomem, nostack)) }
                        v.into()
                    }
                    _ => return None,
                })
            }
            _ => None,
        }
    }

    fn yaz(&mut self, uzay: u8, adres: u64, bayt: u8, v: u64) -> Option<()> {
        match uzay {
            aml::EC => {
                let a = u8::try_from(adres).ok()?;
                self.ec(|e, k| e.yaz(k, a, v as u8))
            }
            aml::BELLEK if bellek_acik(adres, bayt, true) => {
                unsafe {
                    match bayt {
                        1 => (adres as *mut u8).write_volatile(v as u8),
                        2 => (adres as *mut u16).write_volatile(v as u16),
                        4 => (adres as *mut u32).write_volatile(v as u32),
                        _ => (adres as *mut u64).write_volatile(v),
                    }
                }
                Some(())
            }
            aml::KAPI if kapi_acik(adres, bayt) => {
                let p = adres as u16;
                match bayt {
                    1 => arch::outb(p, v as u8),
                    2 => unsafe { asm!("out dx, ax", in("dx") p, in("ax") v as u16, options(nostack)) },
                    4 => unsafe { asm!("out dx, eax", in("dx") p, in("eax") v as u32, options(nostack)) },
                    _ => return None,
                }
                Some(())
            }
            _ => None,
        }
    }

    fn bekle(&mut self, sure: u64) {
        if sure >= 2000 {
            gorev::sleep_until(arch::ticks() + sure.div_ceil(1000) + 1);
        } else {
            dur(sure);
        }
    }

    fn nefes(&mut self) {
        gorev::check();
    }
}

// -------------------------------------------------------------------- Bellek

const EN_COK: usize = 512;
/// Çekirdeğin olan (UEFI'nin boş ya da geçici saydığı) aralıklar; `None`: harita sığmadı.
static BIZIM: Global<([(u64, u64); EN_COK], Option<usize>)> = Global::new(([(0, 0); EN_COK], None));

/// UEFI'nin bellek haritasından, `exit_boot_services`in hemen ardından.
pub fn harita(m: &impl MemoryMap) {
    let (v, say) = BIZIM.get();
    let mut n = 0;
    for d in m.entries() {
        let bizim = matches!(
            d.ty,
            MemoryType::CONVENTIONAL
                | MemoryType::LOADER_CODE
                | MemoryType::LOADER_DATA
                | MemoryType::BOOT_SERVICES_CODE
                | MemoryType::BOOT_SERVICES_DATA
                | MemoryType::PERSISTENT_MEMORY
        );
        let (bas, son) = (d.phys_start, d.phys_start + (d.page_count << 12));
        if !bizim {
            continue;
        }
        if n > 0 && v[n - 1].1 == bas {
            v[n - 1].1 = son;
        } else if n < EN_COK {
            v[n] = (bas, son);
            n += 1;
        } else {
            return;
        }
    }
    *say = Some(n);
}

fn bellek_acik(adres: u64, bayt: u8, yaz: bool) -> bool {
    let (v, Some(n)) = BIZIM.get() else { return false };
    let son = adres.saturating_add(bayt.into());
    adres >= 0x1000 && !v[..*n].iter().any(|(b, s)| adres < *s && son > *b) && esli(adres, yaz) && esli(son - 1, yaz)
}

/// Adres sayfa tablolarında var mı (`yaz`: yazılabilir mi)? Tablolar birebir eşli bellektedir.
fn esli(adres: u64, yaz: bool) -> bool {
    let (cr3, cr4): (u64, u64);
    unsafe {
        asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
        asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack));
    }
    let kat = if cr4 & 1 << 12 != 0 { 5 } else { 4 };
    if adres >> (12 + 9 * kat - 1) != 0 {
        return false;
    }
    let mut tablo = cr3 & 0x000F_FFFF_FFFF_F000;
    for k in (0..kat).rev() {
        let i = adres >> (12 + 9 * k) & 511;
        let g = unsafe { ((tablo + i * 8) as *const u64).read_volatile() };
        if g & 1 == 0 || yaz && g & 2 == 0 {
            return false;
        }
        if k == 0 || (k == 1 || k == 2) && g & 0x80 != 0 {
            return true;
        }
        tablo = g & 0x000F_FFFF_FFFF_F000;
    }
    false
}
