//! Arkheos: küçük araçlar için Türkçe betik dili. Tanımı `docs/ARKHEOS.md`.
//!
//! Dış dünya [`Konak`] ile gelir; çekirdek ve Linux'taki sınamalar kendi konağını verir.
//! Değerler kopyalanır gibi davranır (paylaşılan bellek yazılırken ayrılır), bu yüzden döngüsel
//! veri olamaz ve başvuru sayımı hiçbir şeyi sızdırmaz.
#![no_std]
extern crate alloc;

mod agac;
mod ayristir;
mod calistir;
mod deger;
mod sozcuk;
mod yerlesik;

pub use calistir::{Sonuc, Yorumcu};
pub use deger::Hata;
pub use sozcuk::ANAHTAR;
pub use yerlesik::YERLESIK;

use alloc::string::String;
use alloc::vec::Vec;

pub struct Girdi {
    pub ad: String,
    pub klasor: bool,
    pub boy: u64,
}

/// `$` komutunun parçası; `deger` ise `#{...}` ile gelmiştir.
pub struct Parca {
    pub metin: String,
    pub deger: bool,
}

pub type Is<T> = Result<T, String>;

/// Dilin sistemden istedikleri. Hata iletileri kullanıcıya olduğu gibi gösterilir.
pub trait Konak {
    fn yaz(&mut self, s: &str);
    /// Satır sonu içermez; girdi bittiyse ya da kesildiyse `None`.
    fn satir(&mut self) -> Option<String>;
    fn bekle(&mut self, ms: u64);
    /// Yerel saat, 1970'ten beri milisaniye.
    fn simdi(&self) -> i64;
    /// Sık çağrılır; öteki işlere sıra verir. Kullanıcı kestiyse `true`.
    fn kesildi(&mut self) -> bool;
    /// Kesme işlendi, sonraki satır çalışabilir.
    fn surdur(&mut self) {}
    /// `n` bayt güvenle ayrılabilir mi?
    fn yer(&self, n: usize) -> bool;
    /// Kalan yığın, bayt.
    fn yigin(&self) -> usize;
    fn rastgele(&mut self) -> u64;

    fn klasor(&self) -> String;
    fn gir(&mut self, yol: &str) -> Is<()>;
    fn tam_yol(&self, yol: &str) -> String;
    /// Klasörse `Some(true)`, dosyaysa `Some(false)`.
    fn tur(&self, yol: &str) -> Option<bool>;
    fn listele(&self, yol: &str) -> Is<Vec<Girdi>>;
    fn oku(&self, yol: &str) -> Is<Vec<u8>>;
    fn kaydet(&mut self, yol: &str, veri: &[u8]) -> Is<()>;
    fn klasor_ac(&mut self, yol: &str) -> Is<()>;
    fn sil(&mut self, yol: &str) -> Is<()>;
    fn tasi(&mut self, eski: &str, yeni: &str) -> Is<()>;
    fn indir(&mut self, adres: &str) -> Is<Vec<u8>>;
    /// Kabuk komutu; `yakala` ise çıktısı ekrana değil sonuca gider.
    fn kabuk(&mut self, komut: &[Parca], yakala: bool) -> Is<String>;
}
