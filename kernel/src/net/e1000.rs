//! Intel e1000 / e1000e (8254x ve 82574L) sürücüsü (eski tanımlayıcılar, yoklamalı).
use super::{MAX_FRAME, MIN_FRAME, MIN_WIRE_FRAME, Nic, is_valid_mac, rd32, wait_ms, wr32};
use crate::dma::{self, DmaBuf};
use crate::pci;
use alloc::boxed::Box;
use core::sync::atomic::{Ordering, fence};

const PCI_VENDOR_INTEL: u16 = 0x8086;
const DEV_IDS: &[(u16, bool, &str)] = &[
    (0x100E, false, "e1000"),
    (0x100F, false, "e1000"),
    (0x1004, false, "e1000"),
    (0x10D3, true, "e1000e"),
    (0x10F6, true, "e1000e"),
];

const BAR_MIN_LEN: u64 = 0x6000;

const REG_CTRL: u64 = 0x0000;
const REG_STATUS: u64 = 0x0008;
const REG_EERD: u64 = 0x0014;
const REG_ICR: u64 = 0x00C0;
const REG_IMC: u64 = 0x00D8;
const REG_RCTL: u64 = 0x0100;
const REG_TCTL: u64 = 0x0400;
const REG_TIPG: u64 = 0x0410;
const REG_RDBAL: u64 = 0x2800;
const REG_RDBAH: u64 = 0x2804;
const REG_RDLEN: u64 = 0x2808;
const REG_RDH: u64 = 0x2810;
const REG_RDT: u64 = 0x2818;
const REG_TDBAL: u64 = 0x3800;
const REG_TDBAH: u64 = 0x3804;
const REG_TDLEN: u64 = 0x3808;
const REG_TDH: u64 = 0x3810;
const REG_TDT: u64 = 0x3818;
const REG_MTA: u64 = 0x5200;
const REG_RAL0: u64 = 0x5400;
const REG_RAH0: u64 = 0x5404;

const CTRL_SLU: u32 = 1 << 6;
const CTRL_RST: u32 = 1 << 26;
const STATUS_LU: u32 = 1 << 1;

const EERD_START: u32 = 1 << 0;
const EERD_DONE_8254X: u32 = 1 << 4;
const EERD_DONE_82574: u32 = 1 << 1;

const RCTL_EN: u32 = 1 << 1;
const RCTL_BAM: u32 = 1 << 15;
const RCTL_SECRC: u32 = 1 << 26;

const TCTL_EN: u32 = 1 << 1;
const TCTL_PSP: u32 = 1 << 3;
const TCTL_CT: u32 = 0x10 << 4;
const TCTL_COLD_FD: u32 = 0x40 << 12;

const RAH_AV: u32 = 1 << 31;

const RXD_STAT_DD: u8 = 1 << 0;
const RXD_STAT_EOP: u8 = 1 << 1;
const RXD_ERR_MASK: u8 = 0x97; // CE, SE, SEQ, CXE, RXE

const TXD_CMD_EOP: u8 = 1 << 0;
const TXD_CMD_IFCS: u8 = 1 << 1;
const TXD_CMD_RS: u8 = 1 << 3;
const TXD_STAT_DD: u8 = 1 << 0;

const RX_DESC: usize = 64;
const TX_DESC: usize = 64;
const BUF_SIZE: usize = 2048;
const RESET_TIMEOUT_MS: u64 = 500;
const EERD_TIMEOUT_MS: u64 = 50;

const _: () = assert!(RX_DESC.is_multiple_of(8) && TX_DESC.is_multiple_of(8));

#[repr(C)]
struct RxDesc {
    addr: u64,
    length: u16,
    checksum: u16,
    status: u8,
    errors: u8,
    special: u16,
}

#[repr(C)]
struct TxDesc {
    addr: u64,
    length: u16,
    cso: u8,
    cmd: u8,
    status: u8,
    css: u8,
    special: u16,
}

fn read_mac_ral(regs: u64) -> Option<[u8; 6]> {
    let lo = rd32(regs + REG_RAL0);
    let hi = rd32(regs + REG_RAH0);
    if lo == u32::MAX || hi == u32::MAX {
        return None;
    }
    let lb = lo.to_le_bytes();
    let hb = hi.to_le_bytes();
    let mac = [lb[0], lb[1], lb[2], lb[3], hb[0], hb[1]];
    is_valid_mac(mac).then_some(mac)
}

fn read_eeprom_word(regs: u64, addr: u32, is_e1000e: bool) -> Option<u16> {
    let (done_bit, shift) = if is_e1000e {
        (EERD_DONE_82574, 2)
    } else {
        (EERD_DONE_8254X, 8)
    };
    wr32(regs + REG_EERD, EERD_START | (addr << shift));
    let mut val = 0;
    let ok = wait_ms(EERD_TIMEOUT_MS, || {
        val = rd32(regs + REG_EERD);
        val == u32::MAX || val & done_bit != 0
    });
    if !ok || val == u32::MAX {
        None
    } else {
        Some((val >> 16) as u16)
    }
}

fn read_mac_eeprom(regs: u64, is_e1000e: bool) -> Option<[u8; 6]> {
    let w0 = read_eeprom_word(regs, 0, is_e1000e)?.to_le_bytes();
    let w1 = read_eeprom_word(regs, 1, is_e1000e)?.to_le_bytes();
    let w2 = read_eeprom_word(regs, 2, is_e1000e)?.to_le_bytes();
    let mac = [w0[0], w0[1], w1[0], w1[1], w2[0], w2[1]];
    is_valid_mac(mac).then_some(mac)
}

fn reset_device(regs: u64) -> bool {
    let ctrl = rd32(regs + REG_CTRL);
    if ctrl == u32::MAX {
        return false;
    }
    wr32(regs + REG_CTRL, ctrl | CTRL_RST);
    fence(Ordering::SeqCst);
    let mut cur = 0;
    wait_ms(RESET_TIMEOUT_MS, || {
        cur = rd32(regs + REG_CTRL);
        cur == u32::MAX || cur & CTRL_RST == 0
    }) && cur != u32::MAX
}

pub struct E1000 {
    name: &'static str,
    pci: pci::Addr,
    regs: u64,
    mac: [u8; 6],
    rx_cur: usize,
    rx_discard: bool,
    tx_cur: usize,
    dead: bool,
    stopped: bool,
    rx_ring: Option<DmaBuf>,
    tx_ring: Option<DmaBuf>,
    rx_bufs: Option<DmaBuf>,
    tx_bufs: Option<DmaBuf>,
}

/// e1000e mi ve adı; başka kartta `None`.
pub fn tanir(d: &pci::Device) -> Option<(bool, &'static str)> {
    let bizim = d.header_type == 0 && d.vendor == PCI_VENDOR_INTEL;
    DEV_IDS.iter().find(|e| bizim && e.0 == d.device).map(|e| (e.1, e.2))
}

pub fn find(devs: &[pci::Device]) -> Option<Box<dyn Nic>> {
    for &d in devs {
        let Some((is_e1000e, name)) = tanir(&d) else { continue };
        let nic = init_device(devs, d.addr, is_e1000e, name);
        pci::bildir(d.addr, nic.is_some());
        if let Some(nic) = nic {
            return Some(Box::new(nic));
        }
    }
    None
}

fn init_device(all: &[pci::Device], addr: pci::Addr, is_e1000e: bool, name: &'static str) -> Option<E1000> {
    let bar = addr.mem_bars()[0]?;
    if bar.size < BAR_MIN_LEN || dma::mmio(bar.base, BAR_MIN_LEN).is_none() {
        return None;
    }
    let regs = bar.base;

    pci::enable_bridges_for(all, addr.bus);
    addr.ensure_d0();
    addr.disable_msi();
    addr.enable_mmio();

    if rd32(regs + REG_STATUS) == u32::MAX {
        return None;
    }

    // Sıfırlama öncesi RAL/RAH yedeği (bazı kartlarda sıfırlama temizleyebilir).
    let pre_mac = read_mac_ral(regs);
    wr32(regs + REG_IMC, u32::MAX);
    if !reset_device(regs) {
        return None;
    }
    wr32(regs + REG_IMC, u32::MAX);
    let _ = rd32(regs + REG_ICR);

    let mac = read_mac_ral(regs)
        .or_else(|| read_mac_eeprom(regs, is_e1000e))
        .or(pre_mac)?;

    // Kendi MAC'imizi alıcı filtresine yaz.
    let lo = u32::from_le_bytes([mac[0], mac[1], mac[2], mac[3]]);
    let hi = u32::from_le_bytes([mac[4], mac[5], 0, 0]) | RAH_AV;
    wr32(regs + REG_RAL0, lo);
    wr32(regs + REG_RAH0, hi);

    // Çoklu yayın tablosunu temizle (multicast kapalı).
    for i in 0..128u64 {
        wr32(regs + REG_MTA + i * 4, 0);
    }

    let ctrl = rd32(regs + REG_CTRL);
    if ctrl == u32::MAX {
        return None;
    }
    wr32(regs + REG_CTRL, (ctrl | CTRL_SLU) & !CTRL_RST);

    let rx_ring = DmaBuf::new_zeroed(RX_DESC * size_of::<RxDesc>(), 4096)?;
    let tx_ring = DmaBuf::new_zeroed(TX_DESC * size_of::<TxDesc>(), 4096)?;
    let rx_bufs = DmaBuf::new_zeroed(RX_DESC * BUF_SIZE, 4096)?;
    let tx_bufs = DmaBuf::new_zeroed(TX_DESC * BUF_SIZE, 4096)?;

    unsafe {
        let rds = rx_ring.ptr as *mut RxDesc;
        for i in 0..RX_DESC {
            rds.add(i).write_volatile(RxDesc {
                addr: rx_bufs.phys() + (i * BUF_SIZE) as u64,
                length: 0,
                checksum: 0,
                status: 0,
                errors: 0,
                special: 0,
            });
        }
        let tds = tx_ring.ptr as *mut TxDesc;
        for i in 0..TX_DESC {
            tds.add(i).write_volatile(TxDesc {
                addr: 0,
                length: 0,
                cso: 0,
                cmd: 0,
                status: TXD_STAT_DD,
                css: 0,
                special: 0,
            });
        }
    }

    let rphys = rx_ring.phys();
    wr32(regs + REG_RDBAL, rphys as u32);
    wr32(regs + REG_RDBAH, (rphys >> 32) as u32);
    wr32(regs + REG_RDLEN, (RX_DESC * size_of::<RxDesc>()) as u32);
    wr32(regs + REG_RDH, 0);
    wr32(regs + REG_RDT, (RX_DESC - 1) as u32);

    let tphys = tx_ring.phys();
    wr32(regs + REG_TDBAL, tphys as u32);
    wr32(regs + REG_TDBAH, (tphys >> 32) as u32);
    wr32(regs + REG_TDLEN, (TX_DESC * size_of::<TxDesc>()) as u32);
    wr32(regs + REG_TDH, 0);
    wr32(regs + REG_TDT, 0);
    wr32(regs + REG_TIPG, if is_e1000e { 0x0060_2008 } else { 0x0060_200A });

    fence(Ordering::SeqCst);
    addr.enable_mmio_dma();

    // Promiscuous kapalı, broadcast açık, multicast kapalı, FCS soyulur.
    wr32(regs + REG_RCTL, RCTL_EN | RCTL_BAM | RCTL_SECRC);
    wr32(regs + REG_TCTL, TCTL_EN | TCTL_PSP | TCTL_CT | TCTL_COLD_FD);
    wr32(regs + REG_IMC, u32::MAX);
    let _ = rd32(regs + REG_ICR);

    Some(E1000 {
        name,
        pci: addr,
        regs,
        mac,
        rx_cur: 0,
        rx_discard: false,
        tx_cur: 0,
        dead: false,
        stopped: true,
        rx_ring: Some(rx_ring),
        tx_ring: Some(tx_ring),
        rx_bufs: Some(rx_bufs),
        tx_bufs: Some(tx_bufs),
    })
}

impl Nic for E1000 {
    fn name(&self) -> &'static str {
        self.name
    }

    fn mac(&self) -> [u8; 6] {
        self.mac
    }

    fn link(&mut self) -> bool {
        if self.dead {
            return false;
        }
        let s = rd32(self.regs + REG_STATUS);
        if s == u32::MAX {
            self.shut();
            return false;
        }
        s & STATUS_LU != 0
    }

    fn recv(&mut self, buf: &mut [u8]) -> Option<usize> {
        if self.dead {
            return None;
        }
        let rds = self.rx_ring.as_ref().unwrap().ptr as *mut RxDesc;
        let rx_bufs = self.rx_bufs.as_ref().unwrap().ptr;

        for _ in 0..RX_DESC {
            let idx = self.rx_cur;
            let desc = unsafe { rds.add(idx) };
            let status = unsafe { (&raw const (*desc).status).read_volatile() };
            if status & RXD_STAT_DD == 0 {
                return None;
            }
            fence(Ordering::Acquire);
            let len = usize::from(unsafe { (&raw const (*desc).length).read_volatile() });
            let errors = unsafe { (&raw const (*desc).errors).read_volatile() };
            if len > BUF_SIZE {
                self.shut();
                return None;
            }

            let eop = status & RXD_STAT_EOP != 0;
            let out = if self.rx_discard {
                if eop {
                    self.rx_discard = false;
                }
                None
            } else if !eop {
                self.rx_discard = true;
                None
            } else if errors & RXD_ERR_MASK == 0
                && (MIN_FRAME..=MAX_FRAME).contains(&len)
                && len <= buf.len()
            {
                unsafe {
                    core::ptr::copy_nonoverlapping(rx_bufs.add(idx * BUF_SIZE), buf.as_mut_ptr(), len);
                }
                Some(len)
            } else {
                None
            };

            unsafe {
                (&raw mut (*desc).length).write_volatile(0);
                (&raw mut (*desc).errors).write_volatile(0);
                (&raw mut (*desc).status).write_volatile(0);
            }
            fence(Ordering::Release);
            self.rx_cur = (idx + 1) % RX_DESC;
            wr32(self.regs + REG_RDT, idx as u32);
            if out.is_some() {
                return out;
            }
        }
        None
    }

    fn send(&mut self, frame: &[u8]) -> bool {
        if self.dead || !(MIN_FRAME..=MAX_FRAME).contains(&frame.len()) {
            return false;
        }
        if rd32(self.regs + REG_STATUS) == u32::MAX {
            self.shut();
            return false;
        }
        let idx = self.tx_cur;
        let next = (idx + 1) % TX_DESC;
        let tds = self.tx_ring.as_ref().unwrap().ptr as *mut TxDesc;

        // Bir sonraki yuva boş değilse TDT == TDH olmaması için bekle.
        let cur_st = unsafe { (&raw const (*tds.add(idx)).status).read_volatile() };
        let next_st = unsafe { (&raw const (*tds.add(next)).status).read_volatile() };
        if cur_st & TXD_STAT_DD == 0 || next_st & TXD_STAT_DD == 0 {
            return false;
        }

        let wire_len = frame.len().max(MIN_WIRE_FRAME);
        let tbuf = unsafe { self.tx_bufs.as_ref().unwrap().ptr.add(idx * BUF_SIZE) };
        let tphys = self.tx_bufs.as_ref().unwrap().phys() + (idx * BUF_SIZE) as u64;
        unsafe {
            core::ptr::copy_nonoverlapping(frame.as_ptr(), tbuf, frame.len());
            if wire_len > frame.len() {
                tbuf.add(frame.len()).write_bytes(0, wire_len - frame.len());
            }
            tds.add(idx).write_volatile(TxDesc {
                addr: tphys,
                length: wire_len as u16,
                cso: 0,
                cmd: TXD_CMD_EOP | TXD_CMD_IFCS | TXD_CMD_RS,
                status: 0,
                css: 0,
                special: 0,
            });
        }
        fence(Ordering::Release);
        self.tx_cur = next;
        wr32(self.regs + REG_TDT, next as u32);
        fence(Ordering::SeqCst);
        true
    }

    fn shut(&mut self) {
        if self.dead {
            return;
        }
        self.dead = true;
        wr32(self.regs + REG_IMC, u32::MAX);
        wr32(self.regs + REG_RCTL, 0);
        wr32(self.regs + REG_TCTL, 0);
        fence(Ordering::SeqCst);
        self.pci.disable_bus_master();
        self.stopped = reset_device(self.regs);
        if self.stopped {
            wr32(self.regs + REG_IMC, u32::MAX);
            let _ = rd32(self.regs + REG_ICR);
        }
    }
}

impl Drop for E1000 {
    fn drop(&mut self) {
        self.shut();
        if !self.stopped {
            if let Some(b) = self.rx_ring.take() {
                b.leak();
            }
            if let Some(b) = self.tx_ring.take() {
                b.leak();
            }
            if let Some(b) = self.rx_bufs.take() {
                b.leak();
            }
            if let Some(b) = self.tx_bufs.take() {
                b.leak();
            }
        }
    }
}
