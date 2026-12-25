//! Çekirdeğin HolyC'ye açtığı yerleşik işlevler (grafik, klavye, ses...).
use crate::error::Result;
use crate::value::Value;
use crate::vm::Vm;
use core::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};

pub struct HostFn {
    pub name: &'static str,
    pub arity: u8,
    pub run: fn(&mut Vm, &[Value]) -> Result<Value>,
}

static TABLE: AtomicPtr<HostFn> = AtomicPtr::new(core::ptr::null_mut());
static LEN: AtomicUsize = AtomicUsize::new(0);

/// İlk `Vm` kurulmadan önce bir kez çağrılır.
pub fn register(fns: &'static [HostFn]) {
    TABLE.store(fns.as_ptr() as *mut HostFn, Ordering::Relaxed);
    LEN.store(fns.len(), Ordering::Release);
}

pub fn all() -> &'static [HostFn] {
    let n = LEN.load(Ordering::Acquire);
    if n == 0 {
        return &[];
    }
    // `register` yalnız 'static dilim kabul eder.
    unsafe { core::slice::from_raw_parts(TABLE.load(Ordering::Relaxed), n) }
}
