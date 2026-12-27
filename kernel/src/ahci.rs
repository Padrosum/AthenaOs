//! AHCI (SATA) disk sürücüsü (yoklamalı).
//!
//! Diske giden komutlar yalnız şunlar: IDENTIFY DEVICE, READ DMA EXT, WRITE DMA EXT,
//! FLUSH CACHE EXT. Yalnız 512 baytlık mantıksal sektörlü, LBA48'li ATA diskler alınır.
use crate::dma::{self, DmaBuf};
use crate::{arch, pci};
use alloc::boxed::Box;
use alloc::vec::Vec;
use blok::{BlockDev, Error, Result, SECTOR, check};
use core::hint::spin_loop;
use core::sync::atomic::{Ordering, fence};

pub const CLASS_AHCI: u32 = 0x010601;

const CAP: u64 = 0x00;
const GHC: u64 = 0x04;
const PI: u64 = 0x0C;
const CAP2: u64 = 0x24;
const BOHC: u64 = 0x28;
const CAP_SSS: u32 = 1 << 27;
const CAP_S64A: u32 = 1 << 31;
const GHC_IE: u32 = 1 << 1;
const GHC_AE: u32 = 1 << 31;
const BOHC_BOS: u32 = 1 << 0;
const BOHC_OOS: u32 = 1 << 1;
const BOHC_BB: u32 = 1 << 4;

const PORT_BASE: u64 = 0x100;
const PORT_LEN: u64 = 0x80;
const CLB: u64 = 0x00;
const FB: u64 = 0x08;
const IS: u64 = 0x10;
const IE: u64 = 0x14;
const CMD: u64 = 0x18;
const TFD: u64 = 0x20;
const SIG: u64 = 0x24;
const SSTS: u64 = 0x28;
const SCTL: u64 = 0x2C;
const SERR: u64 = 0x30;
const CI: u64 = 0x38;

const CMD_ST: u32 = 1 << 0;
const CMD_SUD: u32 = 1 << 1;
const CMD_POD: u32 = 1 << 2;
const CMD_CLO: u32 = 1 << 3;
const CMD_FRE: u32 = 1 << 4;
const CMD_FR: u32 = 1 << 14;
const CMD_CR: u32 = 1 << 15;
const CMD_PMA: u32 = 1 << 17;
const CMD_ALPE: u32 = 1 << 26;
const CMD_ICC: u32 = 0xF << 28;
const CMD_ICC_ACTIVE: u32 = 1 << 28;

/// Bağlı aygıt değişti ya da sıfırlandı (COMINIT).
const IS_PCS: u32 = 1 << 6;
/// TFES, HBFS, HBDS, IFS, INFS, OFS.
const IS_ERRORS: u32 = 1 << 30 | 1 << 29 | 1 << 28 | 1 << 27 | 1 << 26 | 1 << 24;
const TFD_BUSY: u32 = 0x80 | 0x08;
const TFD_FAULT: u32 = 0x20 | 0x01;
const SIG_ATA: u32 = 0x0000_0101;

const ATA_READ_DMA_EXT: u8 = 0x25;
const ATA_WRITE_DMA_EXT: u8 = 0x35;
const ATA_FLUSH_EXT: u8 = 0xEA;
const ATA_IDENTIFY: u8 = 0xEC;

// Tek DMA tamponu: komut listesi, gelen FIS, komut tablosu (tek PRDT girdisi), veri.
const FIS_OFF: usize = 0x400;
const TABLE_OFF: usize = 0x500;
const PRDT_OFF: usize = TABLE_OFF + 0x80;
const DATA_OFF: usize = 0x1000;
const CHUNK: usize = 64 * 1024;
const MEM_SIZE: usize = DATA_OFF + CHUNK;

const STOP_MS: u64 = 500;
const BUSY_MS: u64 = 5000;
const IDENTIFY_MS: u64 = 5000;
const IO_MS: u64 = 10_000;
const FLUSH_MS: u64 = 30_000;

/// `done` doğru olana dek en çok `ms` yoklar. `arch::ticks` kesmeler kapalıyken ilerlemez;
/// bu yüzden TSC de denetlenir.
pub(crate) fn wait(ms: u64, mut done: impl FnMut() -> bool) -> bool {
    let (t0, c0) = (arch::ticks(), arch::tsc());
    let mut iters = 0u64;
    loop {
        if done() {
            return true;
        }
        iters += 1;
        let dc = arch::tsc().wrapping_sub(c0);
        if arch::ticks().wrapping_sub(t0) >= ms
            || arch::tsc_us(dc) >= ms.saturating_mul(1000)
            || dc == 0 && iters >= 50_000_000
        {
            return done();
        }
        spin_loop();
    }
}

pub(crate) fn read32(addr: u64) -> u32 {
    unsafe { (addr as *const u32).read_volatile() }
}

pub(crate) fn write32(addr: u64, v: u32) {
    unsafe { (addr as *mut u32).write_volatile(v) }
}

/// Çalışan bütün diskler. Aygıt yanıt vermezse atlanır.
pub fn find() -> Vec<Box<dyn BlockDev>> {
    let devs = pci::scan();
    let mut out: Vec<Box<dyn BlockDev>> = Vec::new();
    for d in &devs {
        if d.header_type != 0 || d.addr.class() != CLASS_AHCI {
            continue;
        }
        pci::bildir(d.addr, false);
        let Some(bar) = d.addr.mem_bars()[5] else { continue };
        let len = bar.size.min(PORT_BASE + 32 * PORT_LEN);
        if len < PORT_BASE + PORT_LEN || dma::mmio(bar.base, len).is_none() {
            continue;
        }
        pci::enable_bridges_for(&devs, d.addr.bus);
        d.addr.disable_msi();
        d.addr.enable_mmio();
        let hba = bar.base;
        if read32(hba + CAP) == u32::MAX || read32(hba + GHC) == u32::MAX {
            continue;
        }
        if !take_from_bios(hba) {
            arch::serial("ahci: BIOS denetleyiciyi bırakmadı\n");
            continue;
        }
        write32(hba + GHC, (read32(hba + GHC) | GHC_AE) & !GHC_IE);
        let (cap, implemented) = (read32(hba + CAP), read32(hba + PI));
        if cap == u32::MAX || implemented == 0 {
            continue;
        }
        d.addr.enable_mmio_dma();
        pci::bildir(d.addr, true);
        for n in 0..32 {
            let at = PORT_BASE + n * PORT_LEN;
            if implemented & 1 << n != 0
                && at + PORT_LEN <= len
                && let Some(disk) = Disk::open(d.addr, hba + at, cap)
            {
                out.push(Box::new(disk));
            }
        }
    }
    out
}

/// BIOS/OS devri (CAP2.BOH).
fn take_from_bios(hba: u64) -> bool {
    let cap2 = read32(hba + CAP2);
    if cap2 == u32::MAX {
        return false;
    }
    if cap2 & 1 == 0 {
        return true;
    }
    let mut bohc = read32(hba + BOHC);
    if bohc == u32::MAX {
        return false;
    }
    write32(hba + BOHC, bohc | BOHC_OOS);
    if bohc & BOHC_BOS == 0 {
        return true;
    }
    let ok = wait(25, || {
        bohc = read32(hba + BOHC);
        bohc == u32::MAX || bohc & BOHC_BOS == 0
    });
    if bohc == u32::MAX {
        return false;
    }
    if ok && bohc & BOHC_BB == 0 {
        return true;
    }
    // BIOS 25 ms içinde "meşgulüm" derse 2 saniyesi daha vardır.
    if bohc & BOHC_BB == 0 {
        return false;
    }
    wait(2000, || {
        bohc = read32(hba + BOHC);
        bohc == u32::MAX || bohc & (BOHC_BOS | BOHC_BB) == 0
    }) && bohc != u32::MAX
}

struct Disk {
    pci: pci::Addr,
    regs: u64,
    mem: Option<DmaBuf>,
    sectors: u64,
    /// Zaman aşımı ya da aygıt değişimi: bir daha komut gönderilmez.
    dead: bool,
    /// Port DMA motoru güvenle durduruldu mu; değilse tampon geri verilmez.
    stopped: bool,
    /// Başarısız bir flush'tan sonra önbellekteki veri yitmiş olabilir; sonraki flush da hata verir.
    flush_failed: bool,
}

impl Disk {
    fn read_reg(&self, r: u64) -> u32 {
        read32(self.regs + r)
    }

    fn write_reg(&self, r: u64, v: u32) {
        write32(self.regs + r, v)
    }

    fn command_reg(&self) -> u32 {
        self.read_reg(CMD) & !(CMD_ICC | CMD_CLO)
    }

    fn clear_status(&self) {
        self.write_reg(SERR, u32::MAX);
        self.write_reg(IS, u32::MAX);
    }

    /// Komut motorunu durdurur; dönüş doğruysa port DMA yapamaz.
    fn stop(&self) -> bool {
        self.write_reg(CMD, self.command_reg() & !CMD_ST);
        if !wait(STOP_MS, || self.read_reg(CMD) & CMD_CR == 0) {
            return false;
        }
        self.write_reg(CMD, self.command_reg() & !CMD_FRE);
        wait(STOP_MS, || self.read_reg(CMD) & CMD_FR == 0)
    }

    fn start(&self) -> bool {
        let ssts = self.read_reg(SSTS);
        if ssts == u32::MAX || ssts & 0xF != 3 {
            return false;
        }
        if !wait(STOP_MS, || self.read_reg(CMD) & CMD_CR == 0) {
            return false;
        }
        self.write_reg(CMD, self.command_reg() | CMD_FRE);
        if !wait(BUSY_MS, || self.read_reg(TFD) & TFD_BUSY == 0) {
            return false;
        }
        self.write_reg(CMD, self.command_reg() | CMD_ST);
        true
    }

    /// COMRESET: bağlantıyı yeniden kurar. Motor durmuşken çağrılır.
    fn reset_link(&self) -> bool {
        self.write_reg(CMD, self.command_reg() | CMD_FRE);
        let sctl = self.read_reg(SCTL) & !0xF;
        self.write_reg(SCTL, sctl | 1);
        wait(2, || false);
        self.write_reg(SCTL, sctl);
        let mut ssts = 0;
        let up = wait(1000, || {
            ssts = self.read_reg(SSTS);
            ssts == u32::MAX || ssts & 0xF == 3
        }) && ssts != u32::MAX;
        self.clear_status();
        up && wait(BUSY_MS, || self.read_reg(TFD) & TFD_BUSY == 0)
    }

    fn open(pci: pci::Addr, regs: u64, cap: u32) -> Option<Disk> {
        if read32(regs + CMD) == u32::MAX {
            return None;
        }
        let mem = DmaBuf::new_zeroed(MEM_SIZE, 4096)?;
        if cap & CAP_S64A == 0 && mem.phys().checked_add(MEM_SIZE as u64).is_none_or(|end| end > 1 << 32) {
            return None;
        }
        let mut d = Disk {
            pci,
            regs,
            mem: None,
            sectors: 0,
            dead: false,
            stopped: true,
            flush_failed: false,
        };
        // Motor durmadan adresler değiştirilmez.
        if !d.stop() {
            return None;
        }
        let phys = mem.phys();
        d.write_reg(CLB, phys as u32);
        d.write_reg(CLB + 4, (phys >> 32) as u32);
        d.write_reg(FB, (phys + FIS_OFF as u64) as u32);
        d.write_reg(FB + 4, ((phys + FIS_OFF as u64) >> 32) as u32);
        d.mem = Some(mem);
        d.write_reg(IE, 0);

        let spun_down = cap & CAP_SSS != 0 && d.read_reg(CMD) & CMD_SUD == 0;
        d.write_reg(CMD, (d.command_reg() & !CMD_ALPE) | CMD_SUD | CMD_POD | CMD_FRE | CMD_ICC_ACTIVE);
        // Boş port: aygıt izi yoksa bekleme kısa tutulur.
        let mut ssts = 0;
        let seen = wait(if spun_down { 100 } else { 10 }, || {
            ssts = d.read_reg(SSTS);
            ssts == u32::MAX || ssts & 0xF != 0
        });
        if !seen || ssts == u32::MAX {
            return None;
        }
        let up = wait(1000, || {
            ssts = d.read_reg(SSTS);
            ssts == u32::MAX || ssts & 0xF == 3
        });
        if !up || ssts == u32::MAX {
            return None;
        }
        d.clear_status();
        let ready = wait(BUSY_MS, || d.read_reg(TFD) & TFD_BUSY == 0);
        if (!ready || d.read_reg(SIG) == u32::MAX) && !(d.stop() && d.reset_link()) {
            return None;
        }
        if !wait(BUSY_MS, || d.read_reg(TFD) & TFD_BUSY == 0) {
            return None;
        }
        if d.read_reg(SIG) != SIG_ATA || d.read_reg(CMD) & CMD_PMA != 0 || !d.start() {
            return None;
        }
        d.clear_status();

        d.command(ATA_IDENTIFY, 0, 0, SECTOR, IDENTIFY_MS).ok()?;
        let mut id = [0u8; SECTOR];
        d.take_data(0, &mut id);
        d.sectors = parse_identify(&id)?;
        Some(d)
    }

    fn data(&self) -> *mut u8 {
        // `command` dışında yalnız tampon varken çağrılır.
        unsafe { self.mem.as_ref().unwrap().ptr.add(DATA_OFF) }
    }

    fn take_data(&self, at: usize, out: &mut [u8]) {
        unsafe { core::ptr::copy_nonoverlapping(self.data().add(at), out.as_mut_ptr(), out.len()) }
    }

    /// Tek komut gönderir ve bitmesini bekler. `bytes` veri tamponundan aktarılacak miktardır.
    fn command(&mut self, ata: u8, lba: u64, count: u16, bytes: usize, ms: u64) -> Result<()> {
        if self.dead || !self.pci.bus_master() {
            return Err(Error::Io);
        }
        // Aygıt arada sıfırlandıysa ya da port hazır değilse önbellekteki yazmalar yitmiş olabilir.
        let ssts = self.read_reg(SSTS);
        if self.read_reg(IS) & IS_PCS != 0
            || ssts == u32::MAX
            || ssts & 0xF != 3
            || self.read_reg(CI) & 1 != 0
            || self.read_reg(TFD) & TFD_BUSY != 0
            || self.read_reg(CMD) & (CMD_ST | CMD_FRE) != CMD_ST | CMD_FRE
        {
            self.kill();
            return Err(Error::Io);
        }
        let mem = self.mem.as_ref().ok_or(Error::Io)?;
        let (base, phys) = (mem.ptr, mem.phys());
        let data_phys = phys + DATA_OFF as u64;
        let table_phys = phys + TABLE_OFF as u64;

        let mut fis = [0u8; 20];
        fis[0] = 0x27; // H2D yazmaç FIS'i
        fis[1] = 0x80; // komut
        fis[2] = ata;
        let l = lba.to_le_bytes();
        fis[4..7].copy_from_slice(&l[0..3]);
        fis[7] = if ata == ATA_IDENTIFY { 0 } else { 0x40 }; // LBA kipi
        fis[8..11].copy_from_slice(&l[3..6]);
        fis[12..14].copy_from_slice(&count.to_le_bytes());

        let write = if ata == ATA_WRITE_DMA_EXT { 1 << 6 } else { 0 };
        let prdtl = u32::from(bytes != 0);
        let header = [5 | write | prdtl << 16, 0, table_phys as u32, (table_phys >> 32) as u32, 0, 0, 0, 0];
        unsafe {
            (base as *mut [u32; 8]).write_volatile(header);
            (base.add(TABLE_OFF) as *mut [u8; 20]).write_volatile(fis);
            if bytes != 0 {
                let prd = [data_phys as u32, (data_phys >> 32) as u32, 0, bytes as u32 - 1];
                (base.add(PRDT_OFF) as *mut [u32; 4]).write_volatile(prd);
            }
        }
        self.write_reg(IS, u32::MAX & !IS_PCS);
        fence(Ordering::SeqCst);
        self.write_reg(CI, 1);

        let mut is = 0;
        let finished = wait(ms, || {
            is = self.read_reg(IS);
            is == u32::MAX || is & (IS_ERRORS | IS_PCS) != 0 || self.read_reg(CI) & 1 == 0
        });
        if !finished || is == u32::MAX {
            arch::serial("ahci: zaman aşımı\n");
            self.kill();
            return Err(Error::Io);
        }
        fence(Ordering::SeqCst);
        let done = unsafe { (base.add(4) as *const u32).read_volatile() };
        let failed = is & (IS_ERRORS | IS_PCS) != 0
            || self.read_reg(CI) & 1 != 0
            || self.read_reg(TFD) & (TFD_BUSY | TFD_FAULT) != 0
            || done as usize != bytes;
        if failed {
            arch::serial("ahci: komut hatası\n");
            self.recover();
            return Err(Error::Io);
        }
        Ok(())
    }

    /// Hata sonrası port: motoru durdur, hataları sil, gerekirse bağlantıyı sıfırla, başlat.
    fn recover(&mut self) {
        let replaced = self.read_reg(IS) & IS_PCS != 0;
        if replaced || !self.stop() {
            return self.kill();
        }
        self.clear_status();
        let ssts = self.read_reg(SSTS);
        if ssts == u32::MAX || ssts & 0xF != 3 {
            return self.kill();
        }
        if self.read_reg(TFD) & TFD_BUSY != 0 && !self.reset_link() {
            return self.kill();
        }
        if !self.start() {
            self.kill();
        }
    }

    /// DMA'yı keser. Port durmuyorsa denetleyicinin bütün DMA'sı kapatılır.
    fn kill(&mut self) {
        self.dead = true;
        self.stopped = self.stop();
        if !self.stopped {
            self.pci.disable_bus_master();
        }
    }
}

/// IDENTIFY verisinden sektör sayısı; kullanılamayacak disk `None`.
fn parse_identify(id: &[u8; SECTOR]) -> Option<u64> {
    let word = |i: usize| u16::from_le_bytes([id[i * 2], id[i * 2 + 1]]);
    let valid = |w: u16| w & 0xC000 == 0x4000;
    if word(0) & 0x8000 != 0 || !valid(word(83)) || word(83) & 1 << 10 == 0 {
        return None; // ATA disk değil ya da LBA48 yok
    }
    let long = valid(word(106)) && word(106) & 1 << 12 != 0;
    if long && (u32::from(word(117)) | u32::from(word(118)) << 16) != 256 {
        arch::serial("ahci: 4K sektörlü disk atlandı\n");
        return None;
    }
    let n = (0..4).fold(0u64, |n, i| n | u64::from(word(100 + i)) << (16 * i));
    (n > 0 && n <= 1 << 48).then_some(n)
}

impl BlockDev for Disk {
    fn sectors(&self) -> u64 {
        self.sectors
    }

    fn read(&mut self, lba: u64, buf: &mut [u8]) -> Result<()> {
        check(self.sectors, lba, buf.len())?;
        let mut at = lba;
        for chunk in buf.chunks_mut(CHUNK) {
            let n = (chunk.len() / SECTOR) as u16;
            self.command(ATA_READ_DMA_EXT, at, n, chunk.len(), IO_MS)?;
            self.take_data(0, chunk);
            at += u64::from(n);
        }
        Ok(())
    }

    fn write(&mut self, lba: u64, buf: &[u8]) -> Result<()> {
        if self.dead {
            return Err(Error::Io);
        }
        check(self.sectors, lba, buf.len())?;
        let mut at = lba;
        for chunk in buf.chunks(CHUNK) {
            let n = (chunk.len() / SECTOR) as u16;
            unsafe { core::ptr::copy_nonoverlapping(chunk.as_ptr(), self.data(), chunk.len()) }
            self.command(ATA_WRITE_DMA_EXT, at, n, chunk.len(), IO_MS)?;
            at += u64::from(n);
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<()> {
        if self.flush_failed {
            return Err(Error::Io);
        }
        let r = self.command(ATA_FLUSH_EXT, 0, 0, 0, FLUSH_MS);
        self.flush_failed = r.is_err();
        r
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let Some(mem) = self.mem.take() else { return };
        if !self.dead {
            self.stopped = self.stop();
        }
        if !self.stopped {
            self.pci.disable_bus_master();
        }
        // Aygıt hâlâ yazıyor olabilirse bellek geri verilmez.
        if self.dead || !self.stopped {
            mem.leak();
        }
    }
}
