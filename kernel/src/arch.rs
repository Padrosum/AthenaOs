//! x86_64 donanımı: GDT/IDT, 8259, PIT ya da yerel APIC zamanlayıcısı, RTC, seri port.
use crate::global::Global;
use core::arch::{asm, global_asm};
use core::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering::Relaxed};

pub fn outb(port: u16, v: u8) {
    unsafe { asm!("out dx, al", in("dx") port, in("al") v, options(nomem, nostack)) }
}
pub fn inb(port: u16) -> u8 {
    let v;
    unsafe { asm!("in al, dx", out("al") v, in("dx") port, options(nomem, nostack)) }
    v
}
pub fn tsc() -> u64 {
    unsafe { core::arch::x86_64::_rdtsc() }
}
/// Sonraki kesmeye kadar uyur.
pub fn idle() {
    unsafe { asm!("hlt", options(nomem, nostack)) }
}
pub fn halt() -> ! {
    loop {
        unsafe { asm!("cli", "hlt") }
    }
}

// ---------------------------------------------------------------- Kesmeler

// Her giriş hata kodunu (yoksa 0) ve kesme numarasını yığına koyar. fxsave,
// Rust işleyicisinin bozabileceği SSE yazmaçlarını korur.
global_asm!(
    r#"
.altmacro
.macro isr n
  .balign 16
  .if (\n == 8) || ((\n >= 10) && (\n <= 14)) || (\n == 17) || (\n == 21) || (\n == 29) || (\n == 30)
  .else
    push 0
  .endif
  push \n
  jmp isr_common
.endm
.balign 16
.globl isr_table
isr_table:
.set i, 0
.rept 48
  isr %i
  .set i, i+1
.endr

isr_common:
  push rax
  push rbx
  push rcx
  push rdx
  push rsi
  push rdi
  push rbp
  push r8
  push r9
  push r10
  push r11
  push r12
  push r13
  push r14
  push r15
  mov rdi, rsp
  mov rbp, rsp
  sub rsp, 512
  and rsp, -16
  fxsave64 [rsp]
  cld
  call {handler}
  fxrstor64 [rsp]
  mov rsp, rbp
  pop r15
  pop r14
  pop r13
  pop r12
  pop r11
  pop r10
  pop r9
  pop r8
  pop rbp
  pop rdi
  pop rsi
  pop rdx
  pop rcx
  pop rbx
  pop rax
  add rsp, 16
  iretq
"#,
    handler = sym on_interrupt
);

unsafe extern "C" {
    static isr_table: u8;
}

#[repr(C)]
struct Frame {
    regs: [u64; 15],
    vec: u64,
    err: u64,
    rip: u64,
    cs: u64,
    rflags: u64,
    rsp: u64,
    ss: u64,
}

const NAMES: [&str; 20] = [
    "Sıfıra bölme", "Hata ayıklama", "NMI", "Kesme noktası", "Taşma", "Sınır aşımı",
    "Geçersiz komut", "FPU yok", "Çifte hata", "FPU bölütü", "Geçersiz TSS", "Bölüt yok",
    "Yığın bölütü", "Genel koruma", "Sayfa hatası", "Ayrılmış", "x87 hatası", "Hizalama",
    "Makine denetimi", "SIMD hatası",
];

extern "sysv64" fn on_interrupt(f: &Frame) {
    match f.vec {
        0..=31 => {
            let cr2: u64;
            unsafe { asm!("mov {}, cr2", out(reg) cr2) }
            panic!(
                "İşlemci istisnası {} ({})\nhata={:#x} rip={:#x} rsp={:#x} cr2={:#x}",
                f.vec,
                NAMES.get(f.vec as usize).unwrap_or(&"?"),
                f.err, f.rip, f.rsp, cr2
            );
        }
        32 => {
            crate::gorev::check_stack(f.rsp as usize);
            TICKS.fetch_add(1, Relaxed);
            crate::ses::on_tick();
            crate::xhci::on_tick();
            if APIC_SAAT.load(Relaxed) {
                apic_yaz(APIC_EOI, 0);
                return;
            }
        }
        33 | 44 => crate::kbd::on_irq(),
        // 7 ve 15 sahte olabilir; sahte kesmede EOI verilmez.
        39 => return,
        47 => {
            outb(0x20, 0x20);
            return;
        }
        _ => {}
    }
    if f.vec >= 40 {
        outb(0xA0, 0x20);
    }
    outb(0x20, 0x20);
}

#[repr(C, packed)]
struct Ptr {
    limit: u16,
    base: u64,
}

static GDT: [u64; 3] = [0, 0x00AF_9A00_0000_FFFF, 0x00CF_9200_0000_FFFF];
static IDT: Global<[[u64; 2]; 48]> = Global::new([[0; 2]; 48]);

/// 1 kHz sayaç.
static TICKS: AtomicU64 = AtomicU64::new(0);
static TSC_PER_US: AtomicU64 = AtomicU64::new(1000);
static BOOT_UNIX: AtomicU64 = AtomicU64::new(0);
/// Saat kesmesi PIT'ten değil yerel APIC'ten geliyor.
static APIC_SAAT: AtomicBool = AtomicBool::new(false);

pub fn init() {
    unsafe {
        asm!("cli");
        let gdt = Ptr { limit: 23, base: GDT.as_ptr() as u64 };
        asm!(
            "lgdt [{g}]",
            "push 8",
            "lea {t}, [rip + 2f]",
            "push {t}",
            "retfq",
            "2:",
            "mov ds, {d:x}", "mov es, {d:x}", "mov ss, {d:x}",
            g = in(reg) &gdt, t = out(reg) _, d = in(reg) 16u32,
        );
        let base = &raw const isr_table as u64;
        let idt = IDT.get();
        for (i, e) in idt.iter_mut().enumerate() {
            let a = base + i as u64 * 16;
            e[0] = (a & 0xFFFF) | (8 << 16) | (0x8E00 << 32) | ((a >> 16 & 0xFFFF) << 48);
            e[1] = a >> 32;
        }
        let p = Ptr { limit: 48 * 16 - 1, base: idt.as_ptr() as u64 };
        asm!("lidt [{}]", in(reg) &p);
    }
    route_pic();
    // 8259: IRQ0-15 -> 32-47; yalnız saat, klavye, ikinci yonga ve fare açık.
    for (p, v) in [
        (0x20, 0x11), (0xA0, 0x11), (0x21, 32), (0xA1, 40), (0x21, 4), (0xA1, 2),
        (0x21, 1), (0xA1, 1), (0x21, 0xF8), (0xA1, 0xEF),
    ] {
        outb(p, v);
        outb(0x80, 0);
    }
    let div = 1_193_182u32 / 1000;
    outb(0x43, 0x34);
    outb(0x40, div as u8);
    outb(0x40, (div >> 8) as u8);
    serial_init();
    crate::kbd::init();
    unsafe { asm!("sti") }

    // Yeni Intel yonga setlerinde PIT kapalı olabilir; vurmuyorsa `hlt` sonsuza dek uyur.
    if !pit_olc() {
        apic_saat();
    }
    BOOT_UNIX.store(rtc_unix().saturating_sub(ticks() / 1000), Relaxed);
}

/// PIT vuruyorsa TSC'yi onunla ölçer. Sınırlar işlemci hızı bilinmeden konur: 2 milyar çevrim,
/// bugünkü işlemcilerde 0,3-2 saniyedir.
fn pit_olc() -> bool {
    const SINIR: u64 = 2_000_000_000;
    let vur = |n: u64| {
        let c = tsc();
        while ticks() < n {
            if tsc().wrapping_sub(c) > SINIR {
                return false;
            }
        }
        true
    };
    let t0 = ticks() + 1;
    if !vur(t0) {
        return false;
    }
    let (c0, t0) = (tsc(), ticks());
    if !vur(t0 + 50) {
        return false;
    }
    TSC_PER_US.store(((tsc() - c0) / 50_000).max(1), Relaxed);
    true
}

const APIC_EOI: u32 = 0xB0;
const APIC_SVR: u32 = 0xF0;
const APIC_LVT_SAAT: u32 = 0x320;
const APIC_ILK: u32 = 0x380;
const APIC_SIMDI: u32 = 0x390;
const APIC_BOLEN: u32 = 0x3E0;

fn msr_oku(no: u32) -> u64 {
    let (lo, hi): (u32, u32);
    unsafe { asm!("rdmsr", in("ecx") no, out("eax") lo, out("edx") hi, options(nomem, nostack)) }
    u64::from(hi) << 32 | u64::from(lo)
}
fn msr_yaz(no: u32, v: u64) {
    unsafe { asm!("wrmsr", in("ecx") no, in("eax") v as u32, in("edx") (v >> 32) as u32, options(nostack)) }
}

/// Yerel APIC yazmacı: x2APIC kipinde MSR, değilse bellek.
fn apic_oku(r: u32) -> u32 {
    let taban = msr_oku(0x1B);
    if taban & 0x400 != 0 {
        msr_oku(0x800 + (r >> 4)) as u32
    } else {
        unsafe { ((taban & 0xF_FFFF_F000) as *const u32).byte_add(r as usize).read_volatile() }
    }
}
fn apic_yaz(r: u32, v: u32) {
    let taban = msr_oku(0x1B);
    if taban & 0x400 != 0 {
        msr_yaz(0x800 + (r >> 4), v.into());
    } else {
        unsafe { ((taban & 0xF_FFFF_F000) as *mut u32).byte_add(r as usize).write_volatile(v) }
    }
}

/// 1 kHz saati yerel APIC'ten kurar. Hız, hızı sabit olan ACPI sayacıyla ölçülür; o da yoksa
/// işlemcinin bildirdiği TSC hızı kullanılır.
fn apic_saat() {
    unsafe { asm!("cli") }
    // PIT sonradan uyanırsa iki kat vurulmasın.
    outb(0x21, inb(0x21) | 1);
    if msr_oku(0x1B) & 0x800 == 0 {
        msr_yaz(0x1B, msr_oku(0x1B) | 0x800);
    }
    // Sahte kesme 47'ye gider: onun işleyicisi de APIC'e EOI vermez. LINT0, APIC açılınca yeniden
    // yazılır; kapalıyken maskeli kalır.
    apic_yaz(APIC_SVR, 0x100 | 47);
    route_pic();
    apic_yaz(APIC_BOLEN, 0b0011); // 16'ya böl
    apic_yaz(APIC_LVT_SAAT, 1 << 16);
    // Ölçüm bölünürse (SMI, sanal makinede başka iş) sayaç fazla ilerler ve saat hep yavaş kalır; beş
    // kısa ölçümün en kısası doğrudur.
    const US: u64 = 10_000;
    let mhz = tsc_mhz();
    let (sayim, tsc_farki) = (0..5)
        .map(|_| {
            apic_yaz(APIC_ILK, u32::MAX);
            let (a0, c0) = (apic_oku(APIC_SIMDI), tsc());
            if !crate::acpi::pm_bekle(US) {
                assert!(mhz > 0, "Saat kaynağı yok: PIT, ACPI sayacı ve işlemcinin bildirdiği hız bulunamadı");
                while tsc() - c0 < mhz * US {}
            }
            (a0.wrapping_sub(apic_oku(APIC_SIMDI)), tsc() - c0)
        })
        .min()
        .unwrap();
    TSC_PER_US.store((tsc_farki / US).max(1), Relaxed);
    let ms = u64::from(sayim) * 1000 / US;
    serial(&alloc::format!("saat: APIC {ms}/ms, TSC {}/us\n", tsc_farki / US));
    assert!(ms > 0, "Yerel APIC zamanlayıcısı saymıyor");
    APIC_SAAT.store(true, Relaxed);
    apic_yaz(APIC_LVT_SAAT, 1 << 17 | 32); // dönemsel
    apic_yaz(APIC_ILK, ms as u32);
    unsafe { asm!("sti") }
    let (t0, c0) = (ticks(), tsc());
    while ticks() == t0 {
        assert!(tsc_us(tsc() - c0) < 1_000_000, "Yerel APIC kesmesi gelmiyor");
    }
    serial("saat: PIT vurmuyor, yerel APIC kullanılıyor\n");
}

pub fn saat_kaynagi() -> &'static str {
    if APIC_SAAT.load(Relaxed) { "yerel APIC (PIT kapalı)" } else { "PIT" }
}

/// İşlemcinin bildirdiği TSC hızı, MHz; bilinmiyorsa 0.
fn tsc_mhz() -> u64 {
    use core::arch::x86_64::__cpuid;
    let en = __cpuid(0).eax;
    if en >= 0x15 {
        let r = __cpuid(0x15);
        if r.eax != 0 && r.ebx != 0 && r.ecx != 0 {
            return u64::from(r.ecx) * u64::from(r.ebx) / u64::from(r.eax) / 1_000_000;
        }
    }
    // Kristal hızı bildirilmemişse temel hız TSC'ninkine eşittir.
    if en >= 0x16 { u64::from(__cpuid(0x16).eax & 0xFFFF) } else { 0 }
}

/// Yerel APIC açıksa 8259 kesmelerini LINT0 üzerinden geçirir.
fn route_pic() {
    if msr_oku(0x1B) & 0x800 != 0 {
        apic_yaz(0x350, 0x700);
    }
}

// ------------------------------------------------------------------- Zaman

pub fn ticks() -> u64 {
    TICKS.load(Relaxed)
}
pub fn tsc_us(d: u64) -> u64 {
    d / TSC_PER_US.load(Relaxed)
}
/// UTC sayılan saat: donanım saati ile kullanıcının düzeltmesi. Donanım saati hiç değiştirilmez, onu
/// bilgisayarın öteki sistemi de kullanır.
pub fn unix_ms() -> i64 {
    (BOOT_UNIX.load(Relaxed) * 1000 + ticks()) as i64 + FARK.load(Relaxed) * 1000
}
/// Seçilen saat diliminde duvar saati; ekranda ve dosyalarda bu görünür.
pub fn yerel_ms() -> i64 {
    unix_ms() + DILIM.load(Relaxed) * 60_000
}
/// Donanım saatine eklenen saniye ve saat dilimi, dakika. `ayar` saklar.
pub static FARK: AtomicI64 = AtomicI64::new(0);
pub static DILIM: AtomicI64 = AtomicI64::new(0);

/// Yerel yıl, ay, gün, saat, dakika, saniye.
pub fn yerel() -> [i64; 6] {
    let s = yerel_ms().div_euclid(1000);
    let ((y, m, d), t) = (civil(s.div_euclid(86400)), s.rem_euclid(86400));
    [y, m, d, t / 3600, t / 60 % 60, t % 60]
}

/// Yerel saat verilen an olsun diye gereken `FARK`. Gün, kısa ayda ayın sonuna iner; geçersiz
/// değerde `None`.
pub fn fark_bul([y, m, d, h, mi, s]: [i64; 6]) -> Option<i64> {
    let gecerli = (2000..2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d);
    if !gecerli || !(0..24).contains(&h) || !(0..60).contains(&mi) || !(0..60).contains(&s) {
        return None;
    }
    let sonraki = if m == 12 { days_from_civil(y + 1, 1, 1) } else { days_from_civil(y, m + 1, 1) };
    let gun = (days_from_civil(y, m, 1) + d - 1).min(sonraki - 1);
    let istenen = gun * 86400 + h * 3600 + mi * 60 + s;
    Some(FARK.load(Relaxed) + istenen - yerel_ms().div_euclid(1000))
}

fn rtc_unix() -> u64 {
    let rd = |r: u8| {
        outb(0x70, r | 0x80);
        inb(0x71)
    };
    let snap = || {
        for _ in 0..1_000_000 {
            if rd(0x0A) & 0x80 == 0 {
                break;
            }
        }
        [rd(0), rd(2), rd(4), rd(7), rd(8), rd(9)]
    };
    let mut a = snap();
    for _ in 0..10 {
        let b = snap();
        if a == b {
            break;
        }
        a = b;
    }
    let mode = rd(0x0B);
    let pm = a[2] & 0x80 != 0;
    a[2] &= 0x7F;
    if mode & 4 == 0 {
        a = a.map(|x| (x >> 4) * 10 + (x & 15));
    }
    if mode & 2 == 0 {
        a[2] = a[2] % 12 + if pm { 12 } else { 0 };
    }
    let [s, mi, h, d, mo, y] = a.map(u64::from);
    days_from_civil(2000 + y as i64, mo as i64, d as i64) as u64 * 86400 + h * 3600 + mi * 60 + s
}

// Howard Hinnant'ın takvim formülleri.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// Unix günü -> (yıl, ay, gün).
pub fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

// -------------------------------------------------------- Seri port

const COM1: u16 = 0x3F8;
static SERIAL: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

fn serial_init() {
    outb(COM1 + 7, 0x5A);
    if inb(COM1 + 7) != 0x5A {
        return;
    }
    for (r, v) in [(1, 0), (3, 0x80), (0, 1), (1, 0), (3, 3), (2, 0xC7), (4, 3)] {
        outb(COM1 + r, v);
    }
    SERIAL.store(true, Relaxed);
}

pub fn serial(s: &str) {
    if !SERIAL.load(Relaxed) {
        return;
    }
    for b in s.bytes() {
        for _ in 0..100_000 {
            if inb(COM1 + 5) & 0x20 != 0 {
                break;
            }
        }
        outb(COM1, b);
    }
}
