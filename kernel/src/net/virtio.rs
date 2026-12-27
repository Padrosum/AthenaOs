//! virtio-net sürücüsü (virtio 1.x, PCI modern yetenekler, yoklamalı).
use super::{MAX_FRAME, MIN_FRAME, MIN_WIRE_FRAME, Nic, is_valid_mac, rd8, rd16, rd32, wait_ms, wr8, wr16, wr32, wr64_split};
use crate::dma::{self, DmaBuf};
use crate::pci;
use alloc::boxed::Box;
use core::mem::size_of;
use core::sync::atomic::{Ordering, fence};

const PCI_VENDOR_VIRTIO: u16 = 0x1AF4;
const PCI_DEV_NET_TRANS: u16 = 0x1000;
const PCI_DEV_NET_MODERN: u16 = 0x1041;
const PCI_CAP_VNDR: u8 = 0x09;

const CAP_COMMON_CFG: u8 = 1;
const CAP_NOTIFY_CFG: u8 = 2;
const CAP_DEVICE_CFG: u8 = 4;

const COMMON_DEV_FEAT_SEL: u64 = 0x00;
const COMMON_DEV_FEAT: u64 = 0x04;
const COMMON_DRV_FEAT_SEL: u64 = 0x08;
const COMMON_DRV_FEAT: u64 = 0x0C;
const COMMON_MSIX_CONFIG: u64 = 0x10;
const COMMON_NUM_QUEUES: u64 = 0x12;
const COMMON_STATUS: u64 = 0x14;
const COMMON_CFG_GEN: u64 = 0x15;
const COMMON_Q_SELECT: u64 = 0x16;
const COMMON_Q_SIZE: u64 = 0x18;
const COMMON_Q_MSIX_VEC: u64 = 0x1A;
const COMMON_Q_ENABLE: u64 = 0x1C;
const COMMON_Q_NOTIFY_OFF: u64 = 0x1E;
const COMMON_Q_DESC: u64 = 0x20;
const COMMON_Q_AVAIL: u64 = 0x28;
const COMMON_Q_USED: u64 = 0x30;
const COMMON_MIN_LEN: u64 = 0x38;

const STATUS_ACK: u8 = 1;
const STATUS_DRIVER: u8 = 2;
const STATUS_DRIVER_OK: u8 = 4;
const STATUS_FEATURES_OK: u8 = 8;
const STATUS_NEEDS_RESET: u8 = 0x40;
const STATUS_FAILED: u8 = 0x80;

const VIRTIO_NET_F_MAC: u32 = 1 << 5;
const VIRTIO_NET_F_STATUS: u32 = 1 << 16;
const VIRTIO_F_VERSION_1_HI: u32 = 1 << 0;

const VIRTIO_NET_S_LINK_UP: u16 = 1;

const MSI_NO_VECTOR: u16 = 0xFFFF;
const VIRTQ_DESC_F_WRITE: u16 = 2;
const VIRTQ_AVAIL_F_NO_INTERRUPT: u16 = 1;

const Q_RX: u16 = 0;
const Q_TX: u16 = 1;

// Tek 4 KiB sayfa içinde desc(<=1024) + avail(<=134) + used(<=518) ayrı bölgelerde.
const MAX_QSIZE: u16 = 64;
const QUEUE_PAGE_SIZE: usize = 4096;
const AVAIL_OFF: usize = 1024;
const USED_OFF: usize = 2048;

const HDR_SIZE: usize = size_of::<VirtioNetHdr>();
const SLOT_SIZE: usize = 2048;
const RESET_TIMEOUT_MS: u64 = 500;

const _: () = assert!(HDR_SIZE == 12);
const _: () = assert!(HDR_SIZE + MAX_FRAME <= SLOT_SIZE);

#[repr(C)]
struct VirtqDesc {
    addr: u64,
    len: u32,
    flags: u16,
    next: u16,
}

#[repr(C)]
struct VirtqUsedElem {
    id: u32,
    len: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VirtioNetHdr {
    flags: u8,
    gso_type: u8,
    hdr_len: u16,
    gso_size: u16,
    csum_start: u16,
    csum_offset: u16,
    num_buffers: u16,
}

struct Caps {
    common: u64,
    notify: u64,
    notify_len: u64,
    notify_mult: u64,
    device: u64,
    device_len: u64,
}

fn parse_caps(addr: pci::Addr, bars: &[Option<pci::MemBar>; 6]) -> Option<Caps> {
    let mut common = None;
    let mut notify = None;
    let mut device = None;

    for cap in addr.caps() {
        if cap.id != PCI_CAP_VNDR {
            continue;
        }
        let cap_len = addr.read_u8(cap.offset + 2);
        if cap_len < 16 {
            continue;
        }
        let cfg_type = addr.read_u8(cap.offset + 3);
        let bar_idx = usize::from(addr.read_u8(cap.offset + 4));
        let Some(bar) = bars.get(bar_idx).copied().flatten() else {
            continue;
        };
        let off = u64::from(addr.read_u32(cap.offset + 8));
        let len = u64::from(addr.read_u32(cap.offset + 12));
        if off.checked_add(len).is_none_or(|end| end > bar.size) {
            continue;
        }
        let Some(mmio) = bar.base.checked_add(off) else {
            continue;
        };

        match cfg_type {
            CAP_COMMON_CFG
                if common.is_none()
                    && len >= COMMON_MIN_LEN
                    && mmio.is_multiple_of(4)
                    && dma::mmio(mmio, COMMON_MIN_LEN).is_some() =>
            {
                common = Some(mmio);
            }
            CAP_NOTIFY_CFG
                if notify.is_none()
                    && cap_len >= 20
                    && len >= 2
                    && mmio.is_multiple_of(2)
                    && dma::mmio(mmio, len).is_some() =>
            {
                let mult = u64::from(addr.read_u32(cap.offset + 16));
                notify = Some((mmio, len, mult));
            }
            CAP_DEVICE_CFG
                if device.is_none()
                    && len >= 6
                    && mmio.is_multiple_of(2)
                    && dma::mmio(mmio, len.min(8)).is_some() =>
            {
                device = Some((mmio, len));
            }
            _ => {}
        }
    }

    let (notify, notify_len, notify_mult) = notify?;
    let (device, device_len) = device?;
    Some(Caps { common: common?, notify, notify_len, notify_mult, device, device_len })
}

fn reset_device(common: u64) -> bool {
    wr8(common + COMMON_STATUS, 0);
    fence(Ordering::SeqCst);
    wait_ms(RESET_TIMEOUT_MS, || rd8(common + COMMON_STATUS) == 0)
}

fn read_mac(common: u64, device: u64) -> Option<[u8; 6]> {
    for _ in 0..100 {
        let g1 = rd8(common + COMMON_CFG_GEN);
        fence(Ordering::Acquire);
        let mut mac = [0u8; 6];
        for (i, b) in mac.iter_mut().enumerate() {
            *b = rd8(device + i as u64);
        }
        fence(Ordering::Acquire);
        let g2 = rd8(common + COMMON_CFG_GEN);
        if g1 == g2 {
            return is_valid_mac(mac).then_some(mac);
        }
    }
    None
}

struct Queue {
    index: u16,
    qsize: u16,
    notify_addr: u64,
    avail_idx: u16,
    last_used: u16,
    in_flight: u64,
    mem: Option<DmaBuf>,
    bufs: Option<DmaBuf>,
}

impl Queue {
    fn setup(caps: &Caps, index: u16) -> Option<Self> {
        wr16(caps.common + COMMON_Q_SELECT, index);
        let max_q = rd16(caps.common + COMMON_Q_SIZE);
        if max_q < 4 || max_q == 0xFFFF {
            return None;
        }
        let qsize = (1u16 << (15 - max_q.leading_zeros())).min(MAX_QSIZE);

        let q_notify_off = u64::from(rd16(caps.common + COMMON_Q_NOTIFY_OFF));
        let notify_rel = q_notify_off.checked_mul(caps.notify_mult)?;
        if notify_rel.checked_add(2).is_none_or(|end| end > caps.notify_len) {
            return None;
        }
        let notify_addr = caps.notify.checked_add(notify_rel)?;
        if !notify_addr.is_multiple_of(2) {
            return None;
        }

        let mem = DmaBuf::new_zeroed(QUEUE_PAGE_SIZE, 4096)?;
        let bufs = DmaBuf::new_zeroed(usize::from(qsize) * SLOT_SIZE, 4096)?;

        // Kesmeleri baştan kapat.
        wr16(mem.phys() + AVAIL_OFF as u64, VIRTQ_AVAIL_F_NO_INTERRUPT);
        fence(Ordering::Release);

        wr16(caps.common + COMMON_Q_SIZE, qsize);
        wr16(caps.common + COMMON_Q_MSIX_VEC, MSI_NO_VECTOR);
        wr64_split(caps.common + COMMON_Q_DESC, mem.phys());
        wr64_split(caps.common + COMMON_Q_AVAIL, mem.phys() + AVAIL_OFF as u64);
        wr64_split(caps.common + COMMON_Q_USED, mem.phys() + USED_OFF as u64);
        wr16(caps.common + COMMON_Q_ENABLE, 1);

        Some(Self {
            index,
            qsize,
            notify_addr,
            avail_idx: 0,
            last_used: 0,
            in_flight: 0,
            mem: Some(mem),
            bufs: Some(bufs),
        })
    }

    fn slot_ptr(&self, id: u16) -> *mut u8 {
        debug_assert!(id < self.qsize);
        unsafe { self.bufs.as_ref().unwrap().ptr.add(usize::from(id) * SLOT_SIZE) }
    }

    fn slot_phys(&self, id: u16) -> u64 {
        debug_assert!(id < self.qsize);
        self.bufs.as_ref().unwrap().phys() + (usize::from(id) * SLOT_SIZE) as u64
    }

    fn write_desc(&self, id: u16, len: u32, flags: u16) {
        let descs = self.mem.as_ref().unwrap().ptr as *mut VirtqDesc;
        unsafe {
            descs.add(usize::from(id)).write_volatile(VirtqDesc {
                addr: self.slot_phys(id),
                len,
                flags,
                next: 0,
            });
        }
    }

    fn push_avail(&mut self, id: u16) -> bool {
        if id >= self.qsize || self.in_flight & (1u64 << id) != 0 {
            return false;
        }
        let avail = unsafe { self.mem.as_ref().unwrap().ptr.add(AVAIL_OFF) as *mut u16 };
        let slot = usize::from(self.avail_idx % self.qsize);
        unsafe { avail.add(2 + slot).write_volatile(id) };
        self.in_flight |= 1u64 << id;
        fence(Ordering::Release);
        self.avail_idx = self.avail_idx.wrapping_add(1);
        unsafe { avail.add(1).write_volatile(self.avail_idx) };
        true
    }

    fn notify(&self) {
        fence(Ordering::SeqCst);
        wr16(self.notify_addr, self.index);
    }

    /// Tamamlanan bir girdiyi `(id, len)` olarak alır; aygıt tutarsızsa `Err(())`.
    fn pop_used(&mut self) -> Result<Option<(u16, u32)>, ()> {
        let qptr = self.mem.as_ref().unwrap().ptr;
        let used_idx_ptr = unsafe { (qptr.add(USED_OFF) as *const u16).add(1) };
        let cur = unsafe { used_idx_ptr.read_volatile() };
        if cur == self.last_used {
            return Ok(None);
        }
        let pending = cur.wrapping_sub(self.last_used);
        if pending > self.qsize {
            return Err(());
        }
        fence(Ordering::Acquire);
        let used_ring = unsafe { qptr.add(USED_OFF + 4) as *const VirtqUsedElem };
        let slot = usize::from(self.last_used % self.qsize);
        let elem = unsafe { used_ring.add(slot).read_volatile() };
        self.last_used = self.last_used.wrapping_add(1);
        if elem.id >= u32::from(self.qsize) {
            return Err(());
        }
        let id = elem.id as u16;
        if self.in_flight & (1u64 << id) == 0 {
            return Err(());
        }
        self.in_flight &= !(1u64 << id);
        Ok(Some((id, elem.len)))
    }

    fn leak(mut self) {
        if let Some(m) = self.mem.take() {
            m.leak();
        }
        if let Some(b) = self.bufs.take() {
            b.leak();
        }
    }
}

pub struct VirtioNet {
    pci: pci::Addr,
    common: u64,
    device: u64,
    mac: [u8; 6],
    has_status: bool,
    dead: bool,
    reset_ok: bool,
    rx: Option<Queue>,
    tx: Option<Queue>,
    tx_free: [u16; MAX_QSIZE as usize],
    tx_free_len: usize,
}

pub fn tanir(d: &pci::Device) -> bool {
    d.header_type == 0 && d.vendor == PCI_VENDOR_VIRTIO && matches!(d.device, PCI_DEV_NET_TRANS | PCI_DEV_NET_MODERN)
}

pub fn find(devs: &[pci::Device]) -> Option<Box<dyn Nic>> {
    for &d in devs {
        if !tanir(&d) {
            continue;
        }
        let nic = init_device(devs, d.addr);
        pci::bildir(d.addr, nic.is_some());
        if let Some(nic) = nic {
            return Some(Box::new(nic));
        }
    }
    None
}

fn init_device(all: &[pci::Device], addr: pci::Addr) -> Option<VirtioNet> {
    let bars = addr.mem_bars();
    let caps = parse_caps(addr, &bars)?;

    pci::enable_bridges_for(all, addr.bus);
    addr.ensure_d0();
    addr.disable_msi();
    addr.enable_mmio_dma();

    let abort = |addr: pci::Addr, common: u64| {
        addr.disable_bus_master();
        let _ = reset_device(common);
    };

    if !reset_device(caps.common) {
        addr.disable_bus_master();
        return None;
    }

    wr8(caps.common + COMMON_STATUS, STATUS_ACK);
    wr8(caps.common + COMMON_STATUS, STATUS_ACK | STATUS_DRIVER);

    wr32(caps.common + COMMON_DEV_FEAT_SEL, 0);
    let feat_lo = rd32(caps.common + COMMON_DEV_FEAT);
    wr32(caps.common + COMMON_DEV_FEAT_SEL, 1);
    let feat_hi = rd32(caps.common + COMMON_DEV_FEAT);

    // Yalnız VERSION_1, MAC ve (varsa) STATUS; offload, mergeable, MQ yok.
    if feat_hi & VIRTIO_F_VERSION_1_HI == 0 || feat_lo & VIRTIO_NET_F_MAC == 0 {
        abort(addr, caps.common);
        return None;
    }
    let has_status = feat_lo & VIRTIO_NET_F_STATUS != 0 && caps.device_len >= 8;
    let drv_lo = VIRTIO_NET_F_MAC | if has_status { VIRTIO_NET_F_STATUS } else { 0 };

    wr32(caps.common + COMMON_DRV_FEAT_SEL, 0);
    wr32(caps.common + COMMON_DRV_FEAT, drv_lo);
    wr32(caps.common + COMMON_DRV_FEAT_SEL, 1);
    wr32(caps.common + COMMON_DRV_FEAT, VIRTIO_F_VERSION_1_HI);

    wr8(caps.common + COMMON_STATUS, STATUS_ACK | STATUS_DRIVER | STATUS_FEATURES_OK);
    if rd8(caps.common + COMMON_STATUS) & STATUS_FEATURES_OK == 0 {
        abort(addr, caps.common);
        return None;
    }

    wr16(caps.common + COMMON_MSIX_CONFIG, MSI_NO_VECTOR);
    let num_q = rd16(caps.common + COMMON_NUM_QUEUES);
    if num_q < 2 || num_q == 0xFFFF {
        abort(addr, caps.common);
        return None;
    }

    let Some(mac) = read_mac(caps.common, caps.device) else {
        abort(addr, caps.common);
        return None;
    };

    let Some(mut rx) = Queue::setup(&caps, Q_RX) else {
        abort(addr, caps.common);
        return None;
    };
    let Some(tx) = Queue::setup(&caps, Q_TX) else {
        abort(addr, caps.common);
        return None;
    };

    // Bütün RX yuvalarını DRIVER_OK öncesinde hazırla.
    for id in 0..rx.qsize {
        rx.write_desc(id, SLOT_SIZE as u32, VIRTQ_DESC_F_WRITE);
        rx.push_avail(id);
    }

    let mut tx_free = [0u16; MAX_QSIZE as usize];
    for i in 0..usize::from(tx.qsize) {
        tx_free[i] = i as u16;
    }
    let tx_free_len = usize::from(tx.qsize);

    fence(Ordering::SeqCst);
    wr8(
        caps.common + COMMON_STATUS,
        STATUS_ACK | STATUS_DRIVER | STATUS_FEATURES_OK | STATUS_DRIVER_OK,
    );
    rx.notify();

    Some(VirtioNet {
        pci: addr,
        common: caps.common,
        device: caps.device,
        mac,
        has_status,
        dead: false,
        reset_ok: true,
        rx: Some(rx),
        tx: Some(tx),
        tx_free,
        tx_free_len,
    })
}

impl VirtioNet {
    fn status_ok(&self) -> bool {
        let s = rd8(self.common + COMMON_STATUS);
        s != 0xFF && s & (STATUS_FAILED | STATUS_NEEDS_RESET) == 0
    }

    fn reclaim_tx(&mut self) -> bool {
        let tx = self.tx.as_mut().unwrap();
        for _ in 0..tx.qsize {
            match tx.pop_used() {
                Ok(Some((id, _))) => {
                    if self.tx_free_len >= usize::from(tx.qsize) {
                        return false;
                    }
                    self.tx_free[self.tx_free_len] = id;
                    self.tx_free_len += 1;
                }
                Ok(None) => return true,
                Err(()) => return false,
            }
        }
        true
    }
}

impl Nic for VirtioNet {
    fn name(&self) -> &'static str {
        "virtio-net"
    }

    fn mac(&self) -> [u8; 6] {
        self.mac
    }

    fn link(&mut self) -> bool {
        if self.dead {
            return false;
        }
        if !self.status_ok() {
            self.shut();
            return false;
        }
        if !self.has_status {
            return true;
        }
        rd16(self.device + 6) & VIRTIO_NET_S_LINK_UP != 0
    }

    fn recv(&mut self, buf: &mut [u8]) -> Option<usize> {
        if self.dead {
            return None;
        }
        let max_iter = self.rx.as_ref().unwrap().qsize;
        for _ in 0..max_iter {
            let (id, raw_len) = match self.rx.as_mut().unwrap().pop_used() {
                Ok(Some(v)) => v,
                Ok(None) => return None,
                Err(()) => {
                    self.shut();
                    return None;
                }
            };
            if !self.status_ok() {
                self.shut();
                return None;
            }
            let len = raw_len as usize;
            if !(HDR_SIZE..=SLOT_SIZE).contains(&len) {
                self.shut();
                return None;
            }
            let rx = self.rx.as_mut().unwrap();
            let ptr = rx.slot_ptr(id);
            let hdr = unsafe { (ptr as *const VirtioNetHdr).read_volatile() };
            if hdr.num_buffers > 1 {
                self.shut();
                return None;
            }
            let frame_len = len - HDR_SIZE;
            let copy_len = if (MIN_FRAME..=MAX_FRAME).contains(&frame_len) && frame_len <= buf.len() {
                unsafe { core::ptr::copy_nonoverlapping(ptr.add(HDR_SIZE), buf.as_mut_ptr(), frame_len) };
                Some(frame_len)
            } else {
                None
            };
            // Yuvayı geri ver.
            rx.write_desc(id, SLOT_SIZE as u32, VIRTQ_DESC_F_WRITE);
            if !rx.push_avail(id) {
                self.shut();
                return None;
            }
            rx.notify();
            if copy_len.is_some() {
                return copy_len;
            }
        }
        None
    }

    fn send(&mut self, frame: &[u8]) -> bool {
        if self.dead || !(MIN_FRAME..=MAX_FRAME).contains(&frame.len()) {
            return false;
        }
        if !self.status_ok() || !self.reclaim_tx() {
            self.shut();
            return false;
        }
        if self.tx_free_len == 0 {
            return false;
        }
        self.tx_free_len -= 1;
        let id = self.tx_free[self.tx_free_len];

        let tx = self.tx.as_mut().unwrap();
        let ptr = tx.slot_ptr(id);
        let wire_len = frame.len().max(MIN_WIRE_FRAME);
        unsafe {
            ptr.write_bytes(0, HDR_SIZE);
            core::ptr::copy_nonoverlapping(frame.as_ptr(), ptr.add(HDR_SIZE), frame.len());
            if wire_len > frame.len() {
                ptr.add(HDR_SIZE + frame.len()).write_bytes(0, wire_len - frame.len());
            }
        }
        tx.write_desc(id, (HDR_SIZE + wire_len) as u32, 0);
        if !tx.push_avail(id) {
            self.shut();
            return false;
        }
        tx.notify();
        true
    }

    fn shut(&mut self) {
        if self.dead {
            return;
        }
        self.dead = true;
        // Önce DMA'yı kes, sonra aygıtı sıfırla.
        self.pci.disable_bus_master();
        self.reset_ok = reset_device(self.common);
    }
}

impl Drop for VirtioNet {
    fn drop(&mut self) {
        self.shut();
        if !self.reset_ok {
            if let Some(rx) = self.rx.take() {
                rx.leak();
            }
            if let Some(tx) = self.tx.take() {
                tx.leak();
            }
        }
    }
}
