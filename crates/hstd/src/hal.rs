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
    pub mem: fn() -> Mem,
    /// Göreli yolların çözüldüğü klasör; kök için boş.
    pub cwd: fn() -> String,
    /// Kalan yığın, bayt.
    pub yigin: fn() -> usize,
}

/// Belleğin durumu, bayt.
#[derive(Clone, Copy)]
pub struct Mem {
    pub free: usize,
    /// Şu an verilebilecek en büyük blok.
    pub largest: usize,
    pub total: usize,
}

impl Mem {
    /// Program `n` bayt alabilir mi? Belleğin sekizde biri kabuğa, düzenleyiciye ve pencerelere
    /// kalır. Küçük istekler payın yarısına inebilir: bellek doluyken de komut derlenip çalışsın.
    pub fn fits(&self, n: usize) -> bool {
        self.leaves(n, self.total / if n <= self.total / 64 { 16 } else { 8 })
    }

    /// Toplamı `n` olan, en büyüğü onun dörtte birini geçmeyen parçalar.
    pub fn fits_parts(&self, n: usize) -> bool {
        let keep = self.total / 8;
        self.fits(n) || self.fits(n / 4) && n.saturating_add(keep) <= self.free
    }

    /// Dosyalar payın hiçbir yerine inmez: disk dolunca `Del`e yer kalsın.
    pub fn fits_file(&self, n: usize) -> bool {
        self.leaves(n, self.total / 8)
    }

    /// Ayırıcı ikinin kuvvetine yuvarlar.
    fn leaves(&self, n: usize, keep: usize) -> bool {
        n.checked_next_power_of_two()
            .is_some_and(|n| n <= self.largest && n.saturating_add(keep) <= self.free)
    }

    /// `fits`e sormadan ayıranlar payı da yemeye başladı mı?
    pub fn low(&self) -> bool {
        self.free < self.total / 32
    }
}

static NULL_HAL: Hal = Hal {
    write: |_| {},
    read_line: || None,
    sleep_ms: |_| {},
    now_ms: || 0,
    interrupted: || false,
    mem: || Mem { free: 1 << 30, largest: 1 << 30, total: 1 << 30 },
    cwd: String::new,
    yigin: || usize::MAX,
};
static HAL: AtomicPtr<Hal> = AtomicPtr::new(core::ptr::null_mut());

pub fn set(hal: &'static Hal) {
    HAL.store(hal as *const Hal as *mut Hal, Ordering::Release);
}

pub fn get() -> &'static Hal {
    // Yalnız `set` ile verilen 'static başvurular saklanır.
    unsafe { HAL.load(Ordering::Acquire).as_ref() }.unwrap_or(&NULL_HAL)
}
