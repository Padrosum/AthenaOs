//! AHCI (SATA) disk sürücüsü (yoklamalı).
use alloc::boxed::Box;
use alloc::vec::Vec;
use blok::BlockDev;

/// Çalışan bütün diskler. Aygıt yanıt vermezse atlanır.
pub fn find() -> Vec<Box<dyn BlockDev>> {
    Vec::new()
}
