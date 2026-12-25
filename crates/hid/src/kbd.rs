//! Klavye durum farkı, tuş bırakma ve yazılımsal yineleme (auto-repeat).

use crate::desc::DecodedKbd;
use crate::keymap::{is_lock_scancode, is_modifier_scancode};

/// İlk yineleme gecikmesi (ms).
pub const REPEAT_DELAY_MS: u16 = 400;
/// Yineleme aralığı (ms, ~30/sn).
pub const REPEAT_PERIOD_MS: u16 = 33;

/// Tek bir USB klavye arayüzünün basılı tuş ve yineleme durumu.
#[derive(Debug, Clone, Copy)]
pub struct KbdState {
    down: [u64; 4],
    repeat_key: Option<u8>,
    repeat_ms: u16,
}

impl Default for KbdState {
    fn default() -> Self {
        Self::new()
    }
}

impl KbdState {
    pub const fn new() -> Self {
        Self { down: [0; 4], repeat_key: None, repeat_ms: 0 }
    }

    /// Gelen klavye raporunu önceki durumla karşılaştırır; değişen tuşları bildirir.
    /// Taşma raporları (`rollover`) yoksayılır.
    pub fn apply(&mut self, report: &DecodedKbd, mut emit: impl FnMut(u8, bool)) {
        if report.rollover {
            return;
        }
        let next = report.down;

        // 1. Bırakılan tuşlar
        for w in 0..4 {
            let mut rel = self.down[w] & !next[w];
            while rel != 0 {
                let bit = rel.trailing_zeros() as u8;
                rel &= rel - 1;
                let ix = ((w as u8) << 6) | bit;
                if self.repeat_key == Some(ix) {
                    self.repeat_key = None;
                }
                emit(ix, false);
            }
        }

        // 2. Yeni basılan değiştiriciler (aynı raporda Shift + harf gelirse Shift önce düşsün)
        for w in 0..4 {
            let mut prs = next[w] & !self.down[w];
            while prs != 0 {
                let bit = prs.trailing_zeros() as u8;
                prs &= prs - 1;
                let ix = ((w as u8) << 6) | bit;
                if is_modifier_scancode(ix) {
                    emit(ix, true);
                }
            }
        }

        // 3. Yeni basılan öteki tuşlar (son basılan yinelenir; kilit tuşları yinelenmez)
        for w in 0..4 {
            let mut prs = next[w] & !self.down[w];
            while prs != 0 {
                let bit = prs.trailing_zeros() as u8;
                prs &= prs - 1;
                let ix = ((w as u8) << 6) | bit;
                if !is_modifier_scancode(ix) {
                    if !is_lock_scancode(ix) {
                        self.repeat_key = Some(ix);
                        self.repeat_ms = REPEAT_DELAY_MS;
                    }
                    emit(ix, true);
                }
            }
        }

        self.down = next;
    }

    /// 1 ms saat vuruşunda çağrılır; son basılan tuşun yinelemesini üretir.
    pub fn tick(&mut self, mut emit: impl FnMut(u8, bool)) {
        let Some(ix) = self.repeat_key else {
            return;
        };
        if self.repeat_ms > 1 {
            self.repeat_ms -= 1;
        } else {
            self.repeat_ms = REPEAT_PERIOD_MS;
            emit(ix, true);
        }
    }

    /// Hata veya çıkarma durumunda basılı kalan bütün tuşları bırakır.
    pub fn release_all(&mut self, mut emit: impl FnMut(u8, bool)) {
        for w in 0..4 {
            let mut bits = self.down[w];
            while bits != 0 {
                let bit = bits.trailing_zeros() as u8;
                bits &= bits - 1;
                let ix = ((w as u8) << 6) | bit;
                emit(ix, false);
            }
        }
        self.down = [0; 4];
        self.repeat_key = None;
        self.repeat_ms = 0;
    }

    /// Basılı tuş maskesini alıp durumu sıfırlar (ana görevde çıkarma sırasında).
    pub fn take_down_mask(&mut self) -> [u64; 4] {
        let d = self.down;
        self.down = [0; 4];
        self.repeat_key = None;
        self.repeat_ms = 0;
        d
    }

    pub fn any_down(&self) -> bool {
        self.down != [0; 4]
    }
}
