//! virtio-blk sürücüsü (virtio 1.x, PCI, yoklamalı).
use crate::{arch, pci};
use alloc::alloc::{Layout, alloc_zeroed, dealloc};
use alloc::vec::Vec;
use blok::{BlockDev, Error, Result, SECTOR, check};
use core::hint::spin_loop;
use core::mem::forget;
use core::sync::atomic::{Ordering, fence};

const PCI_VENDOR_VIRTIO: u16 = 0x1AF4;
const PCI_DEV_BLK_TRANS: u16 = 0x1001;
const PCI_DEV_BLK_MODERN: u16 = 0x1042;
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

const VIRTIO_F_VERSION_1_HI: u32 = 1 << 0;
const VIRTIO_BLK_F_SIZE_MAX: u32 = 1 << 1;
const VIRTIO_BLK_F_RO: u32 = 1 << 5;
const VIRTIO_BLK_F_FLUSH: u32 = 1 << 9;

const MSI_NO_VECTOR: u16 = 0xFFFF;
const VIRTQ_DESC_F_NEXT: u16 = 1;
const VIRTQ_DESC_F_WRITE: u16 = 2;
const VIRTQ_AVAIL_F_NO_INTERRUPT: u16 = 1;

const BLK_T_IN: u32 = 0;
const BLK_T_OUT: u32 = 1;
const BLK_T_FLUSH: u32 = 4;
const BLK_S_OK: u8 = 0;

// Tek 4 KiB sayfa içinde desc(<=1024) + avail(<=134) + used(<=518) ayrı önbellek çizgilerinde.
const MAX_QSIZE: u16 = 64;
const QUEUE_PAGE_SIZE: usize = 4096;
const AVAIL_OFF: usize = 1024;
const USED_OFF: usize = 2048;

const REQ_MEM_SIZE: usize = 128;
const REQ_STATUS_OFF: usize = 64;
const BOUNCE_SIZE: usize = 64 * 1024;

const RESET_TIMEOUT_MS: u64 = 500;
const IO_TIMEOUT_MS: u64 = 5000;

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
struct BlkReqHdr {
    req_type: u32,
    reserved: u32,
    sector: u64,
}

struct DmaBuf {
    ptr: *mut u8,
    layout: Layout,
}

unsafe impl Send for DmaBuf {}

impl DmaBuf {
    fn new_zeroed(size: usize, align: usize) -> Option<Self> {
        let layout = Layout::from_size_align(size, align).ok()?;
        let ptr = unsafe { alloc_zeroed(layout) };
        if ptr.is_null() { None } else { Some(Self { ptr, layout }) }
    }

    fn phys(&self) -> u64 {
        self.ptr as u64
    }

    fn leak(self) {
        forget(self);
    }
}

impl Drop for DmaBuf {
    fn drop(&mut self) {
        unsafe { dealloc(self.ptr, self.layout) }
    }
}

/// `arch::ticks` kesmeler kapalıyken ilerlemez; bu yüzden TSC ile birlikte denetlenir.
struct Timeout {
    t0: u64,
    c0: u64,
    ms: u64,
    iters: u64,
}

impl Timeout {
    fn new(ms: u64) -> Self {
        Self { t0: arch::ticks(), c0: arch::tsc(), ms, iters: 0 }
    }

    fn expired(&mut self) -> bool {
        self.iters = self.iters.wrapping_add(1);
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

fn mmio_read_u8(addr: u64) -> u8 {
    unsafe { (addr as *const u8).read_volatile() }
}
fn mmio_write_u8(addr: u64, v: u8) {
    unsafe { (addr as *mut u8).write_volatile(v) }
}
fn mmio_read_u16(addr: u64) -> u16 {
    unsafe { (addr as *const u16).read_volatile() }
}
fn mmio_write_u16(addr: u64, v: u16) {
    unsafe { (addr as *mut u16).write_volatile(v) }
}
fn mmio_read_u32(addr: u64) -> u32 {
    unsafe { (addr as *const u32).read_volatile() }
}
fn mmio_write_u32(addr: u64, v: u32) {
    unsafe { (addr as *mut u32).write_volatile(v) }
}
/// Bazı PCI köprüleri 64 bit MMIO yazmayı desteklemez; düşük sonra yüksek 32 bit yazılır.
fn mmio_write_u64_split(addr: u64, v: u64) {
    mmio_write_u32(addr, v as u32);
    mmio_write_u32(addr + 4, (v >> 32) as u32);
}

fn reset_device(common: u64) -> bool {
    mmio_write_u8(common + COMMON_STATUS, 0);
    fence(Ordering::SeqCst);
    let mut to = Timeout::new(RESET_TIMEOUT_MS);
    while mmio_read_u8(common + COMMON_STATUS) != 0 {
        if to.expired() {
            return false;
        }
        spin_loop();
    }
    true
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
            CAP_COMMON_CFG if common.is_none() && len >= COMMON_MIN_LEN && mmio.is_multiple_of(4) => {
                common = Some(mmio);
            }
            CAP_NOTIFY_CFG if notify.is_none() && cap_len >= 20 && len >= 2 && mmio.is_multiple_of(2) => {
                let mult = u64::from(addr.read_u32(cap.offset + 16));
                notify = Some((mmio, len, mult));
            }
            CAP_DEVICE_CFG if device.is_none() && len >= 8 && mmio.is_multiple_of(4) => {
                device = Some((mmio, len));
            }
            _ => {}
        }
    }

    let (notify, notify_len, notify_mult) = notify?;
    let (device, device_len) = device?;
    Some(Caps { common: common?, notify, notify_len, notify_mult, device, device_len })
}

pub struct VirtioBlk {
    pci: pci::Addr,
    common: u64,
    notify_addr: u64,
    sectors: u64,
    max_chunk: usize,
    qsize: u16,
    avail_idx: u16,
    last_used: u16,
    read_only: bool,
    has_flush: bool,
    dead: bool,
    reset_ok: bool,
    queue_mem: Option<DmaBuf>,
    req_mem: Option<DmaBuf>,
    bounce: Option<DmaBuf>,
}

/// Bulunan bütün virtio-blk aygıtları, PCI sırasıyla. Çalıştırılamayan aygıt atlanır.
pub fn find() -> Vec<VirtioBlk> {
    let devs = pci::scan();
    let mut out = Vec::new();
    for &d in &devs {
        if d.header_type != 0 || d.vendor != PCI_VENDOR_VIRTIO {
            continue;
        }
        if d.device != PCI_DEV_BLK_TRANS && d.device != PCI_DEV_BLK_MODERN {
            continue;
        }
        if let Some(blk) = init_device(&devs, d.addr) {
            out.push(blk);
        }
    }
    out
}

fn init_device(all: &[pci::Device], addr: pci::Addr) -> Option<VirtioBlk> {
    let bars = addr.mem_bars();
    let caps = parse_caps(addr, &bars)?;

    pci::enable_bridges_for(all, addr.bus);
    addr.disable_msi();
    addr.enable_mmio_dma();

    if !reset_device(caps.common) {
        addr.disable_bus_master();
        return None;
    }

    mmio_write_u8(caps.common + COMMON_STATUS, STATUS_ACK);
    mmio_write_u8(caps.common + COMMON_STATUS, STATUS_ACK | STATUS_DRIVER);

    mmio_write_u32(caps.common + COMMON_DEV_FEAT_SEL, 0);
    let feat_lo = mmio_read_u32(caps.common + COMMON_DEV_FEAT);
    mmio_write_u32(caps.common + COMMON_DEV_FEAT_SEL, 1);
    let feat_hi = mmio_read_u32(caps.common + COMMON_DEV_FEAT);

    if feat_hi & VIRTIO_F_VERSION_1_HI == 0 {
        addr.disable_bus_master();
        let _ = reset_device(caps.common);
        return None;
    }

    let read_only = feat_lo & VIRTIO_BLK_F_RO != 0;
    let has_flush = feat_lo & VIRTIO_BLK_F_FLUSH != 0;
    let drv_lo = feat_lo & (VIRTIO_BLK_F_FLUSH | VIRTIO_BLK_F_RO);

    mmio_write_u32(caps.common + COMMON_DRV_FEAT_SEL, 0);
    mmio_write_u32(caps.common + COMMON_DRV_FEAT, drv_lo);
    mmio_write_u32(caps.common + COMMON_DRV_FEAT_SEL, 1);
    mmio_write_u32(caps.common + COMMON_DRV_FEAT, VIRTIO_F_VERSION_1_HI);

    mmio_write_u8(caps.common + COMMON_STATUS, STATUS_ACK | STATUS_DRIVER | STATUS_FEATURES_OK);
    if mmio_read_u8(caps.common + COMMON_STATUS) & STATUS_FEATURES_OK == 0 {
        addr.disable_bus_master();
        let _ = reset_device(caps.common);
        return None;
    }

    mmio_write_u16(caps.common + COMMON_MSIX_CONFIG, MSI_NO_VECTOR);

    if mmio_read_u16(caps.common + COMMON_NUM_QUEUES) == 0 {
        addr.disable_bus_master();
        let _ = reset_device(caps.common);
        return None;
    }

    mmio_write_u16(caps.common + COMMON_Q_SELECT, 0);
    let max_q = mmio_read_u16(caps.common + COMMON_Q_SIZE);
    if max_q < 4 {
        addr.disable_bus_master();
        let _ = reset_device(caps.common);
        return None;
    }
    let qsize = (1u16 << (15 - max_q.leading_zeros())).min(MAX_QSIZE);

    let q_notify_off = u64::from(mmio_read_u16(caps.common + COMMON_Q_NOTIFY_OFF));
    let notify_rel = q_notify_off.checked_mul(caps.notify_mult)?;
    if notify_rel.checked_add(2).is_none_or(|end| end > caps.notify_len) {
        addr.disable_bus_master();
        let _ = reset_device(caps.common);
        return None;
    }
    let notify_addr = caps.notify.checked_add(notify_rel)?;
    if !notify_addr.is_multiple_of(2) {
        addr.disable_bus_master();
        let _ = reset_device(caps.common);
        return None;
    }

    let Some(sectors) = read_capacity(caps.common, caps.device) else {
        addr.disable_bus_master();
        let _ = reset_device(caps.common);
        return None;
    };
    let mut max_chunk = BOUNCE_SIZE;
    if feat_lo & VIRTIO_BLK_F_SIZE_MAX != 0 && caps.device_len >= 12 {
        let smax = (mmio_read_u32(caps.device + 8) as usize) & !(SECTOR - 1);
        if smax >= SECTOR {
            max_chunk = max_chunk.min(smax);
        }
    }

    let Some(queue_mem) = DmaBuf::new_zeroed(QUEUE_PAGE_SIZE, 4096) else {
        addr.disable_bus_master();
        let _ = reset_device(caps.common);
        return None;
    };
    let Some(req_mem) = DmaBuf::new_zeroed(REQ_MEM_SIZE, 64) else {
        addr.disable_bus_master();
        let _ = reset_device(caps.common);
        return None;
    };
    let Some(bounce) = DmaBuf::new_zeroed(BOUNCE_SIZE, 4096) else {
        addr.disable_bus_master();
        let _ = reset_device(caps.common);
        return None;
    };

    // Kuyruk kesmelerini baştan kapat.
    unsafe {
        (queue_mem.ptr.add(AVAIL_OFF) as *mut u16).write_volatile(VIRTQ_AVAIL_F_NO_INTERRUPT);
    }
    fence(Ordering::Release);

    mmio_write_u16(caps.common + COMMON_Q_SIZE, qsize);
    mmio_write_u16(caps.common + COMMON_Q_MSIX_VEC, MSI_NO_VECTOR);
    mmio_write_u64_split(caps.common + COMMON_Q_DESC, queue_mem.phys());
    mmio_write_u64_split(caps.common + COMMON_Q_AVAIL, queue_mem.phys() + AVAIL_OFF as u64);
    mmio_write_u64_split(caps.common + COMMON_Q_USED, queue_mem.phys() + USED_OFF as u64);
    mmio_write_u16(caps.common + COMMON_Q_ENABLE, 1);

    fence(Ordering::SeqCst);
    mmio_write_u8(
        caps.common + COMMON_STATUS,
        STATUS_ACK | STATUS_DRIVER | STATUS_FEATURES_OK | STATUS_DRIVER_OK,
    );

    Some(VirtioBlk {
        pci: addr,
        common: caps.common,
        notify_addr,
        sectors,
        max_chunk,
        qsize,
        avail_idx: 0,
        last_used: 0,
        read_only,
        has_flush,
        dead: false,
        reset_ok: true,
        queue_mem: Some(queue_mem),
        req_mem: Some(req_mem),
        bounce: Some(bounce),
    })
}

fn read_capacity(common: u64, device: u64) -> Option<u64> {
    for _ in 0..100 {
        let g1 = mmio_read_u8(common + COMMON_CFG_GEN);
        fence(Ordering::Acquire);
        let lo = u64::from(mmio_read_u32(device));
        let hi = u64::from(mmio_read_u32(device + 4));
        fence(Ordering::Acquire);
        let g2 = mmio_read_u8(common + COMMON_CFG_GEN);
        if g1 == g2 {
            return Some((hi << 32) | lo);
        }
    }
    None
}

impl VirtioBlk {
    fn fail_dead(&mut self) {
        self.dead = true;
        // Önce DMA'yı kes, sonra aygıtı sıfırla; bellek boşaltılsa bile yazamasın.
        self.pci.disable_bus_master();
        self.reset_ok = reset_device(self.common);
    }

    fn queue_ptr(&self) -> *mut u8 {
        self.queue_mem.as_ref().unwrap().ptr
    }

    fn req_ptr(&self) -> *mut u8 {
        self.req_mem.as_ref().unwrap().ptr
    }

    fn bounce_ptr(&self) -> *mut u8 {
        self.bounce.as_ref().unwrap().ptr
    }

    fn submit(&mut self, req_type: u32, sector: u64, data_len: usize) -> Result<()> {
        if self.dead {
            return Err(Error::Io);
        }

        let qptr = self.queue_ptr();
        let rptr = self.req_ptr();
        let hdr_phys = rptr as u64;
        let status_phys = hdr_phys + REQ_STATUS_OFF as u64;
        let data_phys = self.bounce_ptr() as u64;

        unsafe {
            (rptr as *mut BlkReqHdr).write_volatile(BlkReqHdr { req_type, reserved: 0, sector });
            rptr.add(REQ_STATUS_OFF).write_volatile(0xFF);

            let descs = qptr as *mut VirtqDesc;
            if data_len > 0 {
                let data_flags = if req_type == BLK_T_IN {
                    VIRTQ_DESC_F_NEXT | VIRTQ_DESC_F_WRITE
                } else {
                    VIRTQ_DESC_F_NEXT
                };
                descs.add(0).write_volatile(VirtqDesc {
                    addr: hdr_phys,
                    len: core::mem::size_of::<BlkReqHdr>() as u32,
                    flags: VIRTQ_DESC_F_NEXT,
                    next: 1,
                });
                descs.add(1).write_volatile(VirtqDesc {
                    addr: data_phys,
                    len: data_len as u32,
                    flags: data_flags,
                    next: 2,
                });
                descs.add(2).write_volatile(VirtqDesc {
                    addr: status_phys,
                    len: 1,
                    flags: VIRTQ_DESC_F_WRITE,
                    next: 0,
                });
            } else {
                descs.add(0).write_volatile(VirtqDesc {
                    addr: hdr_phys,
                    len: core::mem::size_of::<BlkReqHdr>() as u32,
                    flags: VIRTQ_DESC_F_NEXT,
                    next: 1,
                });
                descs.add(1).write_volatile(VirtqDesc {
                    addr: status_phys,
                    len: 1,
                    flags: VIRTQ_DESC_F_WRITE,
                    next: 0,
                });
            }

            let avail = qptr.add(AVAIL_OFF) as *mut u16;
            let slot = usize::from(self.avail_idx % self.qsize);
            avail.add(2 + slot).write_volatile(0);

            // Tanımlayıcılar ve tamponlar aygıta avail.idx güncellenmeden görünmeli.
            fence(Ordering::Release);
            self.avail_idx = self.avail_idx.wrapping_add(1);
            avail.add(1).write_volatile(self.avail_idx);
            fence(Ordering::SeqCst);
        }

        mmio_write_u16(self.notify_addr, 0);

        let used_idx_ptr = unsafe { (qptr.add(USED_OFF) as *const u16).add(1) };
        let mut to = Timeout::new(IO_TIMEOUT_MS);
        let used_idx = loop {
            let cur = unsafe { used_idx_ptr.read_volatile() };
            if cur != self.last_used {
                break cur;
            }
            if to.expired() {
                self.fail_dead();
                return Err(Error::Io);
            }
            spin_loop();
        };

        fence(Ordering::Acquire);
        let expected = self.last_used.wrapping_add(1);
        let used_ring = unsafe { qptr.add(USED_OFF + 4) as *const VirtqUsedElem };
        let elem = unsafe { used_ring.add(usize::from(self.last_used % self.qsize)).read_volatile() };
        self.last_used = used_idx;

        if used_idx != expected || elem.id != 0 {
            self.fail_dead();
            return Err(Error::Io);
        }

        let status = unsafe { rptr.add(REQ_STATUS_OFF).read_volatile() };
        if status == BLK_S_OK { Ok(()) } else { Err(Error::Io) }
    }
}

impl Drop for VirtioBlk {
    fn drop(&mut self) {
        if !self.dead {
            self.fail_dead();
        }
        // Sıfırlama doğrulanmadıysa DMA tamponlarını yığına geri verme.
        if !self.reset_ok {
            if let Some(b) = self.queue_mem.take() {
                b.leak();
            }
            if let Some(b) = self.req_mem.take() {
                b.leak();
            }
            if let Some(b) = self.bounce.take() {
                b.leak();
            }
        }
    }
}

impl BlockDev for VirtioBlk {
    fn sectors(&self) -> u64 {
        self.sectors
    }

    fn read(&mut self, lba: u64, buf: &mut [u8]) -> Result<()> {
        if self.dead {
            return Err(Error::Io);
        }
        check(self.sectors, lba, buf.len())?;
        let mut cur_lba = lba;
        for chunk in buf.chunks_mut(self.max_chunk) {
            self.submit(BLK_T_IN, cur_lba, chunk.len())?;
            unsafe {
                core::ptr::copy_nonoverlapping(self.bounce_ptr(), chunk.as_mut_ptr(), chunk.len());
            }
            cur_lba += (chunk.len() / SECTOR) as u64;
        }
        Ok(())
    }

    fn write(&mut self, lba: u64, buf: &[u8]) -> Result<()> {
        if self.dead {
            return Err(Error::Io);
        }
        check(self.sectors, lba, buf.len())?;
        if self.read_only {
            return Err(Error::Io);
        }
        let mut cur_lba = lba;
        for chunk in buf.chunks(self.max_chunk) {
            unsafe {
                core::ptr::copy_nonoverlapping(chunk.as_ptr(), self.bounce_ptr(), chunk.len());
            }
            self.submit(BLK_T_OUT, cur_lba, chunk.len())?;
            cur_lba += (chunk.len() / SECTOR) as u64;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<()> {
        if self.dead {
            return Err(Error::Io);
        }
        if !self.has_flush {
            return Ok(());
        }
        self.submit(BLK_T_FLUSH, 0, 0)
    }
}

#[cfg(feature = "disk-dene")]
pub fn disk_dene() {
    use alloc::format;
    use alloc::vec;

    const TARGET_SECTORS: u64 = 131_072; // 64 MiB

    let mut devs = find();
    let mut target = None;
    for (idx, d) in devs.iter_mut().enumerate() {
        if d.sectors() != TARGET_SECTORS {
            continue;
        }
        let mut s0 = [0u8; SECTOR];
        if d.read(0, &mut s0).is_ok() && s0.iter().all(|&b| b == 0) {
            target = Some(idx);
            break;
        }
    }

    let Some(idx) = target else {
        arch::serial(&format!("disk-dene: 64 MiB bos disk bulunamadi (aygit={})\n", devs.len()));
        arch::serial("DISK-DENE HATA\n");
        return;
    };
    let dev = &mut devs[idx];

    let mut ok = true;
    let mut report = |name: &str, pass: bool| {
        if pass {
            arch::serial(&format!("disk-dene: {name}: TAMAM\n"));
        } else {
            ok = false;
            arch::serial(&format!("disk-dene: {name}: HATA\n"));
        }
    };

    // 1. Tek sektör
    let mut pat = [0u8; SECTOR];
    for (i, b) in pat.iter_mut().enumerate() {
        *b = (i.wrapping_mul(37) ^ 0xA5) as u8;
    }
    let mut r512 = [0x5Au8; SECTOR];
    let pass1 = dev.write(1, &pat).is_ok() && dev.read(1, &mut r512).is_ok() && r512 == pat;
    report("tek sektor", pass1);

    // 2. 1 MiB aktarım
    let size_1m = 1024 * 1024;
    let mut w1m = vec![0u8; size_1m];
    for (i, b) in w1m.iter_mut().enumerate() {
        *b = (i.wrapping_mul(131) ^ (i >> 8) ^ (i >> 16)) as u8;
    }
    let mut r1m = vec![0x3Cu8; size_1m];
    let pass2 = dev.write(16, &w1m).is_ok() && dev.read(16, &mut r1m).is_ok() && r1m == w1m;
    report("1 MiB", pass2);

    // 3. Hizasız tampon (tek bayt adres)
    let mut raw_w = [0u8; SECTOR * 2 + 2];
    let mut raw_r = [0x77u8; SECTOR * 2 + 2];
    let ow = usize::from((raw_w.as_ptr() as usize).is_multiple_of(2));
    let or = usize::from((raw_r.as_ptr() as usize).is_multiple_of(2));
    let uw = &mut raw_w[ow..ow + SECTOR * 2];
    let ur = &mut raw_r[or..or + SECTOR * 2];
    for (i, b) in uw.iter_mut().enumerate() {
        *b = (i.wrapping_mul(53).wrapping_add(17)) as u8;
    }
    let pass3 = (uw.as_ptr() as usize) % 2 == 1
        && (ur.as_ptr() as usize) % 2 == 1
        && dev.write(4096, uw).is_ok()
        && dev.read(4096, ur).is_ok()
        && ur == uw;
    report("hizasiz tampon", pass3);

    // 4. Son sektör
    let last = TARGET_SECTORS - 1;
    let mut last_w = [0u8; SECTOR];
    for (i, b) in last_w.iter_mut().enumerate() {
        *b = (i.wrapping_mul(71) ^ 0x5C) as u8;
    }
    let mut last_r = [0u8; SECTOR];
    let pass4 = dev.write(last, &last_w).is_ok() && dev.read(last, &mut last_r).is_ok() && last_r == last_w;
    report("son sektor", pass4);

    // 5. Sınır dışı hata
    let mut b1024 = [0u8; SECTOR * 2];
    let pass5 = dev.read(TARGET_SECTORS, &mut r512) == Err(Error::Range)
        && dev.write(TARGET_SECTORS, &pat) == Err(Error::Range)
        && dev.read(last, &mut b1024) == Err(Error::Range)
        && dev.read(u64::MAX, &mut r512) == Err(Error::Range);
    report("sinir disi", pass5);

    // 6. Flush
    let pass6 = dev.flush().is_ok();
    report("flush", pass6);

    if ok {
        arch::serial("DISK-DENE TAMAM\n");
    } else {
        arch::serial("DISK-DENE HATA\n");
    }
}
