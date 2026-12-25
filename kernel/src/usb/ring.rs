//! xHCI komut, aktarım ve olay halkaları (döngü bitleri, Link TRB, 64 KB sınır kuralları).

use super::regs::*;
use crate::dma::DmaBuf;
use core::sync::atomic::{Ordering, fence};

pub const TX_RING_LEN: usize = 256;
pub const EVT_RING_LEN: usize = 256;

#[repr(C, align(16))]
#[derive(Debug, Clone, Copy, Default)]
pub struct Trb {
    pub param: u64,
    pub status: u32,
    pub ctrl: u32,
}

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct ErstEntry {
    base: u64,
    size: u32,
    rsvd: u32,
}

/// Komut ya da uç nokta aktarım halkası (tek 4 KiB sayfa -> 64 KB sınırını asla aşmaz).
pub struct TxRing {
    buf: DmaBuf,
    enq: usize,
    cycle: bool,
}

impl TxRing {
    pub fn new(ac64: bool) -> Option<Self> {
        let buf = DmaBuf::new_zeroed(4096, 4096)?;
        if !ac64 && buf.phys() >= (1u64 << 32) {
            return None;
        }
        let ring = Self { buf, enq: 0, cycle: true };
        // Son yuva baştan Link TRB olarak hazırlanır.
        let link_ptr = ring.trb_ptr(TX_RING_LEN - 1);
        unsafe {
            (*link_ptr).param = ring.buf.phys();
            (*link_ptr).status = 0;
            (*link_ptr).ctrl = (TRB_LINK << 10) | TRB_TC;
        }
        fence(Ordering::Release);
        Some(ring)
    }

    #[inline]
    pub fn phys(&self) -> u64 {
        self.buf.phys()
    }

    /// `Set TR Dequeue Pointer` için güncel yazma konumu + döngü biti (DCS).
    #[inline]
    pub fn deq_ptr_with_cycle(&self) -> u64 {
        (self.buf.phys() + (self.enq as u64) * 16) | u64::from(self.cycle)
    }

    #[inline]
    fn trb_ptr(&self, idx: usize) -> *mut Trb {
        unsafe { (self.buf.ptr as *mut Trb).add(idx) }
    }

    /// Tek bir TRB yazar ve fiziksel adresini döner. `ctrl` içindeki bit 0 (döngü biti)
    /// otomatik olarak ayarlanır.
    pub fn push(&mut self, param: u64, status: u32, ctrl: u32) -> u64 {
        let idx = self.enq;
        let ptr = self.trb_ptr(idx);
        let phys = self.buf.phys() + (idx as u64) * 16;
        let c = u32::from(self.cycle);
        unsafe {
            core::ptr::write_volatile(&raw mut (*ptr).param, param);
            core::ptr::write_volatile(&raw mut (*ptr).status, status);
            fence(Ordering::Release);
            core::ptr::write_volatile(&raw mut (*ptr).ctrl, (ctrl & !1) | c);
        }

        self.enq += 1;
        if self.enq == TX_RING_LEN - 1 {
            // Link TRB'yi güncel döngü bitiyle etkinleştir, başa sar ve döngüyü çevir.
            let link = self.trb_ptr(TX_RING_LEN - 1);
            unsafe {
                core::ptr::write_volatile(&raw mut (*link).param, self.buf.phys());
                core::ptr::write_volatile(&raw mut (*link).status, 0);
                fence(Ordering::Release);
                core::ptr::write_volatile(&raw mut (*link).ctrl, (TRB_LINK << 10) | TRB_TC | c);
            }
            self.enq = 0;
            self.cycle = !self.cycle;
        }
        phys
    }

    /// Veriyi 64 KB fiziksel sınırlarını aşmadan zincirli Normal TRB'ler hâlinde ekler.
    /// Son TRB'nin fiziksel adresini döner.
    pub fn push_normal_chain(&mut self, phys: u64, len: usize, max_pkt: u16, is_in: bool) -> u64 {
        let isp = if is_in { TRB_ISP } else { 0 };
        if len == 0 {
            return self.push(phys, 0, (TRB_NORMAL << 10) | TRB_IOC | isp);
        }
        let mps = usize::from(max_pkt.max(1));
        let total_pkts = len.div_ceil(mps);
        let mut cur = phys;
        let mut rem = len;
        let mut sent = 0usize;
        let mut last_trb = 0u64;
        while rem > 0 {
            let to_boundary = (0x1_0000 - (cur & 0xFFFF)) as usize;
            let chunk = rem.min(to_boundary).min(0x1_0000);
            rem -= chunk;
            sent += chunk;
            let is_last = rem == 0;
            let td_size = if is_last {
                0u32
            } else {
                total_pkts.saturating_sub(sent / mps).min(31) as u32
            };
            let status = (chunk as u32) | (td_size << 17);
            let flags = if is_last {
                (TRB_NORMAL << 10) | TRB_IOC | isp
            } else {
                (TRB_NORMAL << 10) | TRB_CH | isp
            };
            last_trb = self.push(cur, status, flags);
            cur += chunk as u64;
        }
        last_trb
    }

    pub fn leak(self) {
        self.buf.leak();
    }
}

/// Denetleyicinin Interrupter 0 olay halkası ve ERST tablosu.
pub struct EvtRing {
    ring: DmaBuf,
    erst: DmaBuf,
    deq: usize,
    ccs: bool,
    ir0: u64,
}

impl EvtRing {
    pub fn new(ir0: u64, ac64: bool) -> Option<Self> {
        let ring = DmaBuf::new_zeroed(EVT_RING_LEN * 16, 4096)?;
        let erst = DmaBuf::new_zeroed(64, 64)?;
        if !ac64 && (ring.phys() >= (1u64 << 32) || erst.phys() >= (1u64 << 32)) {
            return None;
        }
        unsafe {
            (erst.ptr as *mut ErstEntry).write_volatile(ErstEntry {
                base: ring.phys(),
                size: EVT_RING_LEN as u32,
                rsvd: 0,
            });
        }
        fence(Ordering::Release);

        // xHCI 1.2 §4.9.4: ERSTSZ -> ERDP -> ERSTBA; bazı yongalar için ERDP sonra da yazılır.
        mmio_w32(ir0 + IR_ERSTSZ, 1);
        mmio_w64(ir0 + IR_ERDP, ring.phys() | ERDP_EHB);
        mmio_w64(ir0 + IR_ERSTBA, erst.phys());
        mmio_w64(ir0 + IR_ERDP, ring.phys() | ERDP_EHB);
        mmio_w32(ir0 + IR_IMOD, 0);
        // Kesme üretimini kapalı tut (yoklama kullanıyoruz), bekleyen IP'yi temizle.
        mmio_w32(ir0 + IR_IMAN, IMAN_IP);

        Some(Self { ring, erst, deq: 0, ccs: true, ir0 })
    }

    /// Sıradaki hazır olay TRB'sini okur; yoksa `None`.
    pub fn pop(&mut self) -> Option<Trb> {
        let ptr = unsafe { (self.ring.ptr as *const Trb).add(self.deq) };
        let ctrl = unsafe { core::ptr::read_volatile(&raw const (*ptr).ctrl) };
        if (ctrl & 1) != u32::from(self.ccs) {
            return None;
        }
        fence(Ordering::Acquire);
        let param = unsafe { core::ptr::read_volatile(&raw const (*ptr).param) };
        let status = unsafe { core::ptr::read_volatile(&raw const (*ptr).status) };

        self.deq += 1;
        if self.deq == EVT_RING_LEN {
            self.deq = 0;
            self.ccs = !self.ccs;
        }
        Some(Trb { param, status, ctrl })
    }

    /// Güncel okuma işaretçisini (ERDP) donanıma bildirir ve EHB'yi temizler.
    pub fn advance_erdp(&self) {
        let addr = self.ring.phys() + (self.deq as u64) * 16;
        mmio_w64(self.ir0 + IR_ERDP, addr | ERDP_EHB);
        mmio_w32(self.ir0 + IR_IMAN, IMAN_IP);
    }

    pub fn leak(self) {
        self.ring.leak();
        self.erst.leak();
    }
}
