//! Sürücülerin ortak belleği: DMA tamponu ve denetlenmiş MMIO adresi.
use alloc::alloc::{Layout, alloc_zeroed, dealloc};
use core::arch::asm;
use core::mem::forget;

/// Aygıtın okuyup yazdığı, sıfırlanmış, hizalı bellek. Bellek birebir eşlidir.
pub struct DmaBuf {
    pub ptr: *mut u8,
    layout: Layout,
}

unsafe impl Send for DmaBuf {}

impl DmaBuf {
    pub fn new_zeroed(size: usize, align: usize) -> Option<Self> {
        let layout = Layout::from_size_align(size, align).ok()?;
        let ptr = unsafe { alloc_zeroed(layout) };
        if ptr.is_null() { None } else { Some(Self { ptr, layout }) }
    }

    pub fn phys(&self) -> u64 {
        self.ptr as u64
    }

    /// Aygıt hâlâ yazıyor olabilirse bellek geri verilmez.
    pub fn leak(self) {
        forget(self);
    }
}

impl Drop for DmaBuf {
    fn drop(&mut self) {
        unsafe { dealloc(self.ptr, self.layout) }
    }
}

/// BAR'ın sanal adresi. Ürün yazılımı bu aralığı eşlememişse `None`: sayfa hatasıyla
/// çökmek yerine aygıt atlanır.
pub fn mmio(base: u64, size: u64) -> Option<*mut u8> {
    let last = base.checked_add(size.checked_sub(1)?)?;
    let mut at = base & !0xFFF;
    while at <= last {
        at = at.checked_add(mapped(at)?)?;
    }
    Some(base as *mut u8)
}

/// `mmio` gibi, ama eşlenmemiş sayfaları önbelleksiz olarak kendisi eşler: ürün yazılımı 4 GB'ın
/// üstüne koyduğu BAR'ı eşlemeden bırakabilir. Tablo için bellek yoksa `None`.
pub fn mmio_esle(base: u64, size: u64) -> Option<*mut u8> {
    let last = base.checked_add(size.checked_sub(1)?)?;
    let mut at = base & !0xFFF;
    while at <= last {
        if leaf(at).is_none() {
            esle(at)?;
        }
        at += 4096;
    }
    mmio(base, size)
}

/// Sınama için: adresi eşleyen girdiyi (1 GB'lık da olabilir) siler.
#[cfg(feature = "wifi-sim")]
pub fn esleme_sil(addr: u64) {
    if let Some((e, _)) = leaf(addr) {
        unsafe {
            let cr0: u64;
            asm!("mov {}, cr0", out(reg) cr0);
            asm!("mov cr0, {}", in(reg) cr0 & !(1 << 16));
            e.write_volatile(0);
            asm!("mov cr0, {}", "invlpg [{}]", in(reg) cr0, in(reg) addr);
        }
    }
}

/// Boş bir 4 KB'lık sayfayı birebir ve önbelleksiz eşler. Var olan girdiye dokunmaz.
fn esle(addr: u64) -> Option<()> {
    let (cr0, cr3, cr4): (u64, u64, u64);
    unsafe { asm!("mov {}, cr0", "mov {}, cr3", "mov {}, cr4", out(reg) cr0, out(reg) cr3, out(reg) cr4) }
    let top = if cr4 & 1 << 12 != 0 { 5 } else { 4 };
    // CET açıkken CR0.WP kapatılamaz (bkz. `write_combine`).
    if addr >> (12 + 9 * top - 1) != 0 || cr4 & 1 << 23 != 0 {
        return None;
    }
    let mut table = cr3 & PHYS;
    for level in (0..top).rev() {
        let e = (table + (addr >> (12 + 9 * level) & 511) * 8) as *mut u64;
        let old = unsafe { *e };
        if old & 1 == 0 {
            // Var, yazılabilir; son düzeyde ayrıca PWT ve PCD.
            let new = if level == 0 {
                addr & PHYS | 0b11011
            } else {
                let t = DmaBuf::new_zeroed(4096, 4096)?;
                let p = t.phys();
                t.leak();
                p | 0b11
            };
            unsafe {
                asm!("mov cr0, {}", in(reg) cr0 & !(1 << 16));
                e.write_volatile(new);
                asm!("mov cr0, {}", "invlpg [{}]", in(reg) cr0, in(reg) addr);
            }
        }
        table = unsafe { *e } & PHYS;
    }
    Some(())
}

/// Adres birebir eşliyse, bulunduğu sayfanın sonuna kalan bayt.
fn mapped(addr: u64) -> Option<u64> {
    let (e, size) = leaf(addr)?;
    let page = unsafe { *e } & PHYS & !(size - 1);
    (page == addr & !(size - 1)).then(|| size - (addr & (size - 1)))
}

const PHYS: u64 = 0x000F_FFFF_FFFF_F000;

/// Adresi eşleyen son sayfa tablosu girdisi ve sayfanın boyu.
fn leaf(addr: u64) -> Option<(*mut u64, u64)> {
    let (cr3, cr4): (u64, u64);
    unsafe { asm!("mov {}, cr3", "mov {}, cr4", out(reg) cr3, out(reg) cr4) }
    let top = if cr4 & 1 << 12 != 0 { 5 } else { 4 };
    if addr >> (12 + 9 * top - 1) != 0 {
        return None;
    }
    let mut table = cr3 & PHYS;
    for level in (0..top).rev() {
        let shift = 12 + 9 * level;
        let at = (table + (addr >> shift & 511) * 8) as *mut u64;
        let e = unsafe { *at };
        if e & 1 == 0 {
            return None;
        }
        if level == 0 || e & 1 << 7 != 0 && level <= 2 {
            return Some((at, 1 << shift));
        }
        table = e & PHYS;
    }
    None
}

/// Eşli bir çerçeve arabelleğini "write-combining" yapar. Ürün yazılımı onu çoğunlukla önbelleksiz
/// bırakır; o zaman her yazma veri yolunda tek başına gider, 4K'da tam ekran çok yavaşlar.
/// PAT'in 4. girdisi kullanılır: UEFI'nin sayfaları PAT bitini hiç kullanmadığı için başka
/// belleğin türü değişmez.
pub fn write_combine(base: u64, size: u64) {
    const PAT: u32 = 0x277;
    const CACHE: u64 = 1 << 3 | 1 << 4;
    let (cr0, cr3, cr4): (u64, u64, u64);
    unsafe {
        asm!("mov {}, cr0", "mov {}, cr3", "mov {}, cr4", out(reg) cr0, out(reg) cr3, out(reg) cr4);
        // CET açıkken CR0.WP kapatılamaz; ekran yavaş kalır ama çalışır.
        if cr4 & 1 << 23 != 0 {
            return;
        }
        let (lo, hi): (u32, u32);
        asm!("rdmsr", in("ecx") PAT, out("eax") lo, out("edx") hi);
        asm!("wrmsr", in("ecx") PAT, in("eax") lo, in("edx") hi & !0xFF | 1);
        // Tablolar yazmaya karşı korunmuş olabilir.
        asm!("mov cr0, {}", in(reg) cr0 & !(1 << 16));
        let mut at = base;
        while at < base + size {
            let Some((e, page)) = leaf(at) else { break };
            if page == 1 << 30 {
                // 1 GB'lık sayfada başka aygıtlar da durur; önce 2 MB'lıklara bölünür.
                let Some(t) = DmaBuf::new_zeroed(4096, 4096) else { break };
                let old = *e;
                let first = old & PHYS & !(page - 1);
                for i in 0..512 {
                    *(t.ptr as *mut u64).add(i) = first + ((i as u64) << 21) | old & !PHYS;
                }
                *e = t.phys() | old & 7;
                t.leak();
                continue;
            }
            // Son 2 MB'lık sayfanın artanı da ekran kartınındır: belleği 2'nin kuvveti boydadır.
            *e = *e & !CACHE | if page == 4096 { 1 << 7 } else { 1 << 12 };
            at = (at & !(page - 1)) + page;
        }
        asm!(
            "wbinvd",
            "mov cr4, {no_global}", "mov cr3, {cr3}", "mov cr4, {cr4}",
            "mov cr0, {cr0}",
            no_global = in(reg) cr4 & !(1 << 7), cr3 = in(reg) cr3, cr4 = in(reg) cr4, cr0 = in(reg) cr0,
        );
    }
}
