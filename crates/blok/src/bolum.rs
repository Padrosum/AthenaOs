//! MBR ve GPT bölüm tablolarını okur. Hiçbir şey yazmaz.
use crate::{BlockDev, Result};
use alloc::vec::Vec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub start: u64,
    pub len: u64,
}

/// Dosya sistemi barındırabilecek alanlar. Bölüm tablosu yoksa bütün disk tek alandır.
pub fn scan<D: BlockDev>(dev: &mut D) -> Result<Vec<Region>> {
    let _ = dev;
    todo!()
}
