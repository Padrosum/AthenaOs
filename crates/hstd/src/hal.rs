//! Çekirdeğin sağladığı donanım işlevleri.
use alloc::string::String;
use core::sync::atomic::{AtomicPtr, Ordering};

pub struct Hal {
    pub write: fn(&str),
    /// Satır sonu dahil bir satır okur; `None` girdi bitti demektir.
    pub read_line: fn() -> Option<String>,
    pub sleep_ms: fn(u64),
    /// 1970'ten beri geçen milisaniye.
    pub now_ms: fn() -> i64,
    /// Kullanıcı çalışan programı kesmek istediyse `true`.
    pub interrupted: fn() -> bool,
}

static NULL_HAL: Hal = Hal {
    write: |_| {},
    read_line: || None,
    sleep_ms: |_| {},
    now_ms: || 0,
    interrupted: || false,
};
static HAL: AtomicPtr<Hal> = AtomicPtr::new(core::ptr::null_mut());

pub fn set(hal: &'static Hal) {
    HAL.store(hal as *const Hal as *mut Hal, Ordering::Release);
}

pub fn get() -> &'static Hal {
    // Yalnız `set` ile verilen 'static başvurular saklanır.
    unsafe { HAL.load(Ordering::Acquire).as_ref() }.unwrap_or(&NULL_HAL)
}
