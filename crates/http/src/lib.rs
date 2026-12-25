//! HTTP/1.1 istemcisinin donanım gerektirmeyen yarısı. Ağdan gelen hiçbir bayt panik üretmez;
//! uzun işler parça parça yapılır, arada sırayı bırakmak çağırana kalır.
#![no_std]
extern crate alloc;

pub mod adres;
pub mod govde;
pub mod gzip;
pub mod harf;
pub mod ileti;
#[cfg(test)]
mod tests;

pub use adres::{Adres, form_kodla};
pub use govde::Govde;
pub use gzip::Gzip;
pub use harf::{Cevirici, Kod};
pub use ileti::{Bas, istek, yonlendirme};

/// Hatalar kullanıcıya olduğu gibi gösterilir.
pub type Sonuc<T> = Result<T, &'static str>;
