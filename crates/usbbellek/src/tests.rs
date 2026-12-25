use super::*;
use alloc::collections::{BTreeMap, VecDeque};
use alloc::vec;
use alloc::vec::Vec;

#[derive(Debug, Clone)]
enum Fault {
    /// CBW bulk_out hatası.
    Cbw(UsbError),
    /// Veri fazında bulk_in/bulk_out hatası.
    Data(UsbError),
    /// Veri fazında kısa dönüş (ör. kısa okuma) ve CSW residue değeri.
    ShortIn { len: usize, residue: u32, status: u8 },
    /// Veri fazında kısa bulk_out dönüşü.
    ShortOut(usize),
    /// Veri fazında CSW'ye geçmeden önce belirli residue ile Passed/Failed dön.
    DataStallCsw { status: u8, residue: u32 },
    /// İlk CSW bulk_in hatası (stall kurtarma ve çift stall sınaması).
    CswOnce(UsbError),
    /// İlk ve ikinci CSW bulk_in hatası.
    CswAlways(UsbError),
    /// Kısa CSW.
    ShortCsw(usize),
    /// Bozuk CSW (imza, etiket, residue, durum).
    BadCsw { sig: u32, tag: u32, residue: u32, status: u8 },
    /// Check Condition + belirli sense.
    Sense { key: u8, asc: u8, ascq: u8 },
    /// Sıradaki komutun CSW'sini başarılı ama sıfırdan farklı residue ile döndür.
    BadResidue(u32),
}

struct FakeLun {
    dev_type: u8,
    qualifier: u8,
    block_size: u32,
    blocks: u64,
    /// > 2 TB sınamaları için seyrek bellek; küçük disklerde bile aynı yapı.
    data: BTreeMap<u64, Vec<u8>>,
    /// Küçük disklerde READ CAPACITY (10)'un 0xFFFFFFFF dönmesini zorla.
    force_cap16: bool,
    cap16_last_override: Option<u64>,
    prot_en: bool,
    write_protected: bool,
    /// None: normal, Some(true): MS6 illegal -> MS10 çalışır, Some(false): ikisi de başarısız.
    mode_sense_mode: ModeSenseMode,
    /// Empty card reader: TUR sürekli 0x02/0x3A döner.
    empty: bool,
    /// Kaç kez TUR NOT READY (0x04/0x01) dönsün.
    not_ready_left: u32,
    /// İlk TUR'da UNIT ATTENTION (0x06/0x29) dönsün.
    initial_ua: bool,
    /// SYNCHRONIZE CACHE davranışı.
    sync_behavior: SyncBehavior,
    sense: Sense,
    write_count: usize,
    read_count: usize,
    sync_count: usize,
}

#[derive(Clone, Copy)]
enum ModeSenseMode {
    Normal,
    Only10,
    FailAll,
}

#[derive(Clone, Copy)]
enum SyncBehavior {
    Ok,
    InvalidCommand,
    MediumError,
}

impl FakeLun {
    fn disk_512(sectors: u64) -> Self {
        Self::new(512, sectors)
    }

    fn disk_4k(blocks: u64) -> Self {
        Self::new(4096, blocks)
    }

    fn new(block_size: u32, blocks: u64) -> Self {
        Self {
            dev_type: 0,
            qualifier: 0,
            block_size,
            blocks,
            data: BTreeMap::new(),
            force_cap16: false,
            cap16_last_override: None,
            prot_en: false,
            write_protected: false,
            mode_sense_mode: ModeSenseMode::Normal,
            empty: false,
            not_ready_left: 0,
            initial_ua: false,
            sync_behavior: SyncBehavior::Ok,
            sense: Sense { key: 0, asc: 0, ascq: 0 },
            write_count: 0,
            read_count: 0,
            sync_count: 0,
        }
    }

    fn fill_pattern(&mut self, block: u64, seed: u8) {
        let mut b = vec![0u8; self.block_size as usize];
        for (i, byte) in b.iter_mut().enumerate() {
            *byte = seed.wrapping_add((block as u8).wrapping_mul(31)).wrapping_add(i as u8);
        }
        self.data.insert(block, b);
    }

    fn read_block(&self, block: u64, out: &mut [u8]) {
        if let Some(b) = self.data.get(&block) {
            out.copy_from_slice(b);
        } else {
            out.fill(0);
        }
    }

    fn write_block(&mut self, block: u64, src: &[u8]) {
        self.data.insert(block, src.to_vec());
    }
}

struct Pending {
    tag: u32,
    lun: u8,
    op: u8,
    expected: usize,
    dir_in: bool,
    cdb: [u8; 16],
    fault: Option<Fault>,
    in_data: Vec<u8>,
    in_sent: bool,
    out_recv: Vec<u8>,
    csw_ready: bool,
    csw: [u8; 13],
    csw_attempts: u32,
}

struct SharedState {
    luns: Vec<FakeLun>,
    get_max_lun_result: core::result::Result<Vec<u8>, UsbError>,
    reset_err: Option<UsbError>,
    clear_halt_in_err: Option<UsbError>,
    clear_halt_out_err: Option<UsbError>,
    faults: VecDeque<Fault>,
    opcodes_sent: Vec<u8>,
    control_reqs_sent: Vec<(u8, u8)>,
    max_data_transfer: usize,
    resets: usize,
    clear_halts: Vec<Dir>,
    slept_ms: u32,
    tx_after_dead: usize,
    pending: Option<Pending>,
    dead: bool,
    interface: u8,
    csw_override_len: Option<usize>,
    last_rw_opcodes: Vec<u8>,
    /// Bir hata enjekte edildikten sonra gelen çağrıları saymak için.
    total_cbws: usize,
}

struct MockBulk(Rc<RefCell<SharedState>>);

impl MockBulk {
    fn new(luns: Vec<FakeLun>) -> (Self, Rc<RefCell<SharedState>>) {
        let state = Rc::new(RefCell::new(SharedState {
            get_max_lun_result: Ok(vec![luns.len().saturating_sub(1) as u8]),
            luns,
            reset_err: None,
            clear_halt_in_err: None,
            clear_halt_out_err: None,
            faults: VecDeque::new(),
            opcodes_sent: Vec::new(),
            control_reqs_sent: Vec::new(),
            max_data_transfer: 0,
            resets: 0,
            clear_halts: Vec::new(),
            slept_ms: 0,
            tx_after_dead: 0,
            pending: None,
            dead: false,
            interface: 0,
            csw_override_len: None,
            last_rw_opcodes: Vec::new(),
            total_cbws: 0,
        }));
        (Self(state.clone()), state)
    }
}

fn is_strictly_allowed_opcode(cdb: &[u8]) -> bool {
    let op = cdb[0];
    match op {
        0x00 | 0x03 | 0x12 | 0x1A => cdb.len() == 6,
        0x25 | 0x28 | 0x2A | 0x35 | 0x5A => cdb.len() == 10,
        0x88 | 0x8A => cdb.len() == 16,
        0x9E => cdb.len() == 16 && (cdb[1] & 0x1F) == 0x10,
        _ => false,
    }
}

fn make_sense_bytes(s: Sense) -> Vec<u8> {
    let mut b = vec![0u8; 18];
    b[0] = 0x70;
    b[2] = s.key;
    b[7] = 10;
    b[12] = s.asc;
    b[13] = s.ascq;
    b
}

fn make_csw(tag: u32, residue: u32, status: u8) -> [u8; 13] {
    let mut csw = [0u8; 13];
    csw[0..4].copy_from_slice(&CSW_SIG.to_le_bytes());
    csw[4..8].copy_from_slice(&tag.to_le_bytes());
    csw[8..12].copy_from_slice(&residue.to_le_bytes());
    csw[12] = status;
    csw
}

impl SharedState {
    fn execute_command(&mut self, p: &mut Pending) {
        let lun_idx = p.lun as usize;
        let op = p.op;
        if matches!(op, 0x28 | 0x2A | 0x88 | 0x8A) {
            self.last_rw_opcodes.push(op);
        }
        if let Some(Fault::Sense { key, asc, ascq }) = p.fault {
            if let Some(l) = self.luns.get_mut(lun_idx) {
                l.sense = Sense { key, asc, ascq };
            }
            p.csw = make_csw(p.tag, p.expected as u32, 0x01);
            p.in_data.clear();
            p.csw_ready = true;
            return;
        }
        let Some(l) = self.luns.get_mut(lun_idx) else {
            p.csw = make_csw(p.tag, p.expected as u32, 0x01);
            p.csw_ready = true;
            return;
        };

        match op {
            0x12 => {
                // INQUIRY
                let mut b = vec![0u8; 36];
                b[0] = (l.qualifier << 5) | (l.dev_type & 0x1F);
                b[1] = 0x80; // RMB
                b[2] = 0x05; // SPC-3
                b[3] = 0x02;
                b[4] = 31;
                b[8..16].copy_from_slice(b"RUSTTMPL");
                b[16..32].copy_from_slice(b"MOCK USB STICK  ");
                b[32..36].copy_from_slice(b"0001");
                b.truncate(p.expected);
                p.in_data = b;
                p.csw = make_csw(p.tag, 0, 0x00);
            }
            0x00 => {
                // TEST UNIT READY
                if l.initial_ua {
                    l.initial_ua = false;
                    l.sense = Sense { key: 0x06, asc: 0x29, ascq: 0x00 };
                    p.csw = make_csw(p.tag, 0, 0x01);
                } else if l.empty {
                    l.sense = Sense { key: 0x02, asc: 0x3A, ascq: 0x00 };
                    p.csw = make_csw(p.tag, 0, 0x01);
                } else if l.not_ready_left > 0 {
                    l.not_ready_left -= 1;
                    l.sense = Sense { key: 0x02, asc: 0x04, ascq: 0x01 };
                    p.csw = make_csw(p.tag, 0, 0x01);
                } else {
                    p.csw = make_csw(p.tag, 0, 0x00);
                }
            }
            0x03 => {
                // REQUEST SENSE
                let mut b = make_sense_bytes(l.sense);
                b.truncate(p.expected);
                l.sense = Sense { key: 0, asc: 0, ascq: 0 };
                p.in_data = b;
                p.csw = make_csw(p.tag, 0, 0x00);
            }
            0x25 => {
                // READ CAPACITY (10)
                let mut b = vec![0u8; 8];
                let last = if l.force_cap16 || l.blocks.saturating_sub(1) >= u32::MAX as u64 {
                    u32::MAX
                } else {
                    l.blocks.saturating_sub(1) as u32
                };
                b[0..4].copy_from_slice(&last.to_be_bytes());
                b[4..8].copy_from_slice(&l.block_size.to_be_bytes());
                p.in_data = b;
                p.csw = make_csw(p.tag, 0, 0x00);
            }
            0x9E => {
                // READ CAPACITY (16)
                assert_eq!(p.cdb[1] & 0x1F, 0x10);
                let mut b = vec![0u8; 32];
                let last = l.cap16_last_override.unwrap_or_else(|| l.blocks.saturating_sub(1));
                b[0..8].copy_from_slice(&last.to_be_bytes());
                b[8..12].copy_from_slice(&l.block_size.to_be_bytes());
                if l.prot_en {
                    b[12] = 0x01;
                }
                b.truncate(p.expected);
                p.in_data = b;
                p.csw = make_csw(p.tag, 0, 0x00);
            }
            0x1A => {
                // MODE SENSE (6)
                match l.mode_sense_mode {
                    ModeSenseMode::Normal => {
                        let mut b = vec![0u8; 4];
                        b[0] = 3;
                        if l.write_protected {
                            b[2] = 0x80;
                        }
                        p.in_data = b;
                        p.csw = make_csw(p.tag, 0, 0x00);
                    }
                    ModeSenseMode::Only10 | ModeSenseMode::FailAll => {
                        l.sense = Sense { key: 0x05, asc: 0x20, ascq: 0x00 };
                        p.csw = make_csw(p.tag, p.expected as u32, 0x01);
                    }
                }
            }
            0x5A => {
                // MODE SENSE (10)
                match l.mode_sense_mode {
                    ModeSenseMode::Normal | ModeSenseMode::Only10 => {
                        let mut b = vec![0u8; 8];
                        b[1] = 6;
                        if l.write_protected {
                            b[3] = 0x80;
                        }
                        p.in_data = b;
                        p.csw = make_csw(p.tag, 0, 0x00);
                    }
                    ModeSenseMode::FailAll => {
                        l.sense = Sense { key: 0x05, asc: 0x20, ascq: 0x00 };
                        p.csw = make_csw(p.tag, p.expected as u32, 0x01);
                    }
                }
            }
            0x28 | 0x88 => {
                // READ (10) / READ (16)
                l.read_count += 1;
                let (lba, count) = if op == 0x28 {
                    (
                        u32::from_be_bytes(p.cdb[2..6].try_into().unwrap()) as u64,
                        u16::from_be_bytes(p.cdb[7..9].try_into().unwrap()) as u64,
                    )
                } else {
                    (
                        u64::from_be_bytes(p.cdb[2..10].try_into().unwrap()),
                        u32::from_be_bytes(p.cdb[10..14].try_into().unwrap()) as u64,
                    )
                };
                assert_eq!(count as usize * l.block_size as usize, p.expected);
                let mut out = vec![0u8; p.expected];
                for i in 0..count {
                    let at = i as usize * l.block_size as usize;
                    l.read_block(lba + i, &mut out[at..at + l.block_size as usize]);
                }
                p.in_data = out;
                p.csw = make_csw(p.tag, 0, 0x00);
            }
            0x2A | 0x8A => {
                // WRITE (10) / WRITE (16)
                l.write_count += 1;
                let (lba, count) = if op == 0x2A {
                    (
                        u32::from_be_bytes(p.cdb[2..6].try_into().unwrap()) as u64,
                        u16::from_be_bytes(p.cdb[7..9].try_into().unwrap()) as u64,
                    )
                } else {
                    (
                        u64::from_be_bytes(p.cdb[2..10].try_into().unwrap()),
                        u32::from_be_bytes(p.cdb[10..14].try_into().unwrap()) as u64,
                    )
                };
                assert_eq!(count as usize * l.block_size as usize, p.expected);
                if p.out_recv.len() == p.expected {
                    for i in 0..count {
                        let at = i as usize * l.block_size as usize;
                        l.write_block(lba + i, &p.out_recv[at..at + l.block_size as usize]);
                    }
                    p.csw = make_csw(p.tag, 0, 0x00);
                } else {
                    p.csw = make_csw(p.tag, (p.expected - p.out_recv.len()) as u32, 0x01);
                }
            }
            0x35 => {
                // SYNCHRONIZE CACHE (10)
                l.sync_count += 1;
                assert_eq!(p.cdb[1..10], [0; 9], "bütün ortam: LBA 0, sayı 0, IMMED 0");
                match l.sync_behavior {
                    SyncBehavior::Ok => p.csw = make_csw(p.tag, 0, 0x00),
                    SyncBehavior::InvalidCommand => {
                        l.sense = Sense { key: 0x05, asc: 0x20, ascq: 0x00 };
                        p.csw = make_csw(p.tag, 0, 0x01);
                    }
                    SyncBehavior::MediumError => {
                        l.sense = Sense { key: 0x03, asc: 0x11, ascq: 0x00 };
                        p.csw = make_csw(p.tag, 0, 0x01);
                    }
                }
            }
            _ => panic!("izin verilmeyen komut gönderildi: 0x{op:02X}"),
        }

        if let Some(Fault::BadResidue(r)) = p.fault {
            p.csw[8..12].copy_from_slice(&r.to_le_bytes());
        }
        p.csw_ready = true;
    }
}

impl Bulk for MockBulk {
    fn control(&mut self, setup: [u8; 8], data: &mut [u8]) -> core::result::Result<usize, UsbError> {
        let mut s = self.0.borrow_mut();
        let req_type = setup[0];
        let req = setup[1];
        let windex = u16::from_le_bytes([setup[4], setup[5]]);
        assert_eq!(windex, s.interface as u16);
        // Sadece GET MAX LUN (0xA1, 0xFE) ve Bulk-Only Mass Storage Reset (0x21, 0xFF) izinli.
        assert!(
            (req_type == 0xA1 && req == 0xFE) || (req_type == 0x21 && req == 0xFF),
            "izin verilmeyen kontrol isteği: type=0x{req_type:02X} req=0x{req:02X}"
        );
        s.control_reqs_sent.push((req_type, req));
        if req == 0xFE {
            match s.get_max_lun_result.clone() {
                Ok(v) => {
                    let n = v.len().min(data.len());
                    data[..n].copy_from_slice(&v[..n]);
                    Ok(n)
                }
                Err(e) => Err(e),
            }
        } else {
            s.resets += 1;
            s.pending = None;
            if let Some(e) = s.reset_err {
                s.dead = true;
                return Err(e);
            }
            Ok(0)
        }
    }

    fn bulk_out(&mut self, data: &[u8], _timeout_ms: u32) -> core::result::Result<usize, UsbError> {
        let mut s = self.0.borrow_mut();
        if s.dead {
            s.tx_after_dead += 1;
            return Err(UsbError::Gone);
        }
        if s.pending.is_none() {
            // CBW
            assert_eq!(data.len(), 31);
            assert_eq!(u32::from_le_bytes(data[0..4].try_into().unwrap()), CBW_SIG);
            let tag = u32::from_le_bytes(data[4..8].try_into().unwrap());
            assert_ne!(tag, 0);
            let expected = u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize;
            let flags = data[12];
            let lun = data[13];
            let cdb_len = data[14] as usize;
            let mut cdb = [0u8; 16];
            cdb.copy_from_slice(&data[15..31]);
            assert!(is_strictly_allowed_opcode(&cdb[..cdb_len]), "yasak CDB: {:02X?}", &cdb[..cdb_len]);
            s.opcodes_sent.push(cdb[0]);
            s.total_cbws += 1;
            if expected > s.max_data_transfer {
                s.max_data_transfer = expected;
            }
            let fault = s.faults.pop_front();
            if let Some(Fault::Cbw(e)) = fault {
                if e == UsbError::Gone {
                    s.dead = true;
                }
                return Err(e);
            }
            let dir_in = flags & 0x80 != 0;
            let mut p = Pending {
                tag,
                lun,
                op: cdb[0],
                expected,
                dir_in,
                cdb,
                fault,
                in_data: Vec::new(),
                in_sent: false,
                out_recv: Vec::new(),
                csw_ready: false,
                csw: [0u8; 13],
                csw_attempts: 0,
            };
            if expected == 0 || dir_in {
                s.execute_command(&mut p);
            }
            s.pending = Some(p);
            return Ok(31);
        }

        // Data-Out
        let mut p = s.pending.take().unwrap();
        assert!(!p.dir_in);
        match p.fault.clone() {
            Some(Fault::Data(e)) => {
                if e == UsbError::Gone {
                    s.dead = true;
                }
                p.csw_ready = true;
                p.csw = make_csw(p.tag, p.expected as u32, 0x01);
                s.pending = Some(p);
                return Err(e);
            }
            Some(Fault::DataStallCsw { status, residue }) => {
                p.csw_ready = true;
                p.csw = make_csw(p.tag, residue, status);
                s.pending = Some(p);
                return Err(UsbError::Stall);
            }
            Some(Fault::ShortOut(n)) => {
                p.out_recv.extend_from_slice(&data[..n.min(data.len())]);
                s.pending = Some(p);
                return Ok(n);
            }
            _ => {}
        }
        p.out_recv.extend_from_slice(data);
        if p.out_recv.len() >= p.expected {
            s.execute_command(&mut p);
        }
        s.pending = Some(p);
        Ok(data.len())
    }

    fn bulk_in(&mut self, data: &mut [u8], _timeout_ms: u32) -> core::result::Result<usize, UsbError> {
        let mut s = self.0.borrow_mut();
        if s.dead {
            s.tx_after_dead += 1;
            return Err(UsbError::Gone);
        }
        let mut p = s.pending.take().expect("beklenmeyen bulk_in");

        // Data-In fazı
        if p.dir_in && p.expected > 0 && !p.in_sent {
            p.in_sent = true;
            match p.fault.clone() {
                Some(Fault::Data(e)) => {
                    if e == UsbError::Gone {
                        s.dead = true;
                    }
                    p.csw = make_csw(p.tag, p.expected as u32, 0x01);
                    s.pending = Some(p);
                    return Err(e);
                }
                Some(Fault::DataStallCsw { status, residue }) => {
                    p.csw = make_csw(p.tag, residue, status);
                    s.pending = Some(p);
                    return Err(UsbError::Stall);
                }
                Some(Fault::ShortIn { len, residue, status }) => {
                    let n = len.min(p.in_data.len()).min(data.len());
                    data[..n].copy_from_slice(&p.in_data[..n]);
                    p.csw = make_csw(p.tag, residue, status);
                    s.pending = Some(p);
                    return Ok(n);
                }
                _ => {}
            }
            let n = p.in_data.len().min(data.len());
            data[..n].copy_from_slice(&p.in_data[..n]);
            s.pending = Some(p);
            return Ok(n);
        }

        // CSW fazı
        p.csw_attempts += 1;
        match p.fault.clone() {
            Some(Fault::CswOnce(e)) if p.csw_attempts == 1 => {
                if e == UsbError::Gone {
                    s.dead = true;
                }
                s.pending = Some(p);
                return Err(e);
            }
            Some(Fault::CswAlways(e)) => {
                if e == UsbError::Gone {
                    s.dead = true;
                }
                s.pending = Some(p);
                return Err(e);
            }
            Some(Fault::ShortCsw(n)) => {
                data[..n].copy_from_slice(&p.csw[..n]);
                return Ok(n);
            }
            Some(Fault::BadCsw { sig, tag, residue, status }) => {
                let mut csw = [0u8; 13];
                csw[0..4].copy_from_slice(&sig.to_le_bytes());
                csw[4..8].copy_from_slice(&tag.to_le_bytes());
                csw[8..12].copy_from_slice(&residue.to_le_bytes());
                csw[12] = status;
                data[..13].copy_from_slice(&csw);
                return Ok(13);
            }
            _ => {}
        }
        let n = s.csw_override_len.take().unwrap_or(13).min(data.len());
        data[..n].copy_from_slice(&p.csw[..n]);
        Ok(n)
    }

    fn clear_halt(&mut self, dir: Dir) -> core::result::Result<(), UsbError> {
        let mut s = self.0.borrow_mut();
        s.clear_halts.push(dir);
        let err = match dir {
            Dir::In => s.clear_halt_in_err,
            Dir::Out => s.clear_halt_out_err,
        };
        if let Some(e) = err {
            s.dead = true;
            return Err(e);
        }
        Ok(())
    }

    fn sleep_ms(&mut self, ms: u32) {
        self.0.borrow_mut().slept_ms += ms;
    }
}

#[test]
fn normal_512_byte_for_byte_and_chunking() {
    let mut disk = FakeLun::disk_512(1024);
    disk.initial_ua = true; // gerçek belleklerde ilk TUR'da sık görülür
    for i in 0..1024u64 {
        disk.fill_pattern(i, 7);
    }
    let (bulk, state) = MockBulk::new(vec![disk]);
    state.borrow_mut().interface = 2;
    let mut luns = probe(bulk, 2);
    assert_eq!(luns.len(), 1);
    let dev = &mut luns[0];
    assert_eq!(dev.sectors(), 1024);
    assert_eq!(dev.block_size(), 512);
    assert!(!dev.read_only());

    // 200 KB (> 64 KB) okuma: parça sınırı 64 KB olmalı.
    let mut buf = vec![0u8; 400 * SECTOR];
    dev.read(10, &mut buf).unwrap();
    assert!(state.borrow().max_data_transfer <= CHUNK);
    for s in 0..400u64 {
        let mut exp = [0u8; SECTOR];
        state.borrow().luns[0].read_block(10 + s, &mut exp);
        assert_eq!(&buf[s as usize * SECTOR..(s as usize + 1) * SECTOR], &exp);
    }

    // 200 KB yazma + geri okuma.
    let pat: Vec<u8> = (0..400 * SECTOR).map(|i| (i * 13 + 5) as u8).collect();
    dev.write(100, &pat).unwrap();
    dev.flush().unwrap();
    assert!(state.borrow().max_data_transfer <= CHUNK);
    let mut back = vec![0u8; pat.len()];
    dev.read(100, &mut back).unwrap();
    assert_eq!(back, pat);

    // Sınır ve hiza denetimi.
    assert_eq!(dev.read(1024, &mut [0u8; 512]), Err(Error::Range));
    assert_eq!(dev.write(1023, &vec![0u8; 1024]), Err(Error::Range));
    assert_eq!(dev.read(0, &mut [0u8; 100]), Err(Error::Align));
    assert_eq!(dev.write(0, &[0u8; 100]), Err(Error::Align));
}

#[test]
fn block_4k_unaligned_read_and_write_policy() {
    let mut disk = FakeLun::disk_4k(32); // 32 * 8 = 256 sektör
    for b in 0..32u64 {
        disk.fill_pattern(b, 0x5A);
    }
    let (bulk, state) = MockBulk::new(vec![disk]);
    let mut luns = probe(bulk, 0);
    assert_eq!(luns.len(), 1);
    let dev = &mut luns[0];
    assert_eq!(dev.sectors(), 256);
    assert_eq!(dev.block_size(), 4096);

    // 64 KB'ı aşan hizasız okuma (başta 7 sektör kaydırma).
    let mut buf = vec![0u8; 130 * SECTOR];
    dev.read(7, &mut buf).unwrap();
    assert!(state.borrow().max_data_transfer <= CHUNK);
    for i in 0..130usize {
        let sec = 7 + i as u64;
        let mut blk = [0u8; 4096];
        state.borrow().luns[0].read_block(sec / 8, &mut blk);
        let off = (sec % 8) as usize * SECTOR;
        assert_eq!(&buf[i * SECTOR..(i + 1) * SECTOR], &blk[off..off + SECTOR]);
    }

    // Hizasız yazma reddedilir, WRITE komutu hiç gitmez.
    let w0 = state.borrow().luns[0].write_count;
    assert_eq!(dev.write(1, &vec![1u8; 4096]), Err(Error::Align));
    assert_eq!(dev.write(0, &vec![1u8; 512]), Err(Error::Align));
    assert_eq!(state.borrow().luns[0].write_count, w0);

    // Hizalı yazma çalışır.
    let aligned: Vec<u8> = (0..8192).map(|i| (i ^ 0xA5) as u8).collect();
    dev.write(16, &aligned).unwrap();
    let mut check_buf = vec![0u8; 8192];
    dev.read(16, &mut check_buf).unwrap();
    assert_eq!(check_buf, aligned);
}

#[test]
fn multiple_luns_filtering() {
    let d0 = FakeLun::disk_512(64);
    let mut cdrom = FakeLun::disk_512(100);
    cdrom.dev_type = 0x05;
    let mut empty = FakeLun::disk_512(0);
    empty.empty = true;
    let mut bad_bs = FakeLun::new(2048, 100);
    bad_bs.dev_type = 0;
    let d4 = FakeLun::disk_4k(16);

    let (bulk, state) = MockBulk::new(vec![d0, cdrom, empty, bad_bs, d4]);
    let mut luns = probe(bulk, 0);
    assert_eq!(luns.len(), 2);
    assert_eq!(luns[0].lun(), 0);
    assert_eq!(luns[0].sectors(), 64);
    assert_eq!(luns[1].lun(), 4);
    assert_eq!(luns[1].sectors(), 128);
    // Boş kart okuyucu beklemeden atlanmalı.
    assert_eq!(state.borrow().slept_ms, 0);

    // İki LUN ayrı veriye yazar.
    let a = vec![0x11u8; 512];
    let b = vec![0x22u8; 4096];
    luns[0].write(0, &a).unwrap();
    luns[1].write(0, &b).unwrap();
    let mut ra = vec![0u8; 512];
    let mut rb = vec![0u8; 4096];
    luns[0].read(0, &mut ra).unwrap();
    luns[1].read(0, &mut rb).unwrap();
    assert_eq!(ra, a);
    assert_eq!(rb, b);
}

#[test]
fn over_2tb_uses_read_capacity_16_and_rw16() {
    let mut disk = FakeLun::disk_512((1u64 << 32) + 32); // > 2 TB
    disk.fill_pattern((1u64 << 32) + 5, 0x33);
    disk.fill_pattern(u32::MAX as u64, 0x44);
    disk.fill_pattern(1u64 << 32, 0x55);
    let (bulk, state) = MockBulk::new(vec![disk]);
    let mut luns = probe(bulk, 0);
    assert_eq!(luns.len(), 1);
    let dev = &mut luns[0];
    assert_eq!(dev.sectors(), (1u64 << 32) + 32);
    assert!(state.borrow().opcodes_sent.contains(&OP_SERVICE_ACTION_IN_16));

    // 32 bit sınırını aşan okuma -> READ (16).
    let mut cross = vec![0u8; 1024];
    dev.read(u32::MAX as u64, &mut cross).unwrap();
    assert_eq!(*state.borrow().last_rw_opcodes.last().unwrap(), OP_READ_16);
    let mut e0 = [0u8; 512];
    let mut e1 = [0u8; 512];
    state.borrow().luns[0].read_block(u32::MAX as u64, &mut e0);
    state.borrow().luns[0].read_block(1u64 << 32, &mut e1);
    assert_eq!(&cross[..512], &e0);
    assert_eq!(&cross[512..], &e1);

    // 2 TB üstüne yazma -> WRITE (16).
    let pat = vec![0x77u8; 512];
    dev.write((1u64 << 32) + 10, &pat).unwrap();
    assert_eq!(*state.borrow().last_rw_opcodes.last().unwrap(), OP_WRITE_16);
    let mut back = vec![0u8; 512];
    dev.read((1u64 << 32) + 10, &mut back).unwrap();
    assert_eq!(back, pat);
}

#[test]
fn get_max_lun_stall_means_one_lun_and_invalid_rejected() {
    let (bulk, _) = MockBulk::new(vec![FakeLun::disk_512(16)]);
    bulk.0.borrow_mut().get_max_lun_result = Err(UsbError::Stall);
    let luns = probe(bulk, 0);
    assert_eq!(luns.len(), 1);

    let (bulk2, _) = MockBulk::new(vec![FakeLun::disk_512(16)]);
    bulk2.0.borrow_mut().get_max_lun_result = Ok(vec![16]); // > 15 geçersiz
    assert!(probe(bulk2, 0).is_empty());
}

#[test]
fn stall_in_data_phase_and_csw_recovery() {
    let mut disk = FakeLun::disk_512(32);
    disk.fill_pattern(0, 9);
    let (bulk, state) = MockBulk::new(vec![disk]);
    let mut luns = probe(bulk, 0);
    let dev = &mut luns[0];

    // Data-In stall + CSW failed -> halt temizle, sense al, okumayı bir kez yinele.
    state.borrow_mut().faults.push_back(Fault::DataStallCsw { status: 0x01, residue: 512 });
    let mut buf = [0u8; 512];
    dev.read(0, &mut buf).unwrap();
    assert!(state.borrow().clear_halts.contains(&Dir::In));
    let mut exp = [0u8; 512];
    state.borrow().luns[0].read_block(0, &mut exp);
    assert_eq!(buf, exp);

    // Data-In stall + CSW passed (residue == expected) -> okuma yeniden denenip geçer.
    state.borrow_mut().faults.push_back(Fault::DataStallCsw { status: 0x00, residue: 512 });
    dev.read(0, &mut buf).unwrap();

    // CSW stall -> clear_halt(In) + tek yeniden deneme ile kurtulur.
    let resets_before = state.borrow().resets;
    state.borrow_mut().faults.push_back(Fault::CswOnce(UsbError::Stall));
    dev.read(0, &mut buf).unwrap();
    assert_eq!(state.borrow().resets, resets_before);

    // Çift CSW stall -> Reset Recovery.
    state.borrow_mut().faults.push_back(Fault::CswAlways(UsbError::Stall));
    dev.read(0, &mut buf).unwrap(); // kurtarma sonrası okuma bir kez denenip başarılı olur
    assert_eq!(state.borrow().resets, resets_before + 1);

    // Data-Out stall -> yazma HATA döner ve asla yinelenmez.
    let writes_before = state.borrow().luns[0].write_count;
    state.borrow_mut().faults.push_back(Fault::DataStallCsw { status: 0x01, residue: 512 });
    assert_eq!(dev.write(0, &[0xAAu8; 512]), Err(Error::Io));
    assert!(state.borrow().clear_halts.contains(&Dir::Out));
    // Data-Out stall olduğu için fake LUN'da write_count artmadı; ikinci WRITE da gitmedi.
    assert_eq!(state.borrow().luns[0].write_count, writes_before);
}

#[test]
fn short_data_bad_tag_sig_phase_error_and_residue() {
    let mut disk = FakeLun::disk_512(16);
    disk.fill_pattern(0, 3);
    let (bulk, state) = MockBulk::new(vec![disk]);
    let mut luns = probe(bulk, 0);
    let dev = &mut luns[0];
    let mut buf = [0u8; 512];

    // Kalıcı kısa okuma -> hata.
    state.borrow_mut().faults.push_back(Fault::ShortIn { len: 256, residue: 256, status: 0 });
    state.borrow_mut().faults.push_back(Fault::ShortIn { len: 256, residue: 256, status: 0 });
    assert_eq!(dev.read(0, &mut buf), Err(Error::Io));

    // Kısa okuma, kalan 0 bildirilmiş: veri kabul edilmez, okuma yinelenir; sıfırlama gerekmez.
    let r = state.borrow().resets;
    state.borrow_mut().faults.push_back(Fault::ShortIn { len: 256, residue: 0, status: 0 });
    buf.fill(0xEE);
    dev.read(0, &mut buf).unwrap();
    assert_eq!(&buf[..], &state.borrow().luns[0].data[&0][..512]);
    assert_eq!(state.borrow().resets, r);

    // Yazmada sıfır olmayan residue -> hata.
    state.borrow_mut().faults.push_back(Fault::BadResidue(64));
    assert_eq!(dev.write(0, &[1u8; 512]), Err(Error::Io));

    // Yazmada kısa bulk_out -> Reset Recovery ve hata (yinelenmez).
    let r = state.borrow().resets;
    let cbws = state.borrow().total_cbws;
    state.borrow_mut().faults.push_back(Fault::ShortOut(100));
    assert_eq!(dev.write(0, &[2u8; 512]), Err(Error::Io));
    assert_eq!(state.borrow().resets, r + 1);
    assert_eq!(state.borrow().total_cbws, cbws + 1);

    // Yanlış etiket -> Reset Recovery.
    let r = state.borrow().resets;
    state.borrow_mut().faults.push_back(Fault::BadCsw {
        sig: CSW_SIG,
        tag: 0xDEAD_BEEF,
        residue: 0,
        status: 0,
    });
    dev.read(0, &mut buf).unwrap();
    assert_eq!(state.borrow().resets, r + 1);

    // Yanlış imza -> Reset Recovery.
    let r = state.borrow().resets;
    state.borrow_mut().faults.push_back(Fault::BadCsw {
        sig: 0x1234_5678,
        tag: 1,
        residue: 0,
        status: 0,
    });
    dev.read(0, &mut buf).unwrap();
    assert_eq!(state.borrow().resets, r + 1);

    // Faz hatası (0x02) -> Reset Recovery.
    let r = state.borrow().resets;
    state.borrow_mut().faults.push_back(Fault::BadCsw {
        sig: CSW_SIG,
        tag: 1,
        residue: 0,
        status: 0x02,
    });
    dev.read(0, &mut buf).unwrap();
    assert_eq!(state.borrow().resets, r + 1);

    // Kısa CSW -> Reset Recovery.
    let r = state.borrow().resets;
    state.borrow_mut().faults.push_back(Fault::ShortCsw(5));
    dev.read(0, &mut buf).unwrap();
    assert_eq!(state.borrow().resets, r + 1);

    // residue > expected -> Reset Recovery.
    let r = state.borrow().resets;
    state.borrow_mut().faults.push_back(Fault::BadResidue(9999));
    dev.read(0, &mut buf).unwrap();
    assert_eq!(state.borrow().resets, r + 1);
}

#[test]
fn timeout_and_dead_after_failed_recovery() {
    let (bulk, state) = MockBulk::new(vec![FakeLun::disk_512(16)]);
    let mut luns = probe(bulk, 0);
    let dev = &mut luns[0];
    let mut buf = [0u8; 512];

    // Yazmada zaman aşımı -> Reset Recovery, hata, yeniden deneme yok.
    let r = state.borrow().resets;
    let cbws = state.borrow().total_cbws;
    state.borrow_mut().faults.push_back(Fault::Data(UsbError::Timeout));
    assert_eq!(dev.write(0, &[1u8; 512]), Err(Error::Io));
    assert_eq!(state.borrow().resets, r + 1);
    assert_eq!(state.borrow().total_cbws, cbws + 1);

    // Kurtarma başarısız -> aygıt ölü, bir daha komut gitmez.
    state.borrow_mut().reset_err = Some(UsbError::Timeout);
    state.borrow_mut().faults.push_back(Fault::Cbw(UsbError::Timeout));
    assert_eq!(dev.read(0, &mut buf), Err(Error::Io));
    let cbws = state.borrow().total_cbws;
    assert_eq!(dev.read(0, &mut buf), Err(Error::Io));
    assert_eq!(dev.write(0, &[1u8; 512]), Err(Error::Io));
    assert_eq!(dev.flush(), Err(Error::Io));
    assert_eq!(state.borrow().total_cbws, cbws);
}

#[test]
fn removal_in_the_middle() {
    let (bulk, state) = MockBulk::new(vec![FakeLun::disk_512(16)]);
    let mut luns = probe(bulk, 0);
    let dev = &mut luns[0];
    let r = state.borrow().resets;
    state.borrow_mut().faults.push_back(Fault::Data(UsbError::Gone));
    assert_eq!(dev.read(0, &mut [0u8; 512]), Err(Error::Io));
    // Çıkarma durumunda reset recovery yapılmaz.
    assert_eq!(state.borrow().resets, r);
    let cbws = state.borrow().total_cbws;
    assert_eq!(dev.read(0, &mut [0u8; 512]), Err(Error::Io));
    assert_eq!(dev.write(0, &[0u8; 512]), Err(Error::Io));
    assert_eq!(state.borrow().total_cbws, cbws);
}

#[test]
fn write_protection_variants() {
    // MODE SENSE (6) WP=1.
    let mut d1 = FakeLun::disk_512(16);
    d1.write_protected = true;
    let (bulk, state) = MockBulk::new(vec![d1]);
    let mut luns = probe(bulk, 0);
    assert!(luns[0].read_only());
    assert_eq!(luns[0].write(0, &[1u8; 512]), Err(Error::Io));
    assert_eq!(state.borrow().luns[0].write_count, 0);
    assert_eq!(luns[0].flush(), Ok(()));
    assert!(luns[0].read(0, &mut [0u8; 512]).is_ok());

    // MODE SENSE (6) reddedilir, MODE SENSE (10) WP=1 döner.
    let mut d2 = FakeLun::disk_512(16);
    d2.mode_sense_mode = ModeSenseMode::Only10;
    d2.write_protected = true;
    let (bulk2, _) = MockBulk::new(vec![d2]);
    let luns2 = probe(bulk2, 0);
    assert_eq!(luns2.len(), 1);
    assert!(luns2[0].read_only());

    // MODE SENSE tamamen yanıtsız -> hata değil, yazılabilir sayılır.
    let mut d3 = FakeLun::disk_512(16);
    d3.mode_sense_mode = ModeSenseMode::FailAll;
    let (bulk3, _) = MockBulk::new(vec![d3]);
    let mut luns3 = probe(bulk3, 0);
    assert_eq!(luns3.len(), 1);
    assert!(!luns3[0].read_only());
    assert!(luns3[0].write(0, &[9u8; 512]).is_ok());
}

#[test]
fn media_change_makes_device_unusable() {
    let (bulk, state) = MockBulk::new(vec![FakeLun::disk_512(16)]);
    let mut luns = probe(bulk, 0);
    let dev = &mut luns[0];

    state.borrow_mut().faults.push_back(Fault::Sense { key: 0x06, asc: 0x28, ascq: 0x00 });
    assert_eq!(dev.read(0, &mut [0u8; 512]), Err(Error::Io));
    let cbws = state.borrow().total_cbws;
    assert_eq!(dev.read(0, &mut [0u8; 512]), Err(Error::Io));
    assert_eq!(dev.write(0, &[0u8; 512]), Err(Error::Io));
    assert_eq!(state.borrow().total_cbws, cbws);
}

#[test]
fn sync_cache_invalid_ok_other_error_fails() {
    let mut d_inv = FakeLun::disk_512(16);
    d_inv.sync_behavior = SyncBehavior::InvalidCommand;
    let (bulk, _) = MockBulk::new(vec![d_inv]);
    let mut luns = probe(bulk, 0);
    assert_eq!(luns[0].flush(), Ok(()));
    assert_eq!(luns[0].flush(), Ok(()));

    let mut d_err = FakeLun::disk_512(16);
    d_err.sync_behavior = SyncBehavior::MediumError;
    let (bulk2, _) = MockBulk::new(vec![d_err]);
    let mut luns2 = probe(bulk2, 0);
    assert_eq!(luns2[0].flush(), Err(Error::Io));
    // Başarısız flush sonrası sonraki çağrı da hata döner.
    assert_eq!(luns2[0].flush(), Err(Error::Io));
}

#[test]
fn slow_stick_and_never_ready_bounded() {
    let mut slow = FakeLun::disk_512(16);
    slow.not_ready_left = 5;
    let (bulk, state) = MockBulk::new(vec![slow]);
    let luns = probe(bulk, 0);
    assert_eq!(luns.len(), 1);
    assert_eq!(state.borrow().slept_ms, 500);

    let mut stuck = FakeLun::disk_512(16);
    stuck.not_ready_left = 10_000;
    let (bulk2, state2) = MockBulk::new(vec![stuck]);
    assert!(probe(bulk2, 0).is_empty());
    assert!(state2.borrow().slept_ms <= TUR_MAX_MS + TUR_STEP_MS);
}

#[test]
fn opcode_allowlist_and_untrusted_capacity() {
    // Yasak komutların hiçbiri geçemez.
    for forbidden in [0x04u8, 0x15, 0x1B, 0x42, 0x48, 0x55, 0xC0, 0xFF] {
        let mut cdb6 = [0u8; 6];
        cdb6[0] = forbidden;
        let mut cdb10 = [0u8; 10];
        cdb10[0] = forbidden;
        let mut cdb16 = [0u8; 16];
        cdb16[0] = forbidden;
        assert!(!allowed_cdb(&cdb6));
        assert!(!allowed_cdb(&cdb10));
        assert!(!allowed_cdb(&cdb16));
    }
    // 0x9E yalnız service action 0x10 (READ CAPACITY 16) ile izinli.
    let mut sa_bad = [0u8; 16];
    sa_bad[0] = 0x9E;
    sa_bad[1] = 0x11;
    assert!(!allowed_cdb(&sa_bad));
    let mut sa_ok = [0u8; 16];
    sa_ok[0] = 0x9E;
    sa_ok[1] = 0x10;
    assert!(allowed_cdb(&sa_ok));

    // Taşan READ CAPACITY (16) ve PROT_EN=1 atlanır.
    let mut overflow = FakeLun::disk_512(100);
    overflow.force_cap16 = true;
    overflow.cap16_last_override = Some(u64::MAX);
    let mut prot = FakeLun::disk_512(100);
    prot.force_cap16 = true;
    prot.prot_en = true;
    let (bulk, _) = MockBulk::new(vec![overflow, prot]);
    assert!(probe(bulk, 0).is_empty());
}
