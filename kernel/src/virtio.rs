//! virtio-blk sürücüsü (virtio 1.x, PCI, yoklamalı).
use alloc::vec::Vec;
use blok::{BlockDev, Result};

pub struct VirtioBlk;

/// Bulunan bütün virtio-blk aygıtları, PCI sırasıyla. Çalıştırılamayan aygıt atlanır.
pub fn find() -> Vec<VirtioBlk> {
    Vec::new()
}

impl BlockDev for VirtioBlk {
    fn sectors(&self) -> u64 {
        0
    }
    fn read(&mut self, _lba: u64, _buf: &mut [u8]) -> Result<()> {
        Err(blok::Error::Io)
    }
    fn write(&mut self, _lba: u64, _buf: &[u8]) -> Result<()> {
        Err(blok::Error::Io)
    }
    fn flush(&mut self) -> Result<()> {
        Err(blok::Error::Io)
    }
}
