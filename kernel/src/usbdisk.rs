//! USB bellekler: `usbbellek` protokolünü xHCI sürücüsüne bağlar.
use crate::xhci::{self, Buf, EpDir, EpType, IfaceInfo};
use crate::arch;
use alloc::boxed::Box;
use alloc::vec::Vec;
use blok::BlockDev;
use usbbellek::{Bulk, Dir, UsbError};

const CONTROL_MS: u64 = 1000;

struct Stick {
    ctrl: usize,
    slot: u8,
    serial: u32,
    ep_in: u8,
    ep_out: u8,
}

impl Stick {
    /// Bellek çıkarılıp yuvasına başkası geldiyse ona hiçbir şey gönderilmez.
    fn check(&self) -> Result<(), UsbError> {
        xhci::is_same(self.ctrl, self.slot, self.serial).then_some(()).ok_or(UsbError::Gone)
    }
}

fn error(e: xhci::UsbError) -> UsbError {
    match e {
        xhci::UsbError::Stall => UsbError::Stall,
        xhci::UsbError::Timeout => UsbError::Timeout,
        xhci::UsbError::NoDevice | xhci::UsbError::Halted => UsbError::Gone,
        _ => UsbError::Other,
    }
}

impl Bulk for Stick {
    fn control(&mut self, setup: [u8; 8], data: &mut [u8]) -> Result<usize, UsbError> {
        self.check()?;
        let data = (!data.is_empty()).then_some(data);
        xhci::control_transfer(self.ctrl, self.slot, setup, data, CONTROL_MS).map_err(error)
    }
    fn bulk_out(&mut self, data: &[u8], ms: u32) -> Result<usize, UsbError> {
        self.check()?;
        xhci::bulk_transfer(self.ctrl, self.slot, self.ep_out, Buf::Out(data), ms.into()).map_err(error)
    }
    fn bulk_in(&mut self, data: &mut [u8], ms: u32) -> Result<usize, UsbError> {
        self.check()?;
        xhci::bulk_transfer(self.ctrl, self.slot, self.ep_in, Buf::In(data), ms.into()).map_err(error)
    }
    fn clear_halt(&mut self, dir: Dir) -> Result<(), UsbError> {
        self.check()?;
        let ep = if dir == Dir::In { self.ep_in } else { self.ep_out };
        xhci::clear_halt(self.ctrl, self.slot, ep, CONTROL_MS).map_err(error)
    }
    fn sleep_ms(&mut self, ms: u32) {
        let end = arch::ticks() + u64::from(ms) + 1;
        while arch::ticks() < end {
            core::hint::spin_loop();
        }
    }
}

/// Takılı bellekler. Yalnız açılışta aranır; sonradan takılan görülmez.
pub fn find() -> Vec<Box<dyn BlockDev>> {
    let mut out: Vec<Box<dyn BlockDev>> = Vec::new();
    for d in xhci::devices() {
        // Yığın depolama, SCSI, Bulk-Only.
        let fits = |i: &&IfaceInfo| (i.class, i.subclass, i.protocol, i.alt) == (8, 6, 0x50, 0);
        for i in d.interfaces.iter().filter(fits) {
            let ep = |dir| i.endpoints.iter().find(|e| e.ty == EpType::Bulk && e.dir == dir).map(|e| e.addr);
            let (Some(ep_in), Some(ep_out)) = (ep(EpDir::In), ep(EpDir::Out)) else { continue };
            let stick = Stick { ctrl: d.ctrl_id, slot: d.slot_id, serial: d.serial, ep_in, ep_out };
            out.extend(usbbellek::probe(stick, i.number).into_iter().map(|l| Box::new(l) as _));
        }
    }
    out
}
