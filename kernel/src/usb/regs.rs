//! xHCI 1.2 yazmaç sabitleri, TRB türleri, MMIO erişimi ve zaman aşımı.

use crate::arch;
use core::sync::atomic::{Ordering, fence};

// ------------------------------------------------------------ Capability

pub const CAP_CAPLENGTH: u64 = 0x00;
pub const CAP_HCIVERSION: u64 = 0x02;
pub const CAP_HCSPARAMS1: u64 = 0x04;
pub const CAP_HCSPARAMS2: u64 = 0x08;
pub const CAP_HCCPARAMS1: u64 = 0x10;
pub const CAP_DBOFF: u64 = 0x14;
pub const CAP_RTSOFF: u64 = 0x18;

// Extended Capabilities
pub const XECP_ID_LEGACY: u8 = 1;
pub const XECP_ID_PROTOCOL: u8 = 2;

pub const LEG_BIOS_OWNED: u32 = 1 << 16;
pub const LEG_OS_OWNED: u32 = 1 << 24;
/// USBLEGCTLSTS: RsvdP bitlerini koru (0x1FEE), SMI enable bitlerini sıfırla, RW1C durumlarını (31:29) temizle.
pub const LEG_CTLSTS_PRESERVE: u32 = 0x0000_1FEE;
pub const LEG_CTLSTS_RW1C: u32 = 0xE000_0000;

// ------------------------------------------------------------ Operational

pub const OP_USBCMD: u64 = 0x00;
pub const OP_USBSTS: u64 = 0x04;
pub const OP_PAGESIZE: u64 = 0x08;
pub const OP_DNCTRL: u64 = 0x14;
pub const OP_CRCR: u64 = 0x18;
pub const OP_DCBAAP: u64 = 0x30;
pub const OP_CONFIG: u64 = 0x38;
pub const OP_PORTSC_BASE: u64 = 0x400;
pub const OP_PORT_STRIDE: u64 = 0x10;

pub const CMD_RS: u32 = 1 << 0;
pub const CMD_HCRST: u32 = 1 << 1;
pub const CMD_INTE: u32 = 1 << 2;
pub const CMD_HSEE: u32 = 1 << 3;

pub const STS_HCH: u32 = 1 << 0;
pub const STS_HSE: u32 = 1 << 2;
pub const STS_EINT: u32 = 1 << 3;
pub const STS_PCD: u32 = 1 << 4;
pub const STS_CNR: u32 = 1 << 11;

pub const PORTSC_CCS: u32 = 1 << 0;
pub const PORTSC_PED: u32 = 1 << 1;
pub const PORTSC_PR: u32 = 1 << 4;
pub const PORTSC_PLS_SHIFT: u32 = 5;
pub const PORTSC_PLS_MASK: u32 = 0xF << 5;
pub const PORTSC_PP: u32 = 1 << 9;
pub const PORTSC_SPEED_SHIFT: u32 = 10;
pub const PORTSC_SPEED_MASK: u32 = 0xF << 10;
pub const PORTSC_CSC: u32 = 1 << 17;
pub const PORTSC_PEC: u32 = 1 << 18;
pub const PORTSC_WRC: u32 = 1 << 19;
pub const PORTSC_OCC: u32 = 1 << 20;
pub const PORTSC_PRC: u32 = 1 << 21;
pub const PORTSC_PLC: u32 = 1 << 22;
pub const PORTSC_CEC: u32 = 1 << 23;
pub const PORTSC_WPR: u32 = 1 << 31;
pub const PORTSC_CHANGE_BITS: u32 =
    PORTSC_CSC | PORTSC_PEC | PORTSC_WRC | PORTSC_OCC | PORTSC_PRC | PORTSC_PLC | PORTSC_CEC;
/// PORTSC yazarken korunması gereken bitler (PP ve PIC); PED ve RW1C bitleri yazılmaz.
pub const PORTSC_PRESERVE: u32 = PORTSC_PP | (3 << 14);

pub const PLS_INACTIVE: u32 = 6;
pub const PLS_COMPLIANCE: u32 = 10;

// ------------------------------------------------------------ Runtime (IR0)

pub const IR0_OFFSET: u64 = 0x20;
pub const IR_IMAN: u64 = 0x00;
pub const IR_IMOD: u64 = 0x04;
pub const IR_ERSTSZ: u64 = 0x08;
pub const IR_ERSTBA: u64 = 0x10;
pub const IR_ERDP: u64 = 0x18;

pub const IMAN_IP: u32 = 1 << 0;
pub const ERDP_EHB: u64 = 1 << 3;

// ------------------------------------------------------------ Hızlar

pub const SPEED_FULL: u8 = 1;
pub const SPEED_LOW: u8 = 2;
pub const SPEED_HIGH: u8 = 3;
pub const SPEED_SUPER: u8 = 4;
pub const SPEED_SUPER_PLUS: u8 = 5;

// ------------------------------------------------------------ TRB türleri ve bayrakları

pub const TRB_NORMAL: u32 = 1;
pub const TRB_SETUP: u32 = 2;
pub const TRB_DATA: u32 = 3;
pub const TRB_STATUS: u32 = 4;
pub const TRB_LINK: u32 = 6;

pub const TRB_CMD_ENABLE_SLOT: u32 = 9;
pub const TRB_CMD_DISABLE_SLOT: u32 = 10;
pub const TRB_CMD_ADDRESS_DEV: u32 = 11;
pub const TRB_CMD_CONFIG_EP: u32 = 12;
pub const TRB_CMD_EVAL_CTX: u32 = 13;
pub const TRB_CMD_RESET_EP: u32 = 14;
pub const TRB_CMD_STOP_EP: u32 = 15;
pub const TRB_CMD_SET_TR_DEQ: u32 = 16;
pub const TRB_CMD_NOOP: u32 = 23;

pub const TRB_EVT_TRANSFER: u32 = 32;
pub const TRB_EVT_CMD_COMPLETE: u32 = 33;
pub const TRB_EVT_PORT_CHANGE: u32 = 34;

pub const TRB_TC: u32 = 1 << 1;
pub const TRB_ISP: u32 = 1 << 2;
pub const TRB_CH: u32 = 1 << 4;
pub const TRB_IOC: u32 = 1 << 5;
pub const TRB_IDT: u32 = 1 << 6;
pub const TRB_BSR: u32 = 1 << 9;
pub const TRB_DIR_IN: u32 = 1 << 16;

// Uç nokta bağlamı türleri (xHCI 1.2 Tablo 6-9)
pub const EP_TYPE_BULK_OUT: u8 = 2;
pub const EP_TYPE_INTR_OUT: u8 = 3;
pub const EP_TYPE_CTRL: u8 = 4;
pub const EP_TYPE_BULK_IN: u8 = 6;
pub const EP_TYPE_INTR_IN: u8 = 7;

// Tamamlanma kodları
pub const CC_SUCCESS: u8 = 1;
pub const CC_STALL: u8 = 6;
pub const CC_SHORT_PACKET: u8 = 13;
pub const CC_STOPPED: u8 = 26;
pub const CC_STOPPED_LEN_INVALID: u8 = 27;
pub const CC_STOPPED_SHORT: u8 = 28;

// ------------------------------------------------------------ MMIO

#[inline]
pub fn mmio_r8(addr: u64) -> u8 {
    unsafe { (addr as *const u8).read_volatile() }
}
#[inline]
pub fn mmio_r16(addr: u64) -> u16 {
    unsafe { (addr as *const u16).read_volatile() }
}
#[inline]
pub fn mmio_r32(addr: u64) -> u32 {
    unsafe { (addr as *const u32).read_volatile() }
}
#[inline]
pub fn mmio_w32(addr: u64, v: u32) {
    unsafe { (addr as *mut u32).write_volatile(v) }
}
/// 64 bit MMIO yazmayı desteklemeyen PCI köprüleri için alt, ardından üst 32 bit yazılır.
#[inline]
pub fn mmio_w64(addr: u64, v: u64) {
    mmio_w32(addr, v as u32);
    fence(Ordering::Release);
    mmio_w32(addr + 4, (v >> 32) as u32);
}

// ------------------------------------------------------------ Zaman aşımı

/// Kesmeler kapalıyken de çalışan zaman aşımı sayacı (`ticks` + `tsc` + döngü sınırı).
pub struct Timeout {
    t0: u64,
    c0: u64,
    ms: u64,
    iters: u64,
}

impl Timeout {
    pub fn new(ms: u64) -> Self {
        Self { t0: arch::ticks(), c0: arch::tsc(), ms, iters: 0 }
    }

    pub fn expired(&mut self) -> bool {
        self.iters = self.iters.wrapping_add(1);
        if self.ms == 0 {
            return true;
        }
        if arch::ticks().wrapping_sub(self.t0) >= self.ms {
            return true;
        }
        let dc = arch::tsc().wrapping_sub(self.c0);
        if arch::tsc_us(dc) >= self.ms.saturating_mul(1000) {
            return true;
        }
        dc == 0 && self.iters >= 50_000_000
    }
}

/// Kısa bekleme (en çok `ms` milisaniye); `init()` içinde kullanılır.
pub fn wait_ms(ms: u64) {
    let mut to = Timeout::new(ms);
    while !to.expired() {
        core::hint::spin_loop();
    }
}
