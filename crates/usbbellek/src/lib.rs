//! USB yığın depolama sürücüsü: Bulk-Only Transport (BOT 1.0) ve SCSI saydam komut kümesi.
//!
//! Denetleyiciden bağımsızdır; alt katman [`Bulk`] uygular.
//!
//! Aygıta giden kontrol istekleri yalnız GET MAX LUN (0xFE) ve Bulk-Only Mass Storage Reset (0xFF).
//! Aygıta giden SCSI komutları yalnız:
//! - TEST UNIT READY (0x00), REQUEST SENSE (0x03), INQUIRY (0x12), MODE SENSE 6/10 (0x1A / 0x5A)
//! - READ CAPACITY 10 (0x25), READ CAPACITY 16 (0x9E / SA 0x10)
//! - READ 10/16 (0x28 / 0x88), WRITE 10/16 (0x2A / 0x8A), SYNCHRONIZE CACHE 10 (0x35)
//!
//! 4096 baytlık bloklu aygıtlarda 8 sektöre hizasız okuma yapılır, hizasız **yazma reddedilir**
//! (`Error::Align`): nvme.rs ile aynı seçim.
#![no_std]
extern crate alloc;

#[cfg(test)]
mod tests;

use alloc::rc::Rc;
use alloc::vec::Vec;
use blok::{BlockDev, Error, Result, SECTOR, check};
use core::cell::RefCell;

const CBW_SIG: u32 = 0x4342_5355; // "USBC"
const CSW_SIG: u32 = 0x5342_5355; // "USBS"
const CBW_LEN: usize = 31;
const CSW_LEN: usize = 13;

const CSW_PASSED: u8 = 0x00;
const CSW_FAILED: u8 = 0x01;

// Yalnızca bu sınıf kontrol istekleri gönderilir.
const REQ_GET_MAX_LUN: u8 = 0xFE;
const REQ_BULK_RESET: u8 = 0xFF;

// Yalnızca bu SCSI komutları gönderilir.
const OP_TEST_UNIT_READY: u8 = 0x00;
const OP_REQUEST_SENSE: u8 = 0x03;
const OP_INQUIRY: u8 = 0x12;
const OP_MODE_SENSE_6: u8 = 0x1A;
const OP_READ_CAPACITY_10: u8 = 0x25;
const OP_READ_10: u8 = 0x28;
const OP_WRITE_10: u8 = 0x2A;
const OP_SYNC_CACHE_10: u8 = 0x35;
const OP_MODE_SENSE_10: u8 = 0x5A;
const OP_READ_16: u8 = 0x88;
const OP_WRITE_16: u8 = 0x8A;
const OP_SERVICE_ACTION_IN_16: u8 = 0x9E;
const SA_READ_CAPACITY_16: u8 = 0x10;

// Sense anahtarları ve ek kodlar.
const SENSE_NO_SENSE: u8 = 0x00;
const SENSE_RECOVERED: u8 = 0x01;
const SENSE_NOT_READY: u8 = 0x02;
const SENSE_ILLEGAL_REQUEST: u8 = 0x05;
const SENSE_UNIT_ATTENTION: u8 = 0x06;
const SENSE_DATA_PROTECT: u8 = 0x07;
const ASC_INVALID_COMMAND: u8 = 0x20;
const ASC_INVALID_FIELD: u8 = 0x24;
const ASC_BUS_RESET: u8 = 0x29;
const ASC_MEDIUM_NOT_PRESENT: u8 = 0x3A;

const CHUNK: usize = 64 * 1024;
const CMD_TIMEOUT_MS: u32 = 5_000;
const CSW_TIMEOUT_MS: u32 = 5_000;
const IO_TIMEOUT_MS: u32 = 10_000;
const FLUSH_TIMEOUT_MS: u32 = 30_000;
const RESET_SETTLE_MS: u32 = 10;

const TUR_MAX_MS: u32 = 3_000;
const TUR_STEP_MS: u32 = 100;
const TUR_MAX_ITERS: u32 = 32;
const TUR_MAX_UA_FAST: u32 = 4;

const MAX_LUNS: u8 = 16;

/// Aktarım yönü.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Out,
    In,
}

/// Alt katmandan (USB denetleyicisinden) dönebilecek hatalar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsbError {
    Stall,
    Timeout,
    Gone,
    Other,
}

/// USB yığın depolama arayüzüne erişim. Host sürücüsü (xHCI) bunu uygular.
pub trait Bulk {
    /// Kontrol aktarımı; yön ve uzunluk `setup` paketinden belirlenir.
    fn control(&mut self, setup: [u8; 8], data: &mut [u8]) -> core::result::Result<usize, UsbError>;
    /// Bulk OUT aktarımı; gönderilen bayt sayısını döner.
    fn bulk_out(&mut self, data: &[u8], timeout_ms: u32) -> core::result::Result<usize, UsbError>;
    /// Bulk IN aktarımı; okunan bayt sayısını döner.
    fn bulk_in(&mut self, data: &mut [u8], timeout_ms: u32) -> core::result::Result<usize, UsbError>;
    /// İlgili uç noktanın duraklamasını (ENDPOINT_HALT) temizler.
    fn clear_halt(&mut self, dir: Dir) -> core::result::Result<(), UsbError>;
    fn sleep_ms(&mut self, ms: u32);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BotError {
    Gone,
    Timeout,
    Protocol,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// Komut geçti; geçerli veri baytı sayısı (yazmada `expected`).
    Ok(usize),
    /// Komut başarısız (CSW 0x01); çağıran REQUEST SENSE ister.
    CheckCondition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sense {
    key: u8,
    asc: u8,
    ascq: u8,
}

/// Gönderilecek CDB'nin izinli listede olduğunu doğrular.
fn allowed_cdb(cdb: &[u8]) -> bool {
    let Some(&op) = cdb.first() else { return false };
    match (op, cdb.len()) {
        (OP_TEST_UNIT_READY | OP_REQUEST_SENSE | OP_INQUIRY | OP_MODE_SENSE_6, 6) => true,
        (
            OP_READ_CAPACITY_10 | OP_READ_10 | OP_WRITE_10 | OP_SYNC_CACHE_10 | OP_MODE_SENSE_10,
            10,
        ) => true,
        (OP_READ_16 | OP_WRITE_16, 16) => true,
        (OP_SERVICE_ACTION_IN_16, 16) => cdb[1] & 0x1F == SA_READ_CAPACITY_16,
        _ => false,
    }
}

struct Transport<B> {
    bulk: B,
    interface: u8,
    tag: u32,
    /// Kurtarma başarısız oldu ya da aygıt çıkarıldı; bir daha komut gönderilmez.
    dead: bool,
}

impl<B: Bulk> Transport<B> {
    fn next_tag(&mut self) -> u32 {
        self.tag = self.tag.wrapping_add(1);
        if self.tag == 0 {
            self.tag = 1;
        }
        self.tag
    }

    /// GET MAX LUN; STALL tek LUN demektir.
    fn get_max_lun(&mut self) -> Option<u8> {
        let setup = [0xA1, REQ_GET_MAX_LUN, 0, 0, self.interface, 0, 1, 0];
        let mut buf = [0u8; 1];
        match self.bulk.control(setup, &mut buf) {
            Ok(1) if buf[0] < MAX_LUNS => Some(buf[0] + 1),
            Err(UsbError::Stall) => Some(1),
            _ => None,
        }
    }

    /// Reset recovery: Bulk-Only Mass Storage Reset + her iki yönde clear_halt.
    fn reset_recovery(&mut self) -> core::result::Result<(), BotError> {
        if self.dead {
            return Err(BotError::Gone);
        }
        let setup = [0x21, REQ_BULK_RESET, 0, 0, self.interface, 0, 0, 0];
        if let Err(e) = self.bulk.control(setup, &mut []) {
            self.dead = true;
            return Err(if e == UsbError::Gone { BotError::Gone } else { BotError::Protocol });
        }
        self.bulk.sleep_ms(RESET_SETTLE_MS);
        for dir in [Dir::In, Dir::Out] {
            if let Err(e) = self.bulk.clear_halt(dir) {
                self.dead = true;
                return Err(if e == UsbError::Gone { BotError::Gone } else { BotError::Protocol });
            }
        }
        Ok(())
    }

    /// CSW okur; STALL gelirse halt temizlenip CSW bir kez daha denenir.
    fn read_csw(&mut self) -> core::result::Result<[u8; CSW_LEN], BotError> {
        let mut csw = [0u8; CSW_LEN];
        match self.bulk.bulk_in(&mut csw, CSW_TIMEOUT_MS) {
            Ok(CSW_LEN) => return Ok(csw),
            Ok(_) => {
                let _ = self.reset_recovery();
                return Err(BotError::Protocol);
            }
            Err(UsbError::Gone) => {
                self.dead = true;
                return Err(BotError::Gone);
            }
            Err(UsbError::Stall) => {
                if let Err(e) = self.bulk.clear_halt(Dir::In) {
                    self.dead = true;
                    return Err(if e == UsbError::Gone { BotError::Gone } else { BotError::Protocol });
                }
            }
            Err(UsbError::Timeout) => {
                let _ = self.reset_recovery();
                return Err(BotError::Timeout);
            }
            Err(UsbError::Other) => {
                let _ = self.reset_recovery();
                return Err(BotError::Protocol);
            }
        }

        // STALL sonrası tek CSW denemesi.
        match self.bulk.bulk_in(&mut csw, CSW_TIMEOUT_MS) {
            Ok(CSW_LEN) => Ok(csw),
            Err(UsbError::Gone) => {
                self.dead = true;
                Err(BotError::Gone)
            }
            Err(UsbError::Timeout) => {
                let _ = self.reset_recovery();
                Err(BotError::Timeout)
            }
            _ => {
                let _ = self.reset_recovery();
                Err(BotError::Protocol)
            }
        }
    }

    /// Tek BOT komutu çalıştırır: CBW -> isteğe bağlı veri fazı -> CSW.
    fn exec(
        &mut self,
        lun: u8,
        cdb: &[u8],
        dir: Dir,
        data_in: Option<&mut [u8]>,
        data_out: Option<&[u8]>,
        timeout_ms: u32,
    ) -> core::result::Result<Outcome, BotError> {
        if self.dead {
            return Err(BotError::Gone);
        }
        if lun >= MAX_LUNS || !allowed_cdb(cdb) {
            return Err(BotError::Protocol);
        }
        let expected = match (dir, &data_in, &data_out) {
            (Dir::In, Some(b), None) => b.len(),
            (Dir::Out, None, Some(b)) => b.len(),
            (_, None, None) => 0,
            _ => return Err(BotError::Protocol),
        };
        let expected_u32 = u32::try_from(expected).map_err(|_| BotError::Protocol)?;

        let tag = self.next_tag();
        let mut cbw = [0u8; CBW_LEN];
        cbw[0..4].copy_from_slice(&CBW_SIG.to_le_bytes());
        cbw[4..8].copy_from_slice(&tag.to_le_bytes());
        cbw[8..12].copy_from_slice(&expected_u32.to_le_bytes());
        cbw[12] = if dir == Dir::In && expected > 0 { 0x80 } else { 0x00 };
        cbw[13] = lun & 0x0F;
        cbw[14] = cdb.len() as u8;
        cbw[15..15 + cdb.len()].copy_from_slice(cdb);

        // 1. CBW gönderimi.
        match self.bulk.bulk_out(&cbw, CMD_TIMEOUT_MS) {
            Ok(CBW_LEN) => {}
            Err(UsbError::Gone) => {
                self.dead = true;
                return Err(BotError::Gone);
            }
            Err(UsbError::Timeout) => {
                let _ = self.reset_recovery();
                return Err(BotError::Timeout);
            }
            _ => {
                let _ = self.reset_recovery();
                return Err(BotError::Protocol);
            }
        }

        // 2. Veri fazı.
        let mut transferred = 0usize;
        let mut data_stalled = false;
        if let Some(buf) = data_in {
            if !buf.is_empty() {
                match self.bulk.bulk_in(buf, timeout_ms) {
                    Ok(n) if n <= expected => transferred = n,
                    Ok(_) => {
                        let _ = self.reset_recovery();
                        return Err(BotError::Protocol);
                    }
                    Err(UsbError::Stall) => {
                        data_stalled = true;
                        if let Err(e) = self.bulk.clear_halt(Dir::In) {
                            self.dead = true;
                            return Err(if e == UsbError::Gone { BotError::Gone } else { BotError::Protocol });
                        }
                    }
                    Err(UsbError::Gone) => {
                        self.dead = true;
                        return Err(BotError::Gone);
                    }
                    Err(UsbError::Timeout) => {
                        let _ = self.reset_recovery();
                        return Err(BotError::Timeout);
                    }
                    Err(UsbError::Other) => {
                        let _ = self.reset_recovery();
                        return Err(BotError::Protocol);
                    }
                }
            }
        } else if let Some(buf) = data_out
            && !buf.is_empty()
        {
            match self.bulk.bulk_out(buf, timeout_ms) {
                Ok(n) if n == expected => transferred = n,
                Err(UsbError::Stall) => {
                    data_stalled = true;
                    if let Err(e) = self.bulk.clear_halt(Dir::Out) {
                        self.dead = true;
                        return Err(if e == UsbError::Gone { BotError::Gone } else { BotError::Protocol });
                    }
                }
                Err(UsbError::Gone) => {
                    self.dead = true;
                    return Err(BotError::Gone);
                }
                Err(UsbError::Timeout) => {
                    let _ = self.reset_recovery();
                    return Err(BotError::Timeout);
                }
                _ => {
                    let _ = self.reset_recovery();
                    return Err(BotError::Protocol);
                }
            }
        }

        // 3. CSW doğrulama.
        let csw = self.read_csw()?;
        let sig = u32::from_le_bytes([csw[0], csw[1], csw[2], csw[3]]);
        let csw_tag = u32::from_le_bytes([csw[4], csw[5], csw[6], csw[7]]);
        let residue = u32::from_le_bytes([csw[8], csw[9], csw[10], csw[11]]) as usize;
        let status = csw[12];

        if sig != CSW_SIG || csw_tag != tag {
            let _ = self.reset_recovery();
            return Err(BotError::Protocol);
        }

        match status {
            CSW_PASSED => {
                if residue > expected {
                    let _ = self.reset_recovery();
                    return Err(BotError::Protocol);
                }
                if data_stalled {
                    if residue != expected {
                        let _ = self.reset_recovery();
                    }
                    return Err(BotError::Protocol);
                }
                if dir == Dir::Out && expected > 0 {
                    // Yazmada en küçük şüphe hatadır.
                    if transferred != expected || residue != 0 {
                        if transferred.saturating_add(residue) != expected {
                            let _ = self.reset_recovery();
                        }
                        return Err(BotError::Protocol);
                    }
                    return Ok(Outcome::Ok(expected));
                }
                // Kısa yanıtta kalanı 0 bildiren bellekler var; geçerli veri ikisinin küçüğüdür ve
                // çağıran tam boyu ayrıca denetler.
                Ok(Outcome::Ok(transferred.min(expected - residue)))
            }
            CSW_FAILED => {
                if residue > expected {
                    let _ = self.reset_recovery();
                    return Err(BotError::Protocol);
                }
                Ok(Outcome::CheckCondition)
            }
            // Faz hatası (0x02) ya da bilinmeyen durum.
            _ => {
                let _ = self.reset_recovery();
                Err(BotError::Protocol)
            }
        }
    }

    fn cmd_none(&mut self, lun: u8, cdb: &[u8], timeout_ms: u32) -> core::result::Result<Outcome, BotError> {
        self.exec(lun, cdb, Dir::Out, None, None, timeout_ms)
    }

    fn cmd_in(
        &mut self,
        lun: u8,
        cdb: &[u8],
        buf: &mut [u8],
        timeout_ms: u32,
    ) -> core::result::Result<Outcome, BotError> {
        self.exec(lun, cdb, Dir::In, Some(buf), None, timeout_ms)
    }

    fn cmd_out(
        &mut self,
        lun: u8,
        cdb: &[u8],
        buf: &[u8],
        timeout_ms: u32,
    ) -> core::result::Result<Outcome, BotError> {
        self.exec(lun, cdb, Dir::Out, None, Some(buf), timeout_ms)
    }

    fn request_sense(&mut self, lun: u8) -> core::result::Result<Option<Sense>, BotError> {
        let mut buf = [0u8; 18];
        let cdb = [OP_REQUEST_SENSE, 0, 0, 0, buf.len() as u8, 0];
        match self.cmd_in(lun, &cdb, &mut buf, CMD_TIMEOUT_MS)? {
            Outcome::Ok(n) => Ok(parse_sense(&buf[..n])),
            Outcome::CheckCondition => Ok(None),
        }
    }

    /// INQUIRY: yalnız bağlı ve doğrudan erişimli (tür 0) aygıtlar kabul edilir.
    fn inquiry(&mut self, lun: u8) -> bool {
        let mut buf = [0u8; 36];
        let cdb = [OP_INQUIRY, 0, 0, 0, buf.len() as u8, 0];
        match self.cmd_in(lun, &cdb, &mut buf, CMD_TIMEOUT_MS) {
            Ok(Outcome::Ok(n)) if n >= 5 => {
                let qualifier = buf[0] >> 5;
                let dev_type = buf[0] & 0x1F;
                qualifier == 0 && dev_type == 0
            }
            _ => false,
        }
    }

    /// TEST UNIT READY: en çok yaklaşık 3 sn bekler; "medium not present" hemen atlanır.
    fn wait_ready(&mut self, lun: u8) -> bool {
        let cdb = [OP_TEST_UNIT_READY; 6];
        let mut waited_ms = 0u32;
        let mut ua_fast = 0u32;
        for _ in 0..TUR_MAX_ITERS {
            if self.dead {
                return false;
            }
            match self.cmd_none(lun, &cdb, CMD_TIMEOUT_MS) {
                Ok(Outcome::Ok(_)) => return true,
                Ok(Outcome::CheckCondition) => match self.request_sense(lun) {
                    Ok(Some(s)) if s.key == SENSE_NOT_READY && s.asc == ASC_MEDIUM_NOT_PRESENT => {
                        return false;
                    }
                    Ok(Some(s)) if s.key == SENSE_UNIT_ATTENTION => {
                        ua_fast += 1;
                        if ua_fast <= TUR_MAX_UA_FAST {
                            continue;
                        }
                    }
                    Ok(Some(s))
                        if !matches!(s.key, SENSE_NO_SENSE | SENSE_RECOVERED | SENSE_NOT_READY) =>
                    {
                        return false;
                    }
                    Err(BotError::Gone) => return false,
                    _ if self.dead => return false,
                    _ => {}
                },
                Err(BotError::Gone) => return false,
                _ if self.dead => return false,
                _ => {}
            }
            if waited_ms >= TUR_MAX_MS {
                break;
            }
            self.bulk.sleep_ms(TUR_STEP_MS);
            waited_ms = waited_ms.saturating_add(TUR_STEP_MS);
        }
        false
    }

    /// READ CAPACITY 10 (gerekirse 16): (512'lik sektör sayısı, blok boyu).
    fn read_capacity(&mut self, lun: u8) -> Option<(u64, u32)> {
        let mut cap10 = [0u8; 8];
        let cdb10 = [OP_READ_CAPACITY_10, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let (blocks, block_size) = match self.cmd_in(lun, &cdb10, &mut cap10, CMD_TIMEOUT_MS) {
            Ok(Outcome::Ok(8)) => {
                let last_lba = u32::from_be_bytes([cap10[0], cap10[1], cap10[2], cap10[3]]);
                let bs = u32::from_be_bytes([cap10[4], cap10[5], cap10[6], cap10[7]]);
                if last_lba == u32::MAX {
                    self.read_capacity_16(lun)?
                } else {
                    (u64::from(last_lba) + 1, bs)
                }
            }
            Ok(Outcome::CheckCondition) => {
                let _ = self.request_sense(lun);
                return None;
            }
            _ => return None,
        };
        if block_size != 512 && block_size != 4096 {
            return None;
        }
        let per_block = u64::from(block_size / SECTOR as u32);
        let sectors = blocks.checked_mul(per_block)?;
        (sectors > 0).then_some((sectors, block_size))
    }

    fn read_capacity_16(&mut self, lun: u8) -> Option<(u64, u32)> {
        let mut cap16 = [0u8; 32];
        let mut cdb16 = [0u8; 16];
        cdb16[0] = OP_SERVICE_ACTION_IN_16;
        cdb16[1] = SA_READ_CAPACITY_16;
        cdb16[13] = cap16.len() as u8;
        match self.cmd_in(lun, &cdb16, &mut cap16, CMD_TIMEOUT_MS) {
            Ok(Outcome::Ok(n)) if n >= 12 => {
                // Koruma bilgisi (PROT_EN) etkinse atlanır.
                if n >= 13 && cap16[12] & 1 != 0 {
                    return None;
                }
                let last_lba = u64::from_be_bytes(cap16[0..8].try_into().ok()?);
                let bs = u32::from_be_bytes(cap16[8..12].try_into().ok()?);
                let blocks = last_lba.checked_add(1)?;
                Some((blocks, bs))
            }
            Ok(Outcome::CheckCondition) => {
                let _ = self.request_sense(lun);
                None
            }
            _ => None,
        }
    }

    /// MODE SENSE (6, gerekirse 10): yazma koruma (WP) biti. Yanıt alınamazsa false döner.
    fn is_write_protected(&mut self, lun: u8) -> bool {
        let mut buf6 = [0u8; 4];
        let cdb6 = [OP_MODE_SENSE_6, 0, 0x3F, 0, buf6.len() as u8, 0];
        match self.cmd_in(lun, &cdb6, &mut buf6, CMD_TIMEOUT_MS) {
            Ok(Outcome::Ok(n)) if n >= 4 => return buf6[2] & 0x80 != 0,
            Ok(Outcome::CheckCondition) => match self.request_sense(lun) {
                Ok(Some(s)) if s.key == SENSE_ILLEGAL_REQUEST => {}
                _ => return false,
            },
            _ => return false,
        }

        if self.dead {
            return false;
        }
        let mut buf10 = [0u8; 8];
        let mut cdb10 = [0u8; 10];
        cdb10[0] = OP_MODE_SENSE_10;
        cdb10[2] = 0x3F;
        cdb10[8] = buf10.len() as u8;
        match self.cmd_in(lun, &cdb10, &mut buf10, CMD_TIMEOUT_MS) {
            Ok(Outcome::Ok(n)) if n >= 8 => buf10[3] & 0x80 != 0,
            Ok(Outcome::CheckCondition) => {
                let _ = self.request_sense(lun);
                false
            }
            _ => false,
        }
    }
}

fn parse_sense(buf: &[u8]) -> Option<Sense> {
    let code = *buf.first()? & 0x7F;
    match code {
        0x70 | 0x71 => {
            let key = *buf.get(2)? & 0x0F;
            let asc = buf.get(12).copied().unwrap_or(0);
            let ascq = buf.get(13).copied().unwrap_or(0);
            Some(Sense { key, asc, ascq })
        }
        0x72 | 0x73 => {
            let key = *buf.get(1)? & 0x0F;
            let asc = buf.get(2).copied().unwrap_or(0);
            let ascq = buf.get(3).copied().unwrap_or(0);
            Some(Sense { key, asc, ascq })
        }
        _ => None,
    }
}

fn build_rw_cdb(is_write: bool, lba: u64, blocks: u32) -> ([u8; 16], usize) {
    let fits_10 = u16::try_from(blocks).is_ok()
        && lba
            .checked_add(u64::from(blocks.saturating_sub(1)))
            .is_some_and(|end| end <= u32::MAX as u64);
    let mut cdb = [0u8; 16];
    if fits_10 {
        cdb[0] = if is_write { OP_WRITE_10 } else { OP_READ_10 };
        cdb[2..6].copy_from_slice(&(lba as u32).to_be_bytes());
        cdb[7..9].copy_from_slice(&(blocks as u16).to_be_bytes());
        (cdb, 10)
    } else {
        cdb[0] = if is_write { OP_WRITE_16 } else { OP_READ_16 };
        cdb[2..10].copy_from_slice(&lba.to_be_bytes());
        cdb[10..14].copy_from_slice(&blocks.to_be_bytes());
        (cdb, 16)
    }
}

/// Bir USB yığın depolama LUN'u. [`BlockDev`] uygular (512 baytlık sektör arayüzü).
pub struct Lun<B> {
    transport: Rc<RefCell<Transport<B>>>,
    lun: u8,
    sectors: u64,
    block_size: u32,
    per_block: u64,
    read_only: bool,
    /// Birim uyarısı / ortam değişimi / çıkarma: bir daha kullanılmaz.
    dead: bool,
    /// Başarısız bir flush'tan sonra sonraki flush da hata verir.
    flush_failed: bool,
    /// 4K hizasız okumalar için yeniden kullanılan tampon.
    scratch: Vec<u8>,
}

impl<B> Lun<B> {
    pub fn lun(&self) -> u8 {
        self.lun
    }

    pub fn block_size(&self) -> u32 {
        self.block_size
    }

    pub fn read_only(&self) -> bool {
        self.read_only
    }
}

fn apply_sense(dead: &mut bool, read_only: &mut bool, transport_dead: &mut bool, sense: Option<Sense>) {
    let Some(s) = sense else { return };
    if s.key == SENSE_UNIT_ATTENTION {
        if s.asc == ASC_BUS_RESET {
            *transport_dead = true;
        }
        *dead = true;
    } else if s.key == SENSE_NOT_READY && s.asc == ASC_MEDIUM_NOT_PRESENT {
        *dead = true;
    } else if s.key == SENSE_DATA_PROTECT {
        *read_only = true;
    }
}

impl<B: Bulk> Lun<B> {
    /// `first_block`dan başlayarak `buf.len()` bayt okur. Hata olursa kurtarmadan sonra en çok bir kez yineler.
    fn read_blocks(&mut self, first_block: u64, buf: &mut [u8]) -> Result<()> {
        let num_blocks = (buf.len() / self.block_size as usize) as u32;
        let (cdb, len) = build_rw_cdb(false, first_block, num_blocks);
        for attempt in 0..2 {
            let mut t = self.transport.borrow_mut();
            if self.dead || t.dead {
                return Err(Error::Io);
            }
            match t.cmd_in(self.lun, &cdb[..len], buf, IO_TIMEOUT_MS) {
                Ok(Outcome::Ok(n)) if n == buf.len() => return Ok(()),
                Ok(Outcome::Ok(_)) => {
                    if attempt == 1 || t.dead {
                        return Err(Error::Io);
                    }
                }
                Ok(Outcome::CheckCondition) => match t.request_sense(self.lun) {
                    Ok(sense) => {
                        apply_sense(&mut self.dead, &mut self.read_only, &mut t.dead, sense);
                        if self.dead || t.dead || attempt == 1 {
                            return Err(Error::Io);
                        }
                    }
                    Err(BotError::Gone) => {
                        self.dead = true;
                        return Err(Error::Io);
                    }
                    Err(_) if t.dead || attempt == 1 => return Err(Error::Io),
                    Err(_) => {}
                },
                Err(BotError::Gone) => {
                    self.dead = true;
                    return Err(Error::Io);
                }
                Err(_) if t.dead || attempt == 1 => return Err(Error::Io),
                Err(_) => {}
            }
        }
        Err(Error::Io)
    }

    /// `first_block`dan başlayarak `buf` yazar. Hiçbir koşulda körü körüne yinelenmez.
    fn write_blocks(&mut self, first_block: u64, buf: &[u8]) -> Result<()> {
        let num_blocks = (buf.len() / self.block_size as usize) as u32;
        let (cdb, len) = build_rw_cdb(true, first_block, num_blocks);
        let mut t = self.transport.borrow_mut();
        if self.dead || t.dead || self.read_only {
            return Err(Error::Io);
        }
        match t.cmd_out(self.lun, &cdb[..len], buf, IO_TIMEOUT_MS) {
            Ok(Outcome::Ok(n)) if n == buf.len() => Ok(()),
            Ok(Outcome::CheckCondition) => {
                match t.request_sense(self.lun) {
                    Ok(sense) => {
                        apply_sense(&mut self.dead, &mut self.read_only, &mut t.dead, sense);
                    }
                    Err(BotError::Gone) => self.dead = true,
                    Err(_) => {}
                }
                Err(Error::Io)
            }
            Err(BotError::Gone) => {
                self.dead = true;
                Err(Error::Io)
            }
            _ => Err(Error::Io),
        }
    }
}

impl<B: Bulk> BlockDev for Lun<B> {
    fn sectors(&self) -> u64 {
        self.sectors
    }

    fn read(&mut self, lba: u64, mut buf: &mut [u8]) -> Result<()> {
        check(self.sectors, lba, buf.len())?;
        if self.dead || self.transport.borrow().dead {
            return Err(Error::Io);
        }
        let mut at = lba;
        while !buf.is_empty() {
            let skip = at % self.per_block;
            let count = ((buf.len() / SECTOR) as u64).min((CHUNK / SECTOR) as u64 - skip);
            let first = at / self.per_block;
            let blocks = (at + count).div_ceil(self.per_block) - first;
            let transfer_bytes = (blocks * self.per_block) as usize * SECTOR;
            let (now, rest) = buf.split_at_mut(count as usize * SECTOR);
            if skip == 0 && now.len() == transfer_bytes {
                self.read_blocks(first, now)?;
            } else {
                let mut scratch = core::mem::take(&mut self.scratch);
                if scratch.len() < transfer_bytes {
                    scratch.resize(transfer_bytes, 0);
                }
                let r = self.read_blocks(first, &mut scratch[..transfer_bytes]);
                if r.is_ok() {
                    let from = skip as usize * SECTOR;
                    now.copy_from_slice(&scratch[from..from + now.len()]);
                }
                self.scratch = scratch;
                r?;
            }
            buf = rest;
            at += count;
        }
        Ok(())
    }

    fn write(&mut self, lba: u64, buf: &[u8]) -> Result<()> {
        check(self.sectors, lba, buf.len())?;
        if self.per_block > 1
            && (!lba.is_multiple_of(self.per_block)
                || !buf.len().is_multiple_of(self.block_size as usize))
        {
            return Err(Error::Align);
        }
        if self.dead || self.read_only || self.transport.borrow().dead {
            return Err(Error::Io);
        }
        let mut at = lba;
        for chunk in buf.chunks(CHUNK) {
            self.write_blocks(at / self.per_block, chunk)?;
            at += (chunk.len() / SECTOR) as u64;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<()> {
        if self.dead || self.flush_failed || self.transport.borrow().dead {
            return Err(Error::Io);
        }
        if self.read_only {
            return Ok(());
        }
        // LBA 0, blok sayısı 0: bütün ortam.
        let cdb = [OP_SYNC_CACHE_10, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let mut t = self.transport.borrow_mut();
        let ok = match t.cmd_none(self.lun, &cdb, FLUSH_TIMEOUT_MS) {
            Ok(Outcome::Ok(_)) => true,
            Ok(Outcome::CheckCondition) => match t.request_sense(self.lun) {
                // Birçok USB bellek SYNCHRONIZE CACHE komutunu tanımaz; Linux da bu ikisini hata saymaz.
                Ok(Some(s))
                    if s.key == SENSE_ILLEGAL_REQUEST
                        && matches!(s.asc, ASC_INVALID_COMMAND | ASC_INVALID_FIELD) =>
                {
                    true
                }
                Ok(sense) => {
                    apply_sense(&mut self.dead, &mut self.read_only, &mut t.dead, sense);
                    false
                }
                Err(BotError::Gone) => {
                    self.dead = true;
                    false
                }
                Err(_) => false,
            },
            Err(BotError::Gone) => {
                self.dead = true;
                false
            }
            Err(_) => false,
        };
        if !ok {
            self.flush_failed = true;
            return Err(Error::Io);
        }
        Ok(())
    }
}

/// Bir USB yığın depolama arayüzünü yoklar ve kullanılabilir LUN'ları döner.
pub fn probe<B: Bulk>(bulk: B, interface: u8) -> Vec<Lun<B>> {
    let mut t = Transport { bulk, interface, tag: 0, dead: false };
    let Some(lun_count) = t.get_max_lun() else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for lun in 0..lun_count {
        if t.dead {
            return Vec::new();
        }
        if !t.inquiry(lun) {
            continue;
        }
        if !t.wait_ready(lun) {
            continue;
        }
        let Some((sectors, block_size)) = t.read_capacity(lun) else {
            continue;
        };
        let read_only = t.is_write_protected(lun);
        if t.dead {
            return Vec::new();
        }
        found.push((lun, sectors, block_size, read_only));
    }
    let transport = Rc::new(RefCell::new(t));
    found
        .into_iter()
        .map(|(lun, sectors, block_size, read_only)| Lun {
            transport: transport.clone(),
            lun,
            sectors,
            block_size,
            per_block: u64::from(block_size / SECTOR as u32),
            read_only,
            dead: false,
            flush_failed: false,
            scratch: Vec::new(),
        })
        .collect()
}
