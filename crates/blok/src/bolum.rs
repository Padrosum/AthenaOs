//! MBR ve GPT bölüm tablolarını okur. Hiçbir şey yazmaz.
//!
//! Disk içeriğine güvenilmez: sınır dışı alanlar atlanır, zincirler ve diziler sınırlıdır.
use crate::{BlockDev, Result, SECTOR};
use alloc::vec::Vec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub start: u64,
    pub len: u64,
}

/// UEFI'nin açılış bölümü için verdiği kimlik.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Id {
    /// MBR'deki disk imzası.
    Mbr([u8; 4]),
    /// GPT'deki bölümün kendi GUID'i, diskteki bayt sırasıyla.
    Gpt([u8; 16]),
}

/// Kimlik bu diske mi ait?
pub fn has<D: BlockDev>(dev: &mut D, id: &Id) -> bool {
    match id {
        Id::Mbr(sign) => {
            let mut mbr = [0u8; SECTOR];
            dev.sectors() > 0 && dev.read(0, &mut mbr).is_ok() && signed(&mbr) && mbr[440..444] == *sign
        }
        Id::Gpt(guid) => gpt(dev).is_ok_and(|l| l.iter().any(|(_, g)| g == guid)),
    }
}

/// Toplam EBR sayısının üst sınırı.
const MAX_EBR: usize = 128;
/// GPT giriş sayısının üst sınırı (olağan değer 128).
const MAX_GPT_ENTRIES: u32 = 1024;

/// Dosya sistemi barındırabilecek alanlar. Bölüm tablosu yoksa bütün disk tek alandır.
pub fn scan<D: BlockDev>(dev: &mut D) -> Result<Vec<Region>> {
    let total = dev.sectors();
    let mut out = Vec::new();
    if total == 0 {
        return Ok(out);
    }
    let mut mbr = [0u8; SECTOR];
    dev.read(0, &mut mbr)?;
    if !signed(&mbr) {
        return Ok(out);
    }
    // FAT önyükleme sektörü de 0x55AA ile biter. Ortada eski bir BPB ile sağlam
    // bir tablo birlikte duruyorsa tablo kazanır.
    if is_fat(&mbr) && !has_table(&mbr, total) {
        out.push(Region {
            start: 0,
            len: total,
        });
        return Ok(out);
    }
    if !status_ok(&mbr) {
        return Ok(out);
    }
    // Koruyucu kayıt varsa MBR girişleri hiçbir koşulda döndürülmez.
    if entries(&mbr).any(|e| e.kind == 0xEE) {
        return Ok(gpt(dev)?.into_iter().map(|(r, _)| r).collect());
    }
    let mut seen = Vec::new();
    for e in entries(&mbr) {
        if is_extended(e.kind) {
            logicals(dev, e.start, &mut seen, &mut out)?;
        } else if e.kind != 0 {
            push(&mut out, total, e.start, e.len);
        }
    }
    Ok(out)
}

/// Boş, 0. sektörden başlayan ya da diskten taşan alanı eklemez.
fn push(out: &mut Vec<Region>, total: u64, start: u64, len: u64) {
    if start != 0 && len != 0 && start.checked_add(len).is_some_and(|end| end <= total) {
        out.push(Region { start, len });
    }
}

struct Entry {
    kind: u8,
    start: u64,
    len: u64,
}

fn entries(s: &[u8; SECTOR]) -> impl Iterator<Item = Entry> + '_ {
    s[446..510].as_chunks::<16>().0.iter().map(|e| Entry {
        kind: e[4],
        start: u64::from(le32(e, 8)),
        len: u64::from(le32(e, 12)),
    })
}

fn signed(s: &[u8; SECTOR]) -> bool {
    s[510..] == [0x55, 0xAA]
}

fn status_ok(s: &[u8; SECTOR]) -> bool {
    s[446..510]
        .as_chunks::<16>()
        .0
        .iter()
        .all(|e| e[0] & 0x7F == 0)
}

fn has_table(s: &[u8; SECTOR], total: u64) -> bool {
    status_ok(s) && entries(s).any(|e| e.kind != 0 && e.start != 0 && e.start < total && e.len != 0)
}

fn is_fat(s: &[u8; SECTOR]) -> bool {
    let bytes = le16(s, 11);
    matches!(s[0], 0xEB | 0xE9)
        && matches!(bytes, 512 | 1024 | 2048 | 4096)
        && s[13].is_power_of_two() // küme başına sektör
        && le16(s, 14) != 0 // ayrılmış sektör
        && matches!(s[16], 1 | 2) // FAT sayısı
        && (s[21] == 0xF0 || s[21] >= 0xF8) // ortam baytı
        && (le16(s, 19) != 0 || le32(s, 32) != 0) // toplam sektör
        && (le16(s, 22) != 0 || le32(s, 36) != 0) // FAT boyu
}

fn is_extended(kind: u8) -> bool {
    matches!(kind, 0x05 | 0x0F | 0x85)
}

/// EBR zincirini gezer. `seen` döngüyü keser ve toplam uzunluğu sınırlar.
fn logicals<D: BlockDev>(
    dev: &mut D,
    base: u64,
    seen: &mut Vec<u64>,
    out: &mut Vec<Region>,
) -> Result<()> {
    let total = dev.sectors();
    let mut at = base;
    while at != 0 && at < total && seen.len() < MAX_EBR && !seen.contains(&at) {
        seen.push(at);
        let mut ebr = [0u8; SECTOR];
        dev.read(at, &mut ebr)?;
        if !signed(&ebr) {
            break;
        }
        let mut next = 0;
        // Mantıksal bölüm bu EBR'ye, sonraki halka genişletilmiş bölümün başına görelidir.
        for e in entries(&ebr).take(2) {
            if is_extended(e.kind) {
                if e.start != 0 {
                    next = base + e.start;
                }
            } else if e.kind != 0 && e.start != 0 {
                push(out, total, at + e.start, e.len);
            }
        }
        at = next;
    }
    Ok(())
}

type Gpt = Vec<(Region, [u8; 16])>;

/// Alanlar ve kimlikleri. Birincil başlık bozuksa son sektördeki yedeği dener. İkisi de bozuksa liste boştur.
fn gpt<D: BlockDev>(dev: &mut D) -> Result<Gpt> {
    let last = dev.sectors().saturating_sub(1);
    let primary = gpt_at(dev, 1);
    if let Ok(Some(list)) = primary {
        return Ok(list);
    }
    match gpt_at(dev, last)? {
        Some(list) => Ok(list),
        // Yedek de yoksa birincildeki G/Ç hatası gizlenmez.
        None => primary.map(Option::unwrap_or_default),
    }
}

/// `lba`'daki başlık ve giriş dizisi sağlamsa alanları döndürür.
fn gpt_at<D: BlockDev>(dev: &mut D, lba: u64) -> Result<Option<Gpt>> {
    let total = dev.sectors();
    if lba == 0 || lba >= total {
        return Ok(None);
    }
    let mut h = [0u8; SECTOR];
    dev.read(lba, &mut h)?;
    let size = le32(&h, 12) as usize;
    if &h[..8] != b"EFI PART" || !(92..=SECTOR).contains(&size) {
        return Ok(None);
    }
    let want = le32(&h, 16);
    h[16..20].fill(0);
    if !crc32(!0, &h[..size]) != want || le64(&h, 24) != lba {
        return Ok(None);
    }

    let first = le64(&h, 72);
    let count = le32(&h, 80);
    let width = le32(&h, 84) as usize;
    // Bu boylarda bir giriş iki sektöre bölünmez, dizi bellekte tutulmadan okunur.
    if count > MAX_GPT_ENTRIES || !matches!(width, 128 | 256 | 512) {
        return Ok(None);
    }
    let mut left = count as usize * width;
    let sectors = left.div_ceil(SECTOR) as u64;
    if first == 0 || first.checked_add(sectors).is_none_or(|end| end > total) {
        return Ok(None);
    }

    let (mut out, mut one) = (Vec::new(), Vec::new());
    let mut crc = !0;
    for at in first..first + sectors {
        let mut s = [0u8; SECTOR];
        dev.read(at, &mut s)?;
        let used = &s[..left.min(SECTOR)];
        left -= used.len();
        crc = crc32(crc, used);
        for e in used.chunks_exact(width) {
            if e[..16].iter().all(|&b| b == 0) {
                continue;
            }
            let (from, to) = (le64(e, 32), le64(e, 40)); // son sektör dahil
            if let Some(span) = to.checked_sub(from) {
                push(&mut one, total, from, span.saturating_add(1));
                let id = core::array::from_fn(|i| e[16 + i]);
                out.extend(one.drain(..).map(|r| (r, id)));
            }
        }
    }
    Ok((!crc == le32(&h, 88)).then_some(out))
}

/// Yansıtılmış CRC-32 (IEEE). `!0` ile başlanır, sonuç tersi alınarak bulunur.
fn crc32(mut crc: u32, data: &[u8]) -> u32 {
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    crc
}

fn le16(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn le64(b: &[u8], at: usize) -> u64 {
    u64::from(le32(b, at)) | u64::from(le32(b, at + 4)) << 32
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::{Error, MemDisk};
    use alloc::vec;
    use std::io::Write;
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Yazmaya kalkışılırsa sınama düşer; `bad` sektörü okunamaz.
    struct ReadOnly<'a> {
        disk: &'a mut MemDisk,
        bad: Option<u64>,
    }

    impl BlockDev for ReadOnly<'_> {
        fn sectors(&self) -> u64 {
            self.disk.sectors()
        }
        fn read(&mut self, lba: u64, buf: &mut [u8]) -> Result<()> {
            if self.bad == Some(lba) {
                return Err(Error::Io);
            }
            self.disk.read(lba, buf)
        }
        fn write(&mut self, _: u64, _: &[u8]) -> Result<()> {
            panic!("scan yazmamalı")
        }
        fn flush(&mut self) -> Result<()> {
            panic!("scan yazmamalı")
        }
    }

    fn run_bad(disk: &mut MemDisk, bad: Option<u64>) -> Result<Vec<Region>> {
        scan(&mut ReadOnly { disk, bad })
    }

    fn run(disk: &mut MemDisk) -> Vec<Region> {
        run_bad(disk, None).unwrap()
    }

    fn r(start: u64, len: u64) -> Region {
        Region { start, len }
    }

    fn blank(sectors: usize) -> MemDisk {
        MemDisk(vec![0; sectors * SECTOR])
    }

    fn put(d: &mut MemDisk, at: usize, bytes: &[u8]) {
        d.0[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn entry(d: &mut MemDisk, sector: usize, i: usize, kind: u8, start: u32, len: u32) {
        let at = sector * SECTOR + 446 + i * 16;
        put(d, at + 4, &[kind]);
        put(d, at + 8, &start.to_le_bytes());
        put(d, at + 12, &len.to_le_bytes());
        put(d, sector * SECTOR + 510, &[0x55, 0xAA]);
    }

    fn fat_boot(d: &mut MemDisk) {
        put(d, 0, &[0xEB, 0x3C, 0x90]);
        put(d, 11, &512u16.to_le_bytes());
        put(d, 13, &[4]);
        put(d, 14, &1u16.to_le_bytes());
        put(d, 16, &[2]);
        put(d, 19, &64u16.to_le_bytes());
        put(d, 21, &[0xF8]);
        put(d, 22, &1u16.to_le_bytes());
        put(d, 510, &[0x55, 0xAA]);
    }

    /// `lba`'ya, dizisi `array` sektöründe olan sağlama toplamları doğru bir başlık yazar.
    fn header(d: &mut MemDisk, lba: usize, array: u64, count: u32, width: u32) {
        let at = array as usize * SECTOR;
        let len = (count as usize).saturating_mul(width as usize);
        let body = d.0.get(at..at.saturating_add(len)).unwrap_or(&[]);
        let body_crc = !crc32(!0, body);
        let mut h = [0u8; 92];
        h[..8].copy_from_slice(b"EFI PART");
        h[12..16].copy_from_slice(&92u32.to_le_bytes());
        h[24..32].copy_from_slice(&(lba as u64).to_le_bytes());
        h[72..80].copy_from_slice(&array.to_le_bytes());
        h[80..84].copy_from_slice(&count.to_le_bytes());
        h[84..88].copy_from_slice(&width.to_le_bytes());
        h[88..92].copy_from_slice(&body_crc.to_le_bytes());
        let crc = !crc32(!0, &h);
        h[16..20].copy_from_slice(&crc.to_le_bytes());
        put(d, lba * SECTOR, &h);
    }

    fn gpt_entry(d: &mut MemDisk, i: usize, from: u64, to: u64) {
        let at = 2 * SECTOR + i * 128;
        put(d, at, &[1; 16]);
        put(d, at + 32, &from.to_le_bytes());
        put(d, at + 40, &to.to_le_bytes());
    }

    #[test]
    fn crc_known_value() {
        assert_eq!(!crc32(!0, b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn empty_disks() {
        assert!(run(&mut blank(0)).is_empty());
        assert!(run(&mut blank(64)).is_empty());
    }

    #[test]
    fn bare_fat_is_whole_disk() {
        let mut d = blank(64);
        fat_boot(&mut d);
        assert_eq!(run(&mut d), [r(0, 64)]);
        // mkfs.fat'ın 0. sektörden başlayan sahte girişi tablo sayılmaz.
        entry(&mut d, 0, 0, 0x0C, 0, 64);
        assert_eq!(run(&mut d), [r(0, 64)]);
        // Önyükleme kodu tablo alanına taşsa da FAT'tır.
        d.0[446..510].fill(0x6E);
        assert_eq!(run(&mut d), [r(0, 64)]);
    }

    #[test]
    fn stale_bpb_loses_to_table() {
        let mut d = blank(64);
        fat_boot(&mut d);
        entry(&mut d, 0, 0, 0x83, 8, 8);
        assert_eq!(run(&mut d), [r(8, 8)]);
    }

    #[test]
    fn non_fat_boot_sector_without_table() {
        let mut d = blank(64);
        fat_boot(&mut d);
        d.0[11..13].fill(0); // BPB bozuk
        d.0[446..510].fill(0x6E);
        assert!(run(&mut d).is_empty());
    }

    #[test]
    fn bad_mbr_entries_are_skipped() {
        let mut d = blank(64);
        entry(&mut d, 0, 0, 0x83, 0, 8); // 0'dan başlıyor
        entry(&mut d, 0, 1, 0x83, 8, 0); // boş
        entry(&mut d, 0, 2, 0x83, 60, 5); // taşıyor
        entry(&mut d, 0, 3, 0x83, u32::MAX, u32::MAX);
        assert!(run(&mut d).is_empty());
    }

    #[test]
    fn ebr_cycle_stops() {
        for kind in [0x05, 0x0F, 0x85] {
            let mut d = blank(64);
            entry(&mut d, 0, 0, kind, 8, 40);
            entry(&mut d, 0, 1, kind, 8, 40); // aynı zincir iki kez
            entry(&mut d, 8, 0, 0x83, 1, 2);
            entry(&mut d, 8, 1, 0x05, 8, 8); // 16'ya
            entry(&mut d, 16, 0, 0x83, 1, 2);
            entry(&mut d, 16, 1, 0x05, 8, 8); // 16'ya, kendine
            assert_eq!(run(&mut d), [r(9, 2), r(17, 2)]);
        }
    }

    #[test]
    fn ebr_chain_is_bounded() {
        let mut d = blank(400);
        entry(&mut d, 0, 0, 0x05, 1, 399);
        for i in 1..300 {
            entry(&mut d, i, 0, 0x83, 1, 1);
            entry(&mut d, i, 1, 0x05, i as u32, 1);
        }
        assert_eq!(run(&mut d).len(), MAX_EBR);
    }

    fn small_gpt() -> MemDisk {
        let mut d = blank(128);
        entry(&mut d, 0, 0, 0xEE, 1, 127);
        gpt_entry(&mut d, 0, 40, 47);
        header(&mut d, 1, 2, 128, 128);
        d
    }

    #[test]
    fn boot_disk_is_recognised() {
        let mut d = small_gpt();
        put(&mut d, 2 * SECTOR + 16, &[7; 16]);
        header(&mut d, 1, 2, 128, 128);
        assert!(has(&mut d, &Id::Gpt([7; 16])) && !has(&mut d, &Id::Gpt([8; 16])));
        put(&mut d, 440, &[1, 2, 3, 4]);
        assert!(has(&mut d, &Id::Mbr([1, 2, 3, 4])) && !has(&mut d, &Id::Mbr([0; 4])));
        assert!(!has(&mut blank(0), &Id::Gpt([7; 16])));
    }

    #[test]
    fn gpt_bad_entries_are_skipped() {
        let mut d = small_gpt();
        gpt_entry(&mut d, 1, 0, 7);
        gpt_entry(&mut d, 2, 50, 49);
        gpt_entry(&mut d, 3, 120, 128);
        gpt_entry(&mut d, 4, 1, u64::MAX);
        gpt_entry(&mut d, 5, 0, u64::MAX);
        gpt_entry(&mut d, 127, 48, 48);
        header(&mut d, 1, 2, 128, 128);
        assert_eq!(run(&mut d), [r(40, 8), r(48, 1)]);
    }

    #[test]
    fn gpt_hostile_headers() {
        for (array, count, width) in [
            (2, u32::MAX, 128),
            (2, 128, u32::MAX),
            (2, 128, 0),
            (2, 128, 129),
            (0, 4, 128),
            (127, 128, 128),
            (u64::MAX, 4, 128),
        ] {
            let mut d = small_gpt();
            // Sınır dışı dizide gövde toplamı boş kalır; sınır denetimi ondan önce reddetmeli.
            if array > 128 {
                header(&mut d, 1, 128, count, width);
                put(&mut d, SECTOR + 72, &array.to_le_bytes());
                put(&mut d, SECTOR + 16, &[0; 4]);
                let crc = !crc32(!0, &d.0[SECTOR..SECTOR + 92]);
                put(&mut d, SECTOR + 16, &crc.to_le_bytes());
            } else {
                header(&mut d, 1, array, count, width);
            }
            assert!(run(&mut d).is_empty(), "{array} {count} {width}");
        }
    }

    #[test]
    fn gpt_both_bad_never_returns_protective_entry() {
        let mut d = small_gpt();
        d.0[2 * SECTOR + 32] ^= 1; // dizi toplamı tutmaz
        assert!(run(&mut d).is_empty());
        let mut d = small_gpt();
        d.0[SECTOR + 40] ^= 1; // başlık toplamı tutmaz
        assert!(run(&mut d).is_empty());
    }

    #[test]
    fn gpt_read_errors() {
        let mut d = small_gpt();
        // Yedek yokken birincildeki G/Ç hatası bildirilir.
        assert_eq!(run_bad(&mut d, Some(1)), Err(Error::Io));
        header(&mut d, 127, 2, 128, 128);
        assert_eq!(run_bad(&mut d, Some(1)), Ok(vec![r(40, 8)]));
    }

    #[test]
    fn garbage_never_panics() {
        let mut seed = 0x9E37_79B9u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        for round in 0..2000 {
            let mut d = blank(1 + next() as usize % 16);
            for b in &mut d.0 {
                *b = next() as u8;
            }
            let n = d.sectors() as usize;
            for s in 0..n {
                put(&mut d, s * SECTOR + 510, &[0x55, 0xAA]);
            }
            for i in 0..4 {
                d.0[446 + i * 16] = 0;
            }
            if round % 2 == 0 {
                d.0[450] = [0x05, 0xEE][round / 2 % 2];
                put(&mut d, 454, &(next() % 16).to_le_bytes());
            }
            for reg in run(&mut d) {
                assert!(reg.len > 0 && reg.start + reg.len <= n as u64);
            }
        }
    }

    /// Geçici imaj dosyası; kapsam bitince silinir.
    struct Temp(std::path::PathBuf);

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    /// 8 MiB'lık imajı `sfdisk` ile bölümler. `sfdisk` yoksa `None`.
    fn sfdisk(script: &str) -> Option<MemDisk> {
        static N: AtomicUsize = AtomicUsize::new(0);
        if Command::new("sfdisk").arg("--version").output().is_err() {
            std::eprintln!("sfdisk yok, sınama atlandı");
            return None;
        }
        let name = std::format!(
            "blok-bolum-{}-{}.img",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        );
        let img = Temp(std::env::temp_dir().join(name));
        let file = std::fs::File::create_new(&img.0).unwrap();
        file.set_len(8 << 20).unwrap();
        let mut child = Command::new("sfdisk")
            .arg("--quiet")
            .arg(&img.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(script.as_bytes())
            .unwrap();
        assert!(child.wait().unwrap().success());
        Some(MemDisk(std::fs::read(&img.0).unwrap()))
    }

    #[test]
    fn sfdisk_gpt_and_backup() {
        let script = "label: gpt\nstart=2048, size=2048\nstart=4096, size=4096\n";
        let Some(mut d) = sfdisk(script) else { return };
        let want = [r(2048, 2048), r(4096, 4096)];
        assert_eq!(run(&mut d), want);

        d.0[SECTOR..2 * SECTOR].fill(0); // birincil başlık gitti
        assert_eq!(run(&mut d), want);

        let end = d.0.len();
        d.0[end - SECTOR..].fill(0); // yedek de gitti
        assert!(run(&mut d).is_empty());
    }

    #[test]
    fn sfdisk_mbr_logical() {
        let script = "label: dos\n\
            start=2048, size=2048, type=c\n\
            start=4096, size=10240, type=5\n\
            start=6144, size=1024, type=83\n\
            start=9216, size=2048, type=83\n\
            start=13312, size=1024, type=83\n";
        let Some(mut d) = sfdisk(script) else { return };
        assert_eq!(
            run(&mut d),
            [r(2048, 2048), r(6144, 1024), r(9216, 2048), r(13312, 1024)]
        );
    }
}
