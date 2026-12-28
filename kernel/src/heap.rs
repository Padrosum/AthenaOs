//! Çekirdeğin yığın belleği; ayırıcının kendisi `crates/ayirici`de.
use ayirici::Ayirici;
use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
use hstd::hal::Mem;

/// Açıkken bırakılan her bellek parçası sıfırlanır (parola kasası).
pub static SIL: AtomicBool = AtomicBool::new(false);

struct State {
    a: Ayirici,
    start: usize,
}

pub struct Heap(UnsafeCell<State>);
// Kesme işleyicileri bellek ayırmaz.
unsafe impl Sync for Heap {}

#[global_allocator]
pub static HEAP: Heap = Heap(UnsafeCell::new(State { a: Ayirici::new(), start: 0 }));

impl Heap {
    /// # Safety
    /// Aralık başka hiçbir şeyce kullanılmamalı.
    pub unsafe fn init(&self, start: usize, size: usize) {
        let s = unsafe { &mut *self.0.get() };
        s.start = start;
        unsafe { s.a.init(start, size) };
    }
    fn a(&self) -> &Ayirici {
        unsafe { &(*self.0.get()).a }
    }
    pub fn used(&self) -> usize {
        self.a().used()
    }
    pub fn free(&self) -> usize {
        self.a().free()
    }
    pub fn total(&self) -> usize {
        self.a().total()
    }
    /// HAL için; sınırların anlamı `hstd::hal::Mem`de.
    pub fn mem(&self) -> Mem {
        Mem { free: self.free(), largest: self.a().largest(), total: self.total() }
    }
    /// Açılıştan sonra değişmez; kesmeden de okunabilir.
    pub fn start(&self) -> usize {
        unsafe { (*self.0.get()).start }
    }
}

unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        unsafe { (*self.0.get()).a.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if SIL.load(Relaxed) {
            unsafe { p.write_bytes(0, l.size()) };
            // Derleyici ölü yazma sayıp atmasın.
            core::hint::black_box(p);
        }
        unsafe { (*self.0.get()).a.dealloc(p, l) }
    }
}
