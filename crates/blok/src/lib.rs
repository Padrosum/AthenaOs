//! Blok aygıtı arayüzü. Sürücüler [`BlockDev`] uygular, dosya sistemi onu kullanır.
#![no_std]
extern crate alloc;

pub mod bolum;

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::fmt;

/// Bütün arayüz 512 baytlık sektörlerle konuşur.
pub const SECTOR: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Aygıt isteği yerine getirmedi ya da zaman aşımına uğradı.
    Io,
    /// İstek aygıtın (ya da bölümün) dışına taşıyor.
    Range,
    /// Tampon boyu [`SECTOR`]'ün katı değil.
    Align,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::Io => "disk G/Ç hatası",
            Error::Range => "disk sınırı aşıldı",
            Error::Align => "tampon sektör katı değil",
        })
    }
}

pub type Result<T> = core::result::Result<T, Error>;

pub trait BlockDev {
    fn sectors(&self) -> u64;
    /// `buf.len()` SECTOR'ün katıdır; kaç sektör okunacağını o belirler.
    fn read(&mut self, lba: u64, buf: &mut [u8]) -> Result<()>;
    fn write(&mut self, lba: u64, buf: &[u8]) -> Result<()>;
    /// Dönünce önceki yazmalar kalıcıdır.
    fn flush(&mut self) -> Result<()>;
}

impl BlockDev for Box<dyn BlockDev> {
    fn sectors(&self) -> u64 {
        (**self).sectors()
    }
    fn read(&mut self, lba: u64, buf: &mut [u8]) -> Result<()> {
        (**self).read(lba, buf)
    }
    fn write(&mut self, lba: u64, buf: &[u8]) -> Result<()> {
        (**self).write(lba, buf)
    }
    fn flush(&mut self) -> Result<()> {
        (**self).flush()
    }
}

/// İsteğin sınır ve hizasını denetler.
pub fn check(sectors: u64, lba: u64, len: usize) -> Result<()> {
    if !len.is_multiple_of(SECTOR) {
        return Err(Error::Align);
    }
    match lba.checked_add((len / SECTOR) as u64) {
        Some(end) if end <= sectors => Ok(()),
        _ => Err(Error::Range),
    }
}

/// Bellekteki disk; sınamalar için.
pub struct MemDisk(pub Vec<u8>);

impl BlockDev for MemDisk {
    fn sectors(&self) -> u64 {
        (self.0.len() / SECTOR) as u64
    }
    fn read(&mut self, lba: u64, buf: &mut [u8]) -> Result<()> {
        check(self.sectors(), lba, buf.len())?;
        let at = lba as usize * SECTOR;
        buf.copy_from_slice(&self.0[at..at + buf.len()]);
        Ok(())
    }
    fn write(&mut self, lba: u64, buf: &[u8]) -> Result<()> {
        check(self.sectors(), lba, buf.len())?;
        let at = lba as usize * SECTOR;
        self.0[at..at + buf.len()].copy_from_slice(buf);
        Ok(())
    }
    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}

/// Aygıtın bir bölümü. Dışına hiçbir koşulda yazmaz.
pub struct Part<D> {
    pub dev: D,
    pub start: u64,
    pub len: u64,
}

impl<D: BlockDev> BlockDev for Part<D> {
    fn sectors(&self) -> u64 {
        self.len
    }
    fn read(&mut self, lba: u64, buf: &mut [u8]) -> Result<()> {
        check(self.len, lba, buf.len())?;
        self.dev.read(self.start + lba, buf)
    }
    fn write(&mut self, lba: u64, buf: &[u8]) -> Result<()> {
        check(self.len, lba, buf.len())?;
        self.dev.write(self.start + lba, buf)
    }
    fn flush(&mut self) -> Result<()> {
        self.dev.flush()
    }
}
