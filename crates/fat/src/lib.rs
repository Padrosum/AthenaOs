//! FAT32 dosya sistemi (uzun adlar dahil), `no_std`.
#![no_std]
extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use blok::BlockDev;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Dev(blok::Error),
    /// FAT32 değil ya da desteklenmeyen biçim.
    NotFat32,
    /// Zincir ya da dizin tutarsız. Bu hatadan sonra yazılmamalı.
    Corrupt,
    NotFound,
    Exists,
    IsDir,
    NotDir,
    NotEmpty,
    NoSpace,
    BadName,
}

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub size: u32,
}

/// Bağlı birim. Yollar `/a/b` biçimindedir, kök `/` ya da boş dizgidir.
pub struct Fat<D> {
    #[allow(dead_code)]
    dev: D,
}

#[allow(unused_variables)]
impl<D: BlockDev> Fat<D> {
    pub fn mount(dev: D) -> Result<Self> {
        todo!()
    }
    /// Birim etiketi, sondaki boşluklar atılmış.
    pub fn label(&self) -> &str {
        todo!()
    }
    pub fn list(&mut self, path: &str) -> Result<Vec<Entry>> {
        todo!()
    }
    pub fn read(&mut self, path: &str) -> Result<Vec<u8>> {
        todo!()
    }
    /// Dosyayı bütünüyle yazar; varsa değiştirir. Üst klasör var olmalı.
    pub fn write(&mut self, path: &str, data: &[u8]) -> Result<()> {
        todo!()
    }
    pub fn mkdir(&mut self, path: &str) -> Result<()> {
        todo!()
    }
    /// Dosyayı ya da boş klasörü siler.
    pub fn remove(&mut self, path: &str) -> Result<()> {
        todo!()
    }
    pub fn free_bytes(&mut self) -> Result<u64> {
        todo!()
    }
    /// Bekleyen her şeyi aygıta yazar ve aygıtı boşaltır.
    pub fn flush(&mut self) -> Result<()> {
        todo!()
    }
}
