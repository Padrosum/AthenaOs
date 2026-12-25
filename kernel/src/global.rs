use core::cell::UnsafeCell;

/// Kilitsiz genel durum.
///
/// Tek işlemci çekirdeği var ve görevler iş birliklidir: sıra yalnız `gorev::sleep_until`
/// içinde değişir (onu çağıran yerler `gorev`in başında sayılır). Bu yüzden:
///
/// 1. `get()`ten, `pencere::cur()`dan ya da onların içinden alınan hiçbir başvuru, sırayı
///    bırakabilen bir çağrının öte yanına taşınmaz; çağrıdan sonra yeniden alınır.
/// 2. Dosya sistemi (`hstd::fs`, `hstd::kalici`), blok sürücüleri ve ses, işlerinin ortasında
///    sırayı bırakmaz: yalnız `con::print` ve `now_ms` gibi bırakmayan işlevleri çağırır. Sürücü
///    `arch::idle` ile bekler, `gorev` işlevleriyle değil.
/// 3. VM kendi görevine aittir; ödünçteyken sıranın değişmesi zararsızdır.
/// 4. Kesme işleyicileri bu türdeki hiçbir değere dokunmaz, yalnız atomikleri kullanır.
pub struct Global<T>(UnsafeCell<T>);
unsafe impl<T> Sync for Global<T> {}

impl<T> Global<T> {
    pub const fn new(v: T) -> Self {
        Self(UnsafeCell::new(v))
    }
    /// Dönen başvuru yaşarken aynı değer için yeniden çağrılmamalı; yukarıdaki kurala bakın.
    #[allow(clippy::mut_from_ref)]
    pub fn get(&self) -> &mut T {
        unsafe { &mut *self.0.get() }
    }
}
