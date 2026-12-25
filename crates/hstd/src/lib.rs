//! holyp'nin `std::` yollarını çekirdekte karşılayan küçük katman.
//!
//! holyp kaynakları `extern crate hstd as std;` ile bu crate'i `std` sanır.
//! Donanım tarafı [`hal`] üzerinden çekirdekten gelir.
#![no_std]
extern crate alloc;

pub use alloc::{borrow, boxed, rc, string, vec};
pub use core::{cell, cmp, error, fmt, iter, mem, result, sync, time};

pub mod collections {
    pub use alloc::collections::*;
    pub use hashbrown::{HashMap, HashSet};
}

pub mod fs;
pub mod hal;
pub mod io;
pub mod kalici;

pub mod thread {
    pub fn sleep(d: core::time::Duration) {
        (crate::hal::get().sleep_ms)(d.as_millis() as u64)
    }
}

/// `std`'nin otomatik gelen adları; her holyp dosyasının başına `use` ile eklenir.
pub mod prelude {
    pub use crate::F64Ext;
    pub use alloc::borrow::ToOwned;
    pub use alloc::boxed::Box;
    pub use alloc::string::{String, ToString};
    pub use alloc::vec::Vec;
    pub use alloc::{format, vec};
}

/// `core`'da bulunmayan f64 işlemleri.
pub trait F64Ext {
    fn powf(self, e: f64) -> f64;
    fn sqrt(self) -> f64;
    fn sin(self) -> f64;
    fn cos(self) -> f64;
    fn tan(self) -> f64;
    fn floor(self) -> f64;
    fn ceil(self) -> f64;
    fn round(self) -> f64;
}

impl F64Ext for f64 {
    fn powf(self, e: f64) -> f64 { libm::pow(self, e) }
    fn sqrt(self) -> f64 { libm::sqrt(self) }
    fn sin(self) -> f64 { libm::sin(self) }
    fn cos(self) -> f64 { libm::cos(self) }
    fn tan(self) -> f64 { libm::tan(self) }
    fn floor(self) -> f64 { libm::floor(self) }
    fn ceil(self) -> f64 { libm::ceil(self) }
    fn round(self) -> f64 { libm::round(self) }
}
