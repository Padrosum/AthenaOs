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

/// Adres birebir eşliyse, bulunduğu sayfanın sonuna kalan bayt.
fn mapped(addr: u64) -> Option<u64> {
    const PHYS: u64 = 0x000F_FFFF_FFFF_F000;
    let (cr3, cr4): (u64, u64);
    unsafe { asm!("mov {}, cr3", "mov {}, cr4", out(reg) cr3, out(reg) cr4) }
    let top = if cr4 & 1 << 12 != 0 { 5 } else { 4 };
    if addr >> (12 + 9 * top - 1) != 0 {
        return None;
    }
    let mut table = cr3 & PHYS;
    for level in (0..top).rev() {
        let shift = 12 + 9 * level;
        let e = unsafe { *((table + (addr >> shift & 511) * 8) as *const u64) };
        if e & 1 == 0 {
            return None;
        }
        if level == 0 || e & 1 << 7 != 0 && level <= 2 {
            let size = 1u64 << shift;
            let page = e & PHYS & !(size - 1);
            return (page == addr & !(size - 1)).then(|| size - (addr & (size - 1)));
        }
        table = e & PHYS;
    }
    None
}
