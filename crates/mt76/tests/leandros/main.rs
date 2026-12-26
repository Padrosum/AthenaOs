//! LeandrOS'un `drivers/mt7921-tests` sınamaları (GPL-3.0), sahte karta karşı.
//! `MT7921_FW_DIR` açılmış (.zst olmayan) gerçek dosyaları gösterirse onlarla da sınanır.
#![allow(dead_code, clippy::all)]
pub use mt76::{bus, dma, fw, mcu, op, regs, sim};
mod dma_tests;
mod fw_tests;
mod mcu_tests;
mod op_tests;
mod sim_tests;
