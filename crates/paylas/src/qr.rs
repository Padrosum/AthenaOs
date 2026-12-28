use alloc::vec;
use alloc::vec::Vec;
use qrcodegen_no_heap::{QrCode, QrCodeEcc, Version};

/// Adresin karekodu.
pub struct Qr {
    en: usize,
    noktalar: Vec<bool>,
}

impl Qr {
    pub fn yeni(s: &str) -> Option<Self> {
        const EN: Version = Version::new(10);
        let mut a = vec![0u8; EN.buffer_len()];
        let mut b = vec![0u8; EN.buffer_len()];
        let q = QrCode::encode_text(s, &mut a, &mut b, QrCodeEcc::Medium, Version::MIN, EN, None, true).ok()?;
        let en = q.size();
        let noktalar = (0..en * en).map(|i| q.get_module(i % en, i / en)).collect();
        Some(Self { en: en as usize, noktalar })
    }
    pub fn en(&self) -> usize {
        self.en
    }
    /// Koyu mu; dışarısı açıktır.
    pub fn nokta(&self, x: i64, y: i64) -> bool {
        let ic = |n: i64| usize::try_from(n).ok().filter(|n| *n < self.en);
        ic(x).zip(ic(y)).is_some_and(|(x, y)| self.noktalar[y * self.en + x])
    }
}
