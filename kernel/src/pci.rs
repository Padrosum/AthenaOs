//! PCI taraması (yapılandırma alanı, 0xCF8/0xCFC).
use crate::global::Global;
use alloc::vec::Vec;
use core::arch::asm;

const CFG_ADDR: u16 = 0xCF8;
const CFG_DATA: u16 = 0xCFC;

const CMD_IO: u16 = 1 << 0;
const CMD_MEM: u16 = 1 << 1;
const CMD_BUS_MASTER: u16 = 1 << 2;
const CMD_INTX_DISABLE: u16 = 1 << 10;

const STATUS_CAP_LIST: u16 = 1 << 4;
const CAP_PM: u8 = 0x01;
const CAP_MSI: u8 = 0x05;
const CAP_MSIX: u8 = 0x11;

fn outl(port: u16, v: u32) {
    unsafe { asm!("out dx, eax", in("dx") port, in("eax") v, options(nomem, nostack)) }
}
fn inl(port: u16) -> u32 {
    let v: u32;
    unsafe { asm!("in eax, dx", out("eax") v, in("dx") port, options(nomem, nostack)) }
    v
}
fn outw(port: u16, v: u16) {
    unsafe { asm!("out dx, ax", in("dx") port, in("ax") v, options(nomem, nostack)) }
}
fn inw(port: u16) -> u16 {
    let v: u16;
    unsafe { asm!("in ax, dx", out("ax") v, in("dx") port, options(nomem, nostack)) }
    v
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Addr {
    pub bus: u8,
    pub dev: u8,
    pub func: u8,
}

impl Addr {
    fn cfg(self, offset: u8) -> u32 {
        0x8000_0000
            | (u32::from(self.bus) << 16)
            | (u32::from(self.dev & 0x1F) << 11)
            | (u32::from(self.func & 0x07) << 8)
            | u32::from(offset & 0xFC)
    }

    pub fn read_u32(self, offset: u8) -> u32 {
        outl(CFG_ADDR, self.cfg(offset));
        inl(CFG_DATA)
    }

    pub fn write_u32(self, offset: u8, v: u32) {
        outl(CFG_ADDR, self.cfg(offset));
        outl(CFG_DATA, v);
    }

    pub fn read_u16(self, offset: u8) -> u16 {
        outl(CFG_ADDR, self.cfg(offset));
        inw(CFG_DATA + u16::from(offset & 2))
    }

    /// 16 bitlik yazma bitişik RW1C durum yazmacına dokunmaz.
    pub fn write_u16(self, offset: u8, v: u16) {
        outl(CFG_ADDR, self.cfg(offset));
        outw(CFG_DATA + u16::from(offset & 2), v);
    }

    pub fn read_u8(self, offset: u8) -> u8 {
        (self.read_u32(offset) >> ((offset & 3) * 8)) as u8
    }

    /// Sınıf, alt sınıf ve programlama arayüzü: 0x010601 = AHCI, 0x010802 = NVMe.
    pub fn class(self) -> u32 {
        self.read_u32(0x08) >> 8
    }

    /// DMA açık mı; zaman aşımında `disable_bus_master` ile kapatılır.
    pub fn bus_master(self) -> bool {
        let cmd = self.read_u16(0x04);
        cmd != u16::MAX && cmd & CMD_BUS_MASTER != 0
    }

    /// Yalnız bellek erişimini açar, eski INTx kesmesini kapatır; DMA'ya dokunmaz.
    pub fn enable_mmio(self) {
        let cmd = self.read_u16(0x04);
        if cmd != u16::MAX {
            self.write_u16(0x04, cmd | CMD_MEM | CMD_INTX_DISABLE);
        }
    }

    /// Bellek erişimi ve DMA'yı açar; eski INTx kesmesini kapatır.
    pub fn enable_mmio_dma(self) {
        let cmd = self.read_u16(0x04);
        if cmd != u16::MAX {
            self.write_u16(0x04, cmd | CMD_MEM | CMD_BUS_MASTER | CMD_INTX_DISABLE);
        }
    }

    /// Aygıtın DMA yapmasını engeller (zaman aşımı veya kapatma).
    pub fn disable_bus_master(self) {
        let cmd = self.read_u16(0x04);
        if cmd != u16::MAX {
            self.write_u16(0x04, cmd & !CMD_BUS_MASTER);
        }
    }

    /// Aygıt uyku durumundaysa (D1-D3) D0 güç durumuna geçirir.
    pub fn ensure_d0(self) -> bool {
        for cap in self.caps() {
            if cap.id == CAP_PM {
                let pmcsr = self.read_u16(cap.offset + 4);
                if pmcsr & 3 != 0 {
                    self.write_u16(cap.offset + 4, pmcsr & !3);
                    return true;
                }
                return false;
            }
        }
        false
    }

    /// MSI ve MSI-X yetenekleri açıksa kapatır.
    pub fn disable_msi(self) {
        for cap in self.caps() {
            match cap.id {
                CAP_MSI => {
                    let ctrl = self.read_u16(cap.offset + 2);
                    if ctrl & 1 != 0 {
                        self.write_u16(cap.offset + 2, ctrl & !1);
                    }
                }
                CAP_MSIX => {
                    let ctrl = self.read_u16(cap.offset + 2);
                    if ctrl & 0x8000 != 0 {
                        self.write_u16(cap.offset + 2, ctrl & !0x8000);
                    }
                }
                _ => {}
            }
        }
    }

    /// Tür 0 aygıtın bellek BAR'larını okur ve boyutlarını ölçer.
    pub fn mem_bars(self) -> [Option<MemBar>; 6] {
        let mut out = [None; 6];
        let cmd = self.read_u16(0x04);
        // BAR boyut ölçümü sırasında çözmeyi geçici olarak kapat.
        self.write_u16(0x04, cmd & !(CMD_IO | CMD_MEM));

        let mut i = 0usize;
        while i < 6 {
            let off = 0x10 + (i as u8) * 4;
            let orig_lo = self.read_u32(off);
            if orig_lo & 1 != 0 {
                i += 1;
                continue;
            }
            let kind = (orig_lo >> 1) & 0x3;
            match kind {
                0 => {
                    let base = u64::from(orig_lo & !0xFu32);
                    self.write_u32(off, u32::MAX);
                    let mask = self.read_u32(off) & !0xFu32;
                    self.write_u32(off, orig_lo);
                    if base != 0 && mask != 0 {
                        let size = u64::from((!mask).wrapping_add(1));
                        if size.is_power_of_two() {
                            out[i] = Some(MemBar { base, size });
                        }
                    }
                    i += 1;
                }
                2 if i < 5 => {
                    let orig_hi = self.read_u32(off + 4);
                    let base = (u64::from(orig_hi) << 32) | u64::from(orig_lo & !0xFu32);
                    self.write_u32(off, u32::MAX);
                    self.write_u32(off + 4, u32::MAX);
                    let mask_lo = self.read_u32(off) & !0xFu32;
                    let mask_hi = self.read_u32(off + 4);
                    self.write_u32(off, orig_lo);
                    self.write_u32(off + 4, orig_hi);
                    let mask = (u64::from(mask_hi) << 32) | u64::from(mask_lo);
                    if base != 0 && mask != 0 {
                        let size = (!mask).wrapping_add(1);
                        if size.is_power_of_two() {
                            out[i] = Some(MemBar { base, size });
                        }
                    }
                    // 64 bit BAR iki yuva kaplar.
                    i += 2;
                }
                _ => {
                    i += 1;
                }
            }
        }

        self.write_u16(0x04, cmd);
        out
    }

    pub fn caps(self) -> CapIter {
        let status = self.read_u16(0x06);
        let first = if status & STATUS_CAP_LIST != 0 {
            self.read_u8(0x34) & 0xFC
        } else {
            0
        };
        CapIter { addr: self, next: first, left: 48 }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MemBar {
    pub base: u64,
    pub size: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct Cap {
    pub id: u8,
    pub offset: u8,
}

pub struct CapIter {
    addr: Addr,
    next: u8,
    left: u8,
}

impl Iterator for CapIter {
    type Item = Cap;
    fn next(&mut self) -> Option<Cap> {
        if self.next < 0x40 || self.left == 0 {
            return None;
        }
        self.left -= 1;
        let off = self.next;
        let id = self.addr.read_u8(off);
        self.next = self.addr.read_u8(off + 1) & 0xFC;
        Some(Cap { id, offset: off })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Device {
    pub addr: Addr,
    pub vendor: u16,
    pub device: u16,
    pub header_type: u8,
}

impl Device {
    /// PCI-to-PCI köprüsüyse (ikincil, alt) veri yolu aralığını döner.
    pub fn bridge_buses(self) -> Option<(u8, u8)> {
        if self.header_type != 1 {
            return None;
        }
        let sec = self.addr.read_u8(0x19);
        let sub = self.addr.read_u8(0x1A);
        (sec != 0 && sec <= sub).then_some((sec, sub))
    }
}

static DENENEN: Global<Vec<(Addr, bool)>> = Global::new(Vec::new());

/// Sürücü aygıtı açmayı denedi; `oldu` sonucudur. Donanım raporu okur.
pub fn bildir(addr: Addr, oldu: bool) {
    let v = DENENEN.get();
    match v.iter_mut().find(|(a, _)| *a == addr) {
        Some(e) => e.1 = oldu,
        None => v.push((addr, oldu)),
    }
}

/// Açma denemesinin sonucu; hiç denenmediyse `None`.
pub fn denendi(addr: Addr) -> Option<bool> {
    DENENEN.get().iter().find(|(a, _)| *a == addr).map(|e| e.1)
}

/// Bütün PCI veri yollarını, köprü arkasındakileri ve çok işlevli aygıtları tarar.
pub fn scan() -> Vec<Device> {
    let mut devs = Vec::new();
    for bus in 0..=255u8 {
        for dev in 0..32u8 {
            let a0 = Addr { bus, dev, func: 0 };
            let vendor = a0.read_u16(0x00);
            if vendor == 0xFFFF {
                continue;
            }
            let hdr0 = a0.read_u8(0x0E);
            let funcs = if hdr0 & 0x80 != 0 { 8 } else { 1 };
            for func in 0..funcs {
                let addr = Addr { bus, dev, func };
                let vendor = if func == 0 { vendor } else { addr.read_u16(0x00) };
                if vendor == 0xFFFF {
                    continue;
                }
                let device = addr.read_u16(0x02);
                let header_type = addr.read_u8(0x0E) & 0x7F;
                devs.push(Device { addr, vendor, device, header_type });
            }
        }
    }
    devs
}

/// Verilen veri yoluna giden üst PCI köprülerinde bellek erişimi ve DMA'yı açar.
pub fn enable_bridges_for(devs: &[Device], target_bus: u8) {
    if target_bus == 0 {
        return;
    }
    for &d in devs {
        if let Some((sec, sub)) = d.bridge_buses()
            && (sec..=sub).contains(&target_bus)
        {
            let cmd = d.addr.read_u16(0x04);
            d.addr.write_u16(0x04, cmd | CMD_MEM | CMD_BUS_MASTER);
        }
    }
}
