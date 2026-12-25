use core::cell::UnsafeCell;

/// Kilitsiz genel durum.
///
/// Tek işlemci çekirdeği ve tek görev var. Kesme işleyicileri bu türdeki
/// hiçbir değere dokunmaz, yalnız atomikleri kullanır (bkz. `kbd`, `arch`).
pub struct Global<T>(UnsafeCell<T>);
unsafe impl<T> Sync for Global<T> {}

impl<T> Global<T> {
    pub const fn new(v: T) -> Self {
        Self(UnsafeCell::new(v))
    }
    /// Dönen başvuru yaşarken aynı değer için yeniden çağrılmamalı.
    #[allow(clippy::mut_from_ref)]
    pub fn get(&self) -> &mut T {
        unsafe { &mut *self.0.get() }
    }
}
