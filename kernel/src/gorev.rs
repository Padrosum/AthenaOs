//! İş birlikli görevler: yığın, yazmaç değişimi, zaman dilimi.
//!
//! Zamanlayıcı ve pencere yöneticisi çekirdeğin ilk yığınında döner ([`crate::pencere::run`]);
//! görevler birbirine değil hep ona geçer. Geçiş yalnız [`sleep_until`] ile olur, kesme görev
//! değiştirmez. Onu çağıran yerler: `interrupted`, `write`, `sleep_ms` ve `read_line` (HAL),
//! tuş bekleme, `GrFlip`, `PlayWait` ve editörün döngüsü. Kural için bkz. `global`.
use crate::arch;
use crate::global::Global;
use crate::heap::HEAP;
use alloc::boxed::Box;
use core::alloc::{GlobalAlloc, Layout};
use core::arch::global_asm;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

/// HolyC özyinelemesi yığında değil VM'in kendi listesinde durur (en çok 1024 çağrı). Yığını
/// derleyici kullanır; onun derinliğini holyp'deki `derinlik` sınırlar.
pub const STACK: usize = 1 << 20;
/// Yığının dibinde hiç kullanılmaması gereken bölge.
const GUARD: usize = 4096;
const FILL: u64 = 0x5441_534B_5441_534B;
/// Bekleyen varken bir görevin aralıksız çalışabileceği süre.
const SLICE_MS: u64 = 2;

// Çağrılanın koruması gereken yazmaçlar (SysV) ile MXCSR ve x87 denetim sözcüğü saklanır;
// kalanını çağıran Rust kodu zaten bozulmuş sayar.
global_asm!(
    r#"
.globl gorev_switch
gorev_switch:
  push rbp
  push rbx
  push r12
  push r13
  push r14
  push r15
  sub rsp, 8
  stmxcsr [rsp]
  fnstcw [rsp + 4]
  mov [rdi], rsp
  mov rsp, rsi
  ldmxcsr [rsp]
  fldcw [rsp + 4]
  add rsp, 8
  pop r15
  pop r14
  pop r13
  pop r12
  pop rbx
  pop rbp
  ret
"#
);

unsafe extern "sysv64" {
    fn gorev_switch(save: *mut usize, to: usize);
}

pub struct Task {
    stack: *mut u8,
    rsp: usize,
    body: Option<Box<dyn FnOnce()>>,
    pub done: bool,
    /// 0: hesap yapıyor, sırası gelince çalışır. Değilse bu ana kadar uyuyor.
    pub wake: u64,
    /// Harcadığı işlemci süresi (TSC).
    pub cpu: u64,
}

static MAIN: Global<usize> = Global::new(0);
static CUR: Global<*mut Task> = Global::new(null_mut());
/// Çalışan görevin inebileceği en alt adres; zamanlayıcıdayken 0.
static LOW: AtomicUsize = AtomicUsize::new(0);
static DEADLINE: AtomicU64 = AtomicU64::new(0);

const LAYOUT: Layout = match Layout::from_size_align(STACK, 16) {
    Ok(l) => l,
    Err(_) => panic!(),
};

extern "sysv64" fn entry() -> ! {
    if let Some(body) = unsafe { (**CUR.get()).body.take() } {
        body();
    }
    // Yeniden okunur: görev uyurken kaydı bellekte taşınmış olabilir.
    unsafe { (**CUR.get()).done = true };
    loop {
        sleep_until(u64::MAX);
    }
}

impl Task {
    /// Bellek yetmiyorsa `None`.
    pub fn new(body: Box<dyn FnOnce()>) -> Option<Self> {
        let stack = unsafe { HEAP.alloc(LAYOUT) };
        if stack.is_null() {
            return None;
        }
        let words = unsafe { core::slice::from_raw_parts_mut(stack as *mut u64, STACK / 8) };
        words.fill(FILL);
        let top = words.len();
        // entry'ye `ret` ile girilir; orada rsp 16'nın katından 8 eksik olmalı.
        words[top - 2] = entry as *const () as u64;
        words[top - 8..top - 2].fill(0);
        words[top - 9] = 0x1F80 | 0x037F << 32;
        let rsp = &raw const words[top - 9] as usize;
        Some(Self { stack, rsp, body: Some(body), done: false, wake: 1, cpu: 0 })
    }

    fn words(&self) -> &[u64] {
        unsafe { core::slice::from_raw_parts(self.stack as *const u64, STACK / 8) }
    }

    /// Yığının şimdiye kadar kullanılan kısmı, bayt.
    pub fn stack_used(&self) -> usize {
        STACK - 8 * self.words().iter().take_while(|w| **w == FILL).count()
    }
}

impl Drop for Task {
    fn drop(&mut self) {
        unsafe { HEAP.dealloc(self.stack, LAYOUT) };
    }
}

/// Görevi, sırasını bırakana kadar çalıştırır. Yalnız zamanlayıcıdan. `next`: başka birinin
/// uyanacağı en yakın an.
pub fn resume(t: *mut Task, next: u64) {
    DEADLINE.store((arch::ticks() + SLICE_MS).min(next), Relaxed);
    let t0 = arch::tsc();
    unsafe {
        *CUR.get() = t;
        (*t).wake = 0;
        LOW.store((*t).stack as usize + GUARD, Relaxed);
        gorev_switch(MAIN.get(), (*t).rsp);
        LOW.store(0, Relaxed);
        *CUR.get() = null_mut();
        (*t).cpu += arch::tsc() - t0;
        assert!((&(*t).words())[..GUARD / 8].iter().all(|w| *w == FILL), "Görev yığını taştı");
    }
}

/// Sırayı bırakır ve `tick` anına kadar uyur; 0 yalnız sırayı bırakır. Zamanlayıcıdan (açılıştan)
/// çağrılırsa bir saat vuruşu bekler.
pub fn sleep_until(tick: u64) {
    let t = *CUR.get();
    if t.is_null() {
        arch::idle();
        return;
    }
    unsafe {
        (*t).wake = tick;
        gorev_switch(&raw mut (*t).rsp, *MAIN.get());
    }
}

/// Dilimi dolduysa sırayı bırakır; çok sık çağrılabilir.
pub fn check() {
    if arch::ticks() >= DEADLINE.load(Relaxed) {
        sleep_until(0);
    }
}

/// Şimdiki görevin yığınında kalan yer, bayt; ilk yığında sınırsız sayılır.
pub fn kalan() -> usize {
    let x = 0u8;
    match LOW.load(Relaxed) {
        0 => usize::MAX / 2,
        alt => (&raw const x as usize).saturating_sub(alt),
    }
}

/// Saat kesmesinden: süren bir taşmayı, başka belleğe uzamadan yakalamak için. `LOW` değiştikten
/// sonra, yığın değişmeden de kesme gelebilir; ilk yığın bellek havuzunun altındadır, taşma değildir.
pub fn check_stack(rsp: usize) {
    assert!(rsp >= LOW.load(Relaxed) || rsp < HEAP.start(), "Görev yığını taştı");
}
