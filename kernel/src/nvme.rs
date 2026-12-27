//! NVMe disk sürücüsü (yoklamalı): bir yönetim ve bir G/Ç kuyruk çifti, aynı anda tek komut.
//!
//! Aygıta giden komutlar yalnız şunlar: yönetim: Identify, Create I/O Completion Queue,
//! Create I/O Submission Queue; G/Ç: Read, Write, Flush.
//! 4096 baytlık bloklu ad alanında 8 sektöre hizasız okuma yapılır, hizasız **yazma reddedilir**
//! (`Error::Align`): komşu sektörleri yeniden yazmak gerekirdi.
use crate::ahci::{read32, wait, write32};
use crate::dma::{self, DmaBuf};
use crate::{arch, pci};
use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;
use blok::{BlockDev, Error, Result, SECTOR, check};
use core::cell::RefCell;
use core::sync::atomic::{Ordering, fence};

pub const CLASS_NVME: u32 = 0x010802;

const CAP: u64 = 0x00;
const CC: u64 = 0x14;
const CSTS: u64 = 0x1C;
const AQA: u64 = 0x24;
const ASQ: u64 = 0x28;
const ACQ: u64 = 0x30;
const DOORBELLS: u64 = 0x1000;
const CC_EN: u32 = 1;
const CC_IOSQES_64: u32 = 6 << 16;
const CC_IOCQES_16: u32 = 4 << 20;
const CSTS_RDY: u32 = 1 << 0;
const CSTS_CFS: u32 = 1 << 1;

const ADMIN_CREATE_SQ: u8 = 0x01;
const ADMIN_CREATE_CQ: u8 = 0x05;
const ADMIN_IDENTIFY: u8 = 0x06;
const NVM_FLUSH: u8 = 0x00;
const NVM_WRITE: u8 = 0x01;
const NVM_READ: u8 = 0x02;

const CNS_NAMESPACE: u32 = 0;
const CNS_CONTROLLER: u32 = 1;
const CNS_ACTIVE_LIST: u32 = 2;

const ADMIN: usize = 0;
const IO: usize = 1;
const QUEUE_DEPTH: u64 = 16;
const CHUNK: usize = 64 * 1024;
const MAX_NAMESPACES: usize = 16;

const READY_MAX_MS: u64 = 5000;
const ADMIN_MS: u64 = 5000;
const IO_MS: u64 = 10_000;
const FLUSH_MS: u64 = 30_000;

/// Denetleyici. Bellek sayfaları: ASQ, ACQ, G/Ç SQ, G/Ç CQ, PRP listesi, sonra veri (64 KiB).
struct Ctrl {
    pci: pci::Addr,
    regs: u64,
    stride: u64,
    page: usize,
    depth: usize,
    mem: Option<DmaBuf>,
    /// Kuyruk başına: gönderim kuyruğu sonu, tamamlanma kuyruğu başı, beklenen faz.
    tail: [usize; 2],
    head: [usize; 2],
    phase: [u32; 2],
    cid: u16,
    /// En büyük aktarım (bayt), MDTS'ye göre.
    max: usize,
    /// Denetleyicinin bildirdiği ad alanı sayısı (NN).
    nn: u32,
    dead: bool,
}

impl Ctrl {
    fn reg(&self, r: u64) -> u32 {
        read32(self.regs + r)
    }

    fn page_ptr(&self, n: usize) -> *mut u8 {
        unsafe { self.mem.as_ref().unwrap().ptr.add(n * self.page) }
    }

    fn page_phys(&self, n: usize) -> u64 {
        self.mem.as_ref().unwrap().phys() + (n * self.page) as u64
    }

    fn data(&self) -> *mut u8 {
        self.page_ptr(5)
    }

    fn doorbell(&self, queue: usize, completion: bool, v: usize) {
        let n = (2 * queue + usize::from(completion)) as u64;
        write32(self.regs + DOORBELLS + n * self.stride, v as u32);
    }

    /// CSTS.RDY istenen değere gelene dek bekler.
    fn wait_ready(&self, ready: bool, ms: u64) -> bool {
        let mut status = 0;
        wait(ms, || {
            status = self.reg(CSTS);
            status == u32::MAX || (status & CSTS_RDY != 0) == ready
        }) && status != u32::MAX
    }

    /// Denetleyiciyi kapatır (CC.EN = 0); dönüş doğruysa DMA yapamaz.
    fn disable(&self, ms: u64) -> bool {
        let cc = self.reg(CC);
        if cc == u32::MAX {
            return false;
        }
        let csts = self.reg(CSTS);
        if cc & CC_EN == 0 && csts != u32::MAX && csts & CSTS_RDY == 0 {
            return true;
        }
        // Açılmakta olan denetleyici önce hazır olmalı.
        if cc & CC_EN != 0 && csts != u32::MAX && csts & (CSTS_RDY | CSTS_CFS) == 0 {
            self.wait_ready(true, ms);
        }
        write32(self.regs + CC, cc & !CC_EN);
        self.wait_ready(false, ms)
    }

    fn kill(&mut self) {
        if !self.dead {
            arch::serial("nvme: yanıt yok ya da bozuk, denetleyici kapatıldı\n");
            self.dead = true;
            self.pci.disable_bus_master();
            self.disable(500);
        }
    }

    /// Tek komut gönderir ve tamamlanmasını bekler.
    fn command(&mut self, q: usize, mut cmd: [u32; 16], ms: u64) -> Result<()> {
        if self.dead || !self.pci.bus_master() {
            return Err(Error::Io);
        }
        // Arada sıfırlanan ya da çöken denetleyiciye komut verilmez.
        if self.reg(CSTS) & (CSTS_RDY | CSTS_CFS) != CSTS_RDY {
            self.kill();
            return Err(Error::Io);
        }
        self.cid = self.cid.wrapping_add(1);
        cmd[0] |= u32::from(self.cid) << 16;
        unsafe { (self.page_ptr(2 * q).add(self.tail[q] * 64) as *mut [u32; 16]).write_volatile(cmd) }
        fence(Ordering::SeqCst);
        self.tail[q] = (self.tail[q] + 1) % self.depth;
        self.doorbell(q, false, self.tail[q]);

        let entry = unsafe { self.page_ptr(2 * q + 1).add(self.head[q] * 16) } as *const u32;
        let status = || unsafe { entry.add(3).read_volatile() };
        let phase = self.phase[q];
        let mut csts = 0;
        wait(ms, || {
            csts = self.reg(CSTS);
            status() >> 16 & 1 == phase || csts == u32::MAX || csts & CSTS_CFS != 0
        });
        let dw3 = status();
        if csts == u32::MAX || csts & CSTS_CFS != 0 || dw3 >> 16 & 1 != phase {
            self.kill();
            return Err(Error::Io);
        }
        fence(Ordering::SeqCst);
        let dw2 = unsafe { entry.add(2).read_volatile() };
        if dw3 as u16 != self.cid || (dw2 >> 16) as usize != q {
            self.kill();
            return Err(Error::Io);
        }
        self.head[q] = (self.head[q] + 1) % self.depth;
        if self.head[q] == 0 {
            self.phase[q] ^= 1;
        }
        self.doorbell(q, true, self.head[q]);
        if dw3 >> 17 != 0 {
            return Err(Error::Io);
        }
        Ok(())
    }

    /// `bytes` kadarlık veri tamponunu PRP ile gösteren komut.
    fn data_command(&mut self, q: usize, opcode: u8, nsid: u32, bytes: usize, cdw: [u32; 3], ms: u64) -> Result<()> {
        if bytes == 0 || bytes > self.max || bytes > CHUNK {
            return Err(Error::Io);
        }
        let data = self.page_phys(5);
        let second = if bytes <= self.page {
            0
        } else if bytes <= 2 * self.page {
            data + self.page as u64
        } else {
            let list = self.page_ptr(4) as *mut u64;
            for i in 1..bytes.div_ceil(self.page) {
                unsafe { list.add(i - 1).write_volatile(data + (i * self.page) as u64) }
            }
            self.page_phys(4)
        };
        let mut cmd = command(opcode, nsid, data, cdw);
        cmd[8] = second as u32;
        cmd[9] = (second >> 32) as u32;
        self.command(q, cmd, ms)
    }

    fn identify(&mut self, cns: u32, nsid: u32) -> Result<[u8; 4096]> {
        unsafe { self.data().write_bytes(0, 4096) }
        self.data_command(ADMIN, ADMIN_IDENTIFY, nsid, 4096, [cns, 0, 0], ADMIN_MS)?;
        Ok(unsafe { (self.data() as *const [u8; 4096]).read_volatile() })
    }

    fn open(pci: pci::Addr, bar: pci::MemBar) -> Option<Ctrl> {
        let cap = u64::from(read32(bar.base + CAP)) | u64::from(read32(bar.base + CAP + 4)) << 32;
        let stride = 4u64 << (cap >> 32 & 0xF);
        let min_page = cap >> 48 & 0xF;
        let depth = QUEUE_DEPTH.min((cap & 0xFFFF) + 1);
        let need = DOORBELLS + 4 * stride;
        // NVM komut kümesi (CSS bit 0) ve en çok 64 KiB'lık en küçük sayfa.
        if cap == u64::MAX || cap & 1 << 37 == 0 || min_page > 4 || depth < 2 || need > bar.size {
            return None;
        }
        dma::mmio(bar.base, need)?;
        let page = 4096usize << min_page;
        let mem = DmaBuf::new_zeroed(5 * page + CHUNK, page)?;
        let ready_ms = ((cap >> 24 & 0xFF) * 500).clamp(500, READY_MAX_MS);

        let mut c = Ctrl {
            pci,
            regs: bar.base,
            stride,
            page,
            depth: depth as usize,
            mem: None,
            tail: [0; 2],
            head: [0; 2],
            phase: [1; 2],
            cid: 0,
            max: CHUNK,
            nn: 0,
            dead: false,
        };
        if !c.disable(ready_ms) {
            return None;
        }
        c.mem = Some(mem);
        let size = depth as u32 - 1;
        write32(c.regs + AQA, size | size << 16);
        for (r, n) in [(ASQ, 0), (ACQ, 1)] {
            let phys = c.page_phys(n);
            write32(c.regs + r, phys as u32);
            write32(c.regs + r + 4, (phys >> 32) as u32);
        }
        pci.enable_mmio_dma();
        fence(Ordering::SeqCst);
        write32(c.regs + CC, CC_EN | (min_page as u32) << 7 | CC_IOSQES_64 | CC_IOCQES_16);
        if !c.wait_ready(true, ready_ms) || c.reg(CSTS) & CSTS_CFS != 0 {
            c.kill();
            return None;
        }

        let id = c.identify(CNS_CONTROLLER, 0).ok()?;
        let mdts = u32::from(id[77]);
        if mdts != 0 && mdts < 16 {
            c.max = CHUNK.min(page << mdts);
        }
        c.nn = u32::from_le_bytes(id[516..520].try_into().unwrap());

        // Kuyruk sayısı Set Features ile istenmez (ayar değiştiren komut); tek çift varsayılır.
        let qsize = 1 | size << 16;
        let cq = c.page_phys(3);
        c.command(ADMIN, command(ADMIN_CREATE_CQ, 0, cq, [qsize, 1, 0]), ADMIN_MS).ok()?;
        let sq = c.page_phys(2);
        c.command(ADMIN, command(ADMIN_CREATE_SQ, 0, sq, [qsize, 1 | 1 << 16, 0]), ADMIN_MS).ok()?;
        Some(c)
    }

    /// Etkin ad alanı numaraları.
    fn namespaces(&mut self) -> Vec<u32> {
        let word = |b: &[u8], at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        if let Ok(list) = self.identify(CNS_ACTIVE_LIST, 0) {
            return (0..1024)
                .map(|i| word(&list, i * 4))
                .take_while(|&n| n != 0)
                .filter(|&n| n != u32::MAX && (self.nn == 0 || n <= self.nn))
                .take(MAX_NAMESPACES)
                .collect();
        }
        if self.dead {
            return Vec::new();
        }
        // NVMe 1.0: liste yok, 1..=NN denenir.
        (1..=self.nn.min(MAX_NAMESPACES as u32)).collect()
    }
}

impl Drop for Ctrl {
    fn drop(&mut self) {
        let Some(mem) = self.mem.take() else { return };
        if self.dead || !self.disable(READY_MAX_MS) {
            self.pci.disable_bus_master();
            mem.leak();
        }
    }
}

fn command(opcode: u8, nsid: u32, prp1: u64, cdw: [u32; 3]) -> [u32; 16] {
    let mut c = [0u32; 16];
    c[0] = u32::from(opcode);
    c[1] = nsid;
    c[6] = prp1 as u32;
    c[7] = (prp1 >> 32) as u32;
    c[10..13].copy_from_slice(&cdw);
    c
}

/// Ad alanı bilgisinden (512'lik sektör sayısı, blok başına sektör); kullanılamayan `None`.
fn parse_namespace(id: &[u8; 4096]) -> Option<(u64, u64)> {
    let blocks = u64::from_le_bytes(id[..8].try_into().unwrap());
    let (formats, flbas) = (usize::from(id[25]) + 1, usize::from(id[26]));
    let mut index = flbas & 0xF;
    if formats > 16 {
        index |= (flbas >> 5 & 3) << 4;
    }
    if blocks == 0 || index >= formats.min(64) {
        return None;
    }
    let format = &id[128 + 4 * index..132 + 4 * index];
    let (metadata, shift) = (u16::from_le_bytes([format[0], format[1]]), format[2]);
    // Üst veri ve koruma bilgisi (DPS) olan ad alanları alınmaz.
    if metadata != 0 || id[29] & 7 != 0 || !(shift == 9 || shift == 12) {
        arch::serial("nvme: desteklenmeyen biçimli ad alanı atlandı\n");
        return None;
    }
    let per_block = 1u64 << (shift - 9);
    Some((blocks.checked_mul(per_block)?, per_block))
}

struct Namespace {
    ctrl: Rc<RefCell<Ctrl>>,
    nsid: u32,
    sectors: u64,
    per_block: u64,
    /// Başarısız bir flush'tan sonra önbellekteki veri yitmiş olabilir; sonraki flush da hata verir.
    flush_failed: bool,
}

impl Namespace {
    /// `lba`dan başlayan `count` sektörü kapsayan blokları aktarır (ikisi de `max`a sığar).
    fn transfer(&self, c: &mut Ctrl, opcode: u8, lba: u64, count: u64) -> Result<()> {
        let first = lba / self.per_block;
        let blocks = (lba + count).div_ceil(self.per_block) - first;
        let bytes = (blocks * self.per_block) as usize * SECTOR;
        let cdw = [first as u32, (first >> 32) as u32, blocks as u32 - 1];
        c.data_command(IO, opcode, self.nsid, bytes, cdw, IO_MS)
    }
}

impl BlockDev for Namespace {
    fn sectors(&self) -> u64 {
        self.sectors
    }

    fn read(&mut self, lba: u64, mut buf: &mut [u8]) -> Result<()> {
        check(self.sectors, lba, buf.len())?;
        let mut c = self.ctrl.borrow_mut();
        if c.dead {
            return Err(Error::Io);
        }
        let mut at = lba;
        while !buf.is_empty() {
            let skip = at % self.per_block;
            let count = ((buf.len() / SECTOR) as u64).min((c.max / SECTOR) as u64 - skip);
            self.transfer(&mut c, NVM_READ, at, count)?;
            let (now, rest) = buf.split_at_mut(count as usize * SECTOR);
            unsafe {
                let from = c.data().add(skip as usize * SECTOR);
                core::ptr::copy_nonoverlapping(from, now.as_mut_ptr(), now.len());
            }
            buf = rest;
            at += count;
        }
        Ok(())
    }

    fn write(&mut self, lba: u64, buf: &[u8]) -> Result<()> {
        check(self.sectors, lba, buf.len())?;
        if !lba.is_multiple_of(self.per_block) || !buf.len().is_multiple_of(self.per_block as usize * SECTOR) {
            return Err(Error::Align);
        }
        let mut c = self.ctrl.borrow_mut();
        if c.dead {
            return Err(Error::Io);
        }
        let mut at = lba;
        // `max` en az bir sayfadır, yani blok katıdır.
        for chunk in buf.chunks(c.max) {
            unsafe { core::ptr::copy_nonoverlapping(chunk.as_ptr(), c.data(), chunk.len()) }
            let count = (chunk.len() / SECTOR) as u64;
            self.transfer(&mut c, NVM_WRITE, at, count)?;
            at += count;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<()> {
        if self.flush_failed {
            return Err(Error::Io);
        }
        let cmd = command(NVM_FLUSH, self.nsid, 0, [0; 3]);
        let r = self.ctrl.borrow_mut().command(IO, cmd, FLUSH_MS);
        self.flush_failed = r.is_err();
        r
    }
}

/// Çalışan bütün diskler. Aygıt yanıt vermezse atlanır.
pub fn find() -> Vec<Box<dyn BlockDev>> {
    let devs = pci::scan();
    let mut out: Vec<Box<dyn BlockDev>> = Vec::new();
    for d in &devs {
        if d.header_type != 0 || d.addr.class() != CLASS_NVME {
            continue;
        }
        pci::bildir(d.addr, false);
        let Some(bar) = d.addr.mem_bars()[0] else { continue };
        if bar.size < DOORBELLS || dma::mmio(bar.base, DOORBELLS).is_none() {
            continue;
        }
        pci::enable_bridges_for(&devs, d.addr.bus);
        d.addr.disable_msi();
        d.addr.enable_mmio();
        let Some(mut ctrl) = Ctrl::open(d.addr, bar) else {
            arch::serial("nvme: denetleyici başlatılamadı\n");
            continue;
        };
        pci::bildir(d.addr, true);
        let ids = ctrl.namespaces();
        let ctrl = Rc::new(RefCell::new(ctrl));
        for nsid in ids {
            let id = ctrl.borrow_mut().identify(CNS_NAMESPACE, nsid);
            if let Ok(id) = id
                && let Some((sectors, per_block)) = parse_namespace(&id)
            {
                let ns = Namespace { ctrl: ctrl.clone(), nsid, sectors, per_block, flush_failed: false };
                out.push(Box::new(ns));
            }
        }
    }
    out
}
