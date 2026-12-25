//! İkinin kuvveti boylu bloklar ve boş listeler. Ayırma ve bırakma sabit zamanlıdır.
// shortcut: boş bloklar birleştirilmez, bir boydan kalan bellek başka boya geçmez.
use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::ptr::null_mut;

const MIN_SHIFT: usize = 4;

struct State {
    next: usize,
    end: usize,
    start: usize,
    used: usize,
    free: [*mut u8; 48],
}

pub struct Heap(UnsafeCell<State>);
// Kesme işleyicileri bellek ayırmaz.
unsafe impl Sync for Heap {}

#[global_allocator]
pub static HEAP: Heap = Heap(UnsafeCell::new(State {
    next: 0,
    end: 0,
    start: 0,
    used: 0,
    free: [null_mut(); 48],
}));

fn class(l: &Layout) -> usize {
    l.size().max(l.align()).max(1 << MIN_SHIFT).next_power_of_two().trailing_zeros() as usize
}

impl Heap {
    /// # Safety
    /// Aralık başka hiçbir şeyce kullanılmamalı.
    pub unsafe fn init(&self, start: usize, size: usize) {
        let s = unsafe { &mut *self.0.get() };
        (s.start, s.next, s.end) = (start, start, start + size);
    }
    pub fn used(&self) -> usize {
        unsafe { (*self.0.get()).used }
    }
    pub fn free(&self) -> usize {
        self.total() - self.used()
    }
    /// Açılıştan sonra değişmez; kesmeden de okunabilir.
    pub fn start(&self) -> usize {
        unsafe { (*self.0.get()).start }
    }
    pub fn total(&self) -> usize {
        let s = unsafe { &*self.0.get() };
        s.end - s.start
    }
}

unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let s = unsafe { &mut *self.0.get() };
        let c = class(&l);
        if c >= s.free.len() {
            return null_mut();
        }
        let size = 1usize << c;
        let head = s.free[c];
        let p = if !head.is_null() {
            s.free[c] = unsafe { *(head as *mut *mut u8) };
            head
        } else {
            // Sayfadan büyük bloklara sayfa hizası yeter; istenen hiza daha büyükse o.
            let align = size.min(4096).max(l.align());
            let at = (s.next + align - 1) & !(align - 1);
            if s.end.saturating_sub(at) < size {
                return null_mut();
            }
            s.next = at + size;
            at as *mut u8
        };
        s.used += size;
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let s = unsafe { &mut *self.0.get() };
        let c = class(&l);
        unsafe { *(p as *mut *mut u8) = s.free[c] };
        s.free[c] = p;
        s.used -= 1 << c;
    }
}
