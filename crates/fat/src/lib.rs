//! FAT32 dosya sistemi (uzun adlar dahil), `no_std`.
//!
//! Diskteki hiçbir değere güvenilmez: ilk işlemden önce bütün ağaç taranır, bozuk birimde her
//! işlem [`Error::Corrupt`] döndürür. Yazma sırası, elektrik her an kesilse de eski ya da yeni
//! dosyayı bırakır; en kötü sonuç sahipsiz kalan kümelerdir (`fsck.fat` toplar).
#![no_std]
extern crate alloc;

mod ad;

use ad::{Slot, find, slots};
pub use ad::{same_name, valid_name};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use blok::{BlockDev, SECTOR};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Dev(blok::Error),
    /// FAT32 değil ya da desteklenmeyen biçim.
    NotFat32,
    /// Zincir ya da dizin tutarsız. Bu hatadan sonra yazılmamalı.
    Corrupt,
    NotFound,
    Exists,
    IsDir,
    NotDir,
    NotEmpty,
    NoSpace,
    BadName,
    /// Belleğe ya da FAT32'nin 4 GB sınırına sığmıyor.
    TooBig,
}

impl From<blok::Error> for Error {
    fn from(e: blok::Error) -> Self {
        Error::Dev(e)
    }
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Error::Dev(e) => return e.fmt(f),
            Error::NotFat32 => "FAT32 değil",
            Error::Corrupt => "dosya sistemi bozuk",
            Error::NotFound => "bulunamadı",
            Error::Exists => "zaten var",
            Error::IsDir => "bu bir klasör",
            Error::NotDir => "klasör değil",
            Error::NotEmpty => "klasör boş değil",
            Error::NoSpace => "disk dolu",
            Error::BadName => "ad FAT32'ye uymuyor",
            Error::TooBig => "sığmayacak kadar büyük",
        })
    }
}

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub size: u32,
}

const END: u32 = 0x0FFF_FFFF;
/// FAT32'nin klasör boyu sınırı.
const MAX_DIR: usize = 2 << 20;
/// FSInfo'da "bilinmiyor".
const UNKNOWN: u32 = u32::MAX;

pub(crate) fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
pub(crate) fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

fn bit(map: &[u8], c: u32) -> bool {
    map[c as usize / 8] >> (c % 8) & 1 != 0
}
fn zeros(n: usize) -> Result<Vec<u8>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| Error::TooBig)?;
    v.resize(n, 0);
    Ok(v)
}

/// Bir klasörün bütün içeriği ve kapladığı kümeler.
struct Dir {
    clus: Vec<u32>,
    buf: Vec<u8>,
}

/// Bağlı birim. Yollar `/a/b` biçimindedir, kök `/` ya da boş dizgidir.
pub struct Fat<D> {
    dev: D,
    label: String,
    /// Küme başına sektör.
    spc: u32,
    fat_start: u32,
    fat_len: u32,
    copies: u32,
    data: u32,
    clusters: u32,
    root: u32,
    info: Option<u32>,
    /// Okunan FAT sektörleri; `true` diske yazılmamış demektir.
    cache: BTreeMap<u32, ([u8; SECTOR], bool)>,
    /// Dolu küme haritası; boşsa birim henüz denetlenmedi.
    used: Vec<u8>,
    free: u32,
    hint: u32,
    /// Diskteki FSInfo sayısı "bilinmiyor" yapıldı, doğrusu `flush`'ta yazılacak.
    info_open: bool,
    bad: bool,
    stamp: (u16, u16),
}

impl<D: BlockDev> Fat<D> {
    /// Birimi tanır ve etiketini okur; hiçbir şey yazmaz.
    pub fn mount(mut dev: D) -> Result<Self> {
        let mut b = [0; SECTOR];
        dev.read(0, &mut b)?;
        let spc = b[13] as u32;
        let (reserved, fats) = (u16_at(&b, 14) as u32, b[16] as u32);
        let (total, fat_len, flags) = (u32_at(&b, 32), u32_at(&b, 36), u16_at(&b, 40) as u32);
        let ok = u16_at(&b, 510) == 0xAA55
            && u16_at(&b, 11) as usize == SECTOR
            && spc.is_power_of_two()
            && reserved > 0
            && (1..=2).contains(&fats)
            // Kök girdi sayısı, 16 bitlik boylar ve sürüm FAT32'de sıfırdır.
            && [17, 19, 22, 42].iter().all(|i| u16_at(&b, *i) == 0)
            && total as u64 <= dev.sectors();
        let data = reserved as u64 + fats as u64 * fat_len as u64;
        if !ok || data >= total as u64 {
            return Err(Error::NotFat32);
        }
        let data = data as u32;
        let clusters = (total - data) / spc;
        let root = u32_at(&b, 44);
        if !(65525..0x0FFF_FFF5).contains(&clusters)
            || (fat_len as u64 * 128) < clusters as u64 + 2
            || !(2..clusters + 2).contains(&root)
        {
            return Err(Error::NotFat32);
        }
        // 7. bit: aynalama kapalı, yalnız seçili kopya geçerli.
        let (active, copies) = if flags & 0x80 != 0 {
            (flags & 15, 1)
        } else {
            (0, fats)
        };
        if active >= fats {
            return Err(Error::NotFat32);
        }
        let info = u16_at(&b, 48) as u32;
        let mut fat = Fat {
            dev,
            label: String::new(),
            spc,
            fat_start: reserved + active * fat_len,
            fat_len,
            copies,
            data,
            clusters,
            root,
            info: None,
            cache: BTreeMap::new(),
            used: Vec::new(),
            free: 0,
            hint: 2,
            info_open: false,
            bad: false,
            stamp: (0x21, 0),
        };
        if (1..reserved).contains(&info) {
            fat.dev.read(info as u64, &mut b)?;
            let sig = (u32_at(&b, 0), u32_at(&b, 484), u32_at(&b, 508));
            fat.info = (sig == (0x4161_5252, 0x6141_7272, 0xAA55_0000)).then_some(info);
        }
        let dir = fat.load_dir(root)?;
        fat.label = ad::label(&dir.buf);
        Ok(fat)
    }

    /// Kökteki etiket girdisi, sondaki boşluklar atılmış; yoksa boş.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Yeni yazılan dosyaların tarihi.
    pub fn set_clock(&mut self, unix_ms: i64) {
        let s = unix_ms.div_euclid(1000);
        // Gün sayısından takvime (Howard Hinnant'ın civil_from_days'i).
        let z = s.div_euclid(86400) + 719_468;
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let (d, m) = (
            doy - (153 * mp + 2) / 5 + 1,
            if mp < 10 { mp + 3 } else { mp - 9 },
        );
        let y = yoe + z.div_euclid(146_097) * 400 + (m <= 2) as i64;
        if (1980..2108).contains(&y) {
            let t = s.rem_euclid(86400);
            self.stamp = (
                (((y - 1980) << 9) | (m << 5) | d) as u16,
                ((t / 3600 << 11) | ((t / 60 % 60) << 5) | (t % 60 / 2)) as u16,
            );
        }
    }

    /// Bütün birimi denetler: FAT, klasörler, zincirler. Öteki işlemler bunu kendileri çağırır.
    pub fn check(&mut self) -> Result<()> {
        self.run(|_| Ok(()))
    }

    pub fn list(&mut self, path: &str) -> Result<Vec<Entry>> {
        self.run(|f| {
            let dir = f.open_dir(path)?;
            let entry = |s: Slot| Entry {
                is_dir: s.is_dir(),
                size: s.size,
                name: s.name,
            };
            Ok(slots(&dir.buf).0.into_iter().map(entry).collect())
        })
    }

    pub fn read(&mut self, path: &str) -> Result<Vec<u8>> {
        self.run(|f| {
            let (parent, name) = split(path)?;
            let dir = f.open_dir(parent)?;
            let list = slots(&dir.buf).0;
            let s = find(&list, name).ok_or(Error::NotFound)?;
            if s.is_dir() {
                return Err(Error::IsDir);
            }
            if s.size == 0 {
                return Ok(Vec::new());
            }
            let clus = f.chain(s.first)?;
            f.read_data(&clus, s.size as usize)
        })
    }

    /// Dosyayı bütünüyle yazar; varsa değiştirir. Üst klasör var olmalı.
    pub fn write(&mut self, path: &str, data: &[u8]) -> Result<()> {
        let size = u32::try_from(data.len()).map_err(|_| Error::TooBig)?;
        self.run(|f| {
            let (parent, name) = split(path)?;
            let dir = f.open_dir(parent)?;
            let (list, end) = slots(&dir.buf);
            let old = find(&list, name);
            let (mut new, at) = match old {
                Some(s) if s.is_dir() => return Err(Error::IsDir),
                Some(s) => (dir.buf.clone(), s.at),
                None => f.place(&dir, &list, end, name)?,
            };
            let need = data.len().div_ceil(f.cluster());
            f.reserve(need + (new.len() - dir.buf.len()) / f.cluster())?;
            // Önce yeni içerik ve zinciri, sonra klasör girdisi, en son eski zincir.
            let clus = f.new_chain(need, data)?;
            f.fill(
                &mut new[at * 32..][..32],
                0x20,
                clus.first().copied().unwrap_or(0),
                size,
            );
            f.save_dir(&dir, &new)?;
            f.release(old.map_or(0, |s| s.first))
        })
    }

    pub fn mkdir(&mut self, path: &str) -> Result<()> {
        self.run(|f| {
            let (parent, name) = split(path)?;
            let dir = f.open_dir(parent)?;
            let (list, end) = slots(&dir.buf);
            if find(&list, name).is_some() {
                return Err(Error::Exists);
            }
            let (mut new, at) = f.place(&dir, &list, end, name)?;
            f.reserve(1 + (new.len() - dir.buf.len()) / f.cluster())?;
            let up = if dir.clus[0] == f.root {
                0
            } else {
                dir.clus[0]
            };
            let mut body = alloc::vec![0; f.cluster()];
            body[..11].copy_from_slice(b".          ");
            body[32..43].copy_from_slice(b"..         ");
            f.fill(&mut body[32..64], 0x10, up, 0);
            // `.` kendi kümesini gösterir; sıradaki boş küme şimdiden bellidir.
            let me = f.next_free();
            f.fill(&mut body[..32], 0x10, me, 0);
            f.new_chain(1, &body)?;
            f.fill(&mut new[at * 32..][..32], 0x10, me, 0);
            f.save_dir(&dir, &new)
        })
    }

    /// Dosyayı ya da boş klasörü siler.
    pub fn remove(&mut self, path: &str) -> Result<()> {
        self.run(|f| {
            let (parent, name) = split(path)?;
            let dir = f.open_dir(parent)?;
            let list = slots(&dir.buf).0;
            let s = find(&list, name).ok_or(Error::NotFound)?;
            if s.is_dir() && !slots(&f.load_dir(s.first)?.buf).0.is_empty() {
                return Err(Error::NotEmpty);
            }
            f.reserve(0)?;
            let mut new = dir.buf.clone();
            (s.from..=s.at).for_each(|i| new[i * 32] = 0xE5);
            f.save_dir(&dir, &new)?;
            f.release(s.first)
        })
    }

    pub fn free_bytes(&mut self) -> Result<u64> {
        self.run(|f| Ok(f.free as u64 * f.cluster() as u64))
    }

    pub fn total_bytes(&self) -> u64 {
        self.clusters as u64 * self.cluster() as u64
    }

    /// Bekleyen her şeyi aygıta yazar ve aygıtı boşaltır.
    pub fn flush(&mut self) -> Result<()> {
        if self.info_open && !self.used.is_empty() {
            self.dev.flush()?;
            self.write_info(self.free, self.hint)?;
            self.info_open = false;
        }
        Ok(self.dev.flush()?)
    }

    // ---- İç işler

    fn cluster(&self) -> usize {
        self.spc as usize * SECTOR
    }

    /// Her işlemin kapısı: birim denetlenmeden iş yapılmaz, bozuk birime bir daha dokunulmaz.
    fn run<R>(&mut self, f: impl FnOnce(&mut Self) -> Result<R>) -> Result<R> {
        if self.bad {
            return Err(Error::Corrupt);
        }
        let r = if self.used.is_empty() {
            self.scan()
        } else {
            Ok(())
        }
        .and_then(|_| f(self));
        match r {
            Err(Error::Corrupt) => self.bad = true,
            // İşlem yarıda kaldı; bellekteki resme güvenme, sonraki işlem diskten yeniden okur.
            Err(Error::Dev(_)) => {
                self.cache.clear();
                self.used = Vec::new();
            }
            _ => {}
        }
        r
    }

    fn scan(&mut self) -> Result<()> {
        let map = (self.clusters as usize + 2).div_ceil(8);
        let (mut used, mut seen) = (zeros(map)?, zeros(map)?);
        let mut free = 0;
        let mut buf = zeros(128 * SECTOR)?;
        let sectors = (self.clusters + 2).div_ceil(128);
        for s in (0..sectors).step_by(128) {
            let n = (sectors - s).min(128);
            let part = &mut buf[..n as usize * SECTOR];
            self.dev.read((self.fat_start + s) as u64, part)?;
            for (c, e) in (s * 128..self.clusters + 2).zip(part.chunks_exact(4)) {
                if c < 2 || u32_at(e, 0) & END != 0 {
                    used[c as usize / 8] |= 1 << (c % 8);
                } else {
                    free += 1;
                }
            }
        }
        // Her küme en çok bir zincirde olabilir; bu, döngüleri de yakalar.
        let mut mark = |c: u32| {
            let twice = bit(&seen, c);
            seen[c as usize / 8] |= 1 << (c % 8);
            if twice { Err(Error::Corrupt) } else { Ok(()) }
        };
        let mut todo = alloc::vec![self.root];
        while let Some(first) = todo.pop() {
            self.walk(first, &mut mark)?;
            let dir = self.load_dir(first)?;
            for s in slots(&dir.buf).0 {
                if !valid_name(&s.name) {
                    return Err(Error::Corrupt);
                }
                if s.is_dir() {
                    todo.push(s.first);
                    continue;
                }
                let n = if s.first == 0 {
                    0
                } else {
                    self.walk(s.first, &mut mark)?
                };
                if s.size as u64 > n as u64 * self.cluster() as u64 {
                    return Err(Error::Corrupt);
                }
            }
        }
        (self.used, self.free) = (used, free);
        Ok(())
    }

    fn open_dir(&mut self, path: &str) -> Result<Dir> {
        let mut dir = self.load_dir(self.root)?;
        for name in path.split('/').filter(|p| !p.is_empty()) {
            let list = slots(&dir.buf).0;
            let s = find(&list, name).ok_or(Error::NotFound)?;
            if !s.is_dir() {
                return Err(Error::NotDir);
            }
            dir = self.load_dir(s.first)?;
        }
        Ok(dir)
    }

    fn load_dir(&mut self, first: u32) -> Result<Dir> {
        let (mut clus, max) = (Vec::new(), MAX_DIR / self.cluster());
        self.walk(first, |c| {
            clus.push(c);
            if clus.len() > max {
                Err(Error::Corrupt)
            } else {
                Ok(())
            }
        })?;
        let buf = self.read_data(&clus, clus.len() * self.cluster())?;
        Ok(Dir { clus, buf })
    }

    /// Ada yer bulur; girdiler eklenmiş içeriği ve kısa girdinin sırasını döndürür.
    fn place(&self, dir: &Dir, list: &[Slot], end: usize, name: &str) -> Result<(Vec<u8>, usize)> {
        if !valid_name(name) {
            return Err(Error::BadName);
        }
        let set = ad::entries(name, list);
        let n = set.len() / 32;
        let mut new = dir.buf.clone();
        // Silinmiş girdilerin yeri, yalnız tek sektöre sığıyorsa: öyle yazma bölünmez olur.
        let mut run = 0;
        let gap = (0..end).find(|i| {
            run = if i % 16 == 0 { 0 } else { run };
            run = if new[i * 32] == 0xE5 { run + 1 } else { 0 };
            run == n
        });
        let at = gap.map_or(end, |i| i + 1 - n);
        if at == end {
            // Bitiş işaretinden sonrası çöp olabilir, görünür olmasın.
            new[end * 32..].fill(0);
            let size = ((end + n) * 32)
                .next_multiple_of(self.cluster())
                .max(new.len());
            if size > MAX_DIR {
                return Err(Error::NoSpace);
            }
            new.resize(size, 0);
        }
        new[at * 32..][..set.len()].copy_from_slice(&set);
        Ok((new, at + n - 1))
    }

    /// Klasörün değişen sektörlerini yazar. Sondan başa gider: eklerken ilk sektör yazılana
    /// kadar gerisi bitiş işaretinin arkasında, silerken kısa girdi en önce gider.
    fn save_dir(&mut self, dir: &Dir, new: &[u8]) -> Result<()> {
        let (old_tail, grown) = new.split_at(dir.buf.len());
        if !grown.is_empty() {
            let extra = self.new_chain(grown.len() / self.cluster(), grown)?;
            self.fat_set(dir.clus[dir.clus.len() - 1], extra[0])?;
            self.sync_fat()?;
            self.dev.flush()?;
        }
        let pairs = dir
            .buf
            .chunks_exact(SECTOR)
            .zip(old_tail.chunks_exact(SECTOR));
        for (i, (old, new)) in pairs.enumerate().rev() {
            if old != new {
                let lba =
                    self.lba(dir.clus[i / self.spc as usize]) + (i % self.spc as usize) as u64;
                self.dev.write(lba, new)?;
                self.dev.flush()?;
            }
        }
        Ok(())
    }

    fn fill(&self, e: &mut [u8], attr: u8, first: u32, size: u32) {
        let (date, time) = (self.stamp.0.to_le_bytes(), self.stamp.1.to_le_bytes());
        if e[16..18] == [0; 2] {
            e[14..16].copy_from_slice(&time);
            e[16..18].copy_from_slice(&date);
        }
        e[11] |= attr;
        e[18..20].copy_from_slice(&date);
        e[20..22].copy_from_slice(&first.to_le_bytes()[2..]);
        e[22..24].copy_from_slice(&time);
        e[24..26].copy_from_slice(&date);
        e[26..28].copy_from_slice(&first.to_le_bytes()[..2]);
        e[28..32].copy_from_slice(&size.to_le_bytes());
    }

    fn lba(&self, c: u32) -> u64 {
        self.data as u64 + (c - 2) as u64 * self.spc as u64
    }

    /// Bitişik kümeleri tek istekte toplar: (ilk sektör, bayt).
    fn runs(&self, clus: &[u32]) -> Vec<(u64, usize)> {
        let mut out: Vec<(u64, usize)> = Vec::new();
        for c in clus {
            let lba = self.lba(*c);
            match out.last_mut() {
                Some((l, n)) if *l + (*n / SECTOR) as u64 == lba => *n += self.cluster(),
                _ => out.push((lba, self.cluster())),
            }
        }
        out
    }

    fn read_data(&mut self, clus: &[u32], len: usize) -> Result<Vec<u8>> {
        if len > clus.len() * self.cluster() {
            return Err(Error::Corrupt);
        }
        let mut buf = zeros(len.next_multiple_of(SECTOR))?;
        let mut rest = &mut buf[..];
        for (lba, n) in self.runs(clus) {
            let (part, r) = rest.split_at_mut(n.min(rest.len()));
            if part.is_empty() {
                break;
            }
            self.dev.read(lba, part)?;
            rest = r;
        }
        buf.truncate(len);
        Ok(buf)
    }

    /// Kümeleri ayırır, veriyi ve zinciri yazar; dönünce kalıcıdır ama hiçbir girdi göstermez.
    fn new_chain(&mut self, n: usize, data: &[u8]) -> Result<Vec<u32>> {
        if n == 0 {
            return Ok(Vec::new());
        }
        if n > self.free as usize {
            return Err(Error::NoSpace);
        }
        let mut clus = Vec::with_capacity(n);
        for _ in 0..n {
            let c = self.next_free();
            self.used[c as usize / 8] |= 1 << (c % 8);
            self.free -= 1;
            self.hint = c;
            clus.push(c);
        }
        let mut rest = data;
        for (lba, n) in self.runs(&clus) {
            let (part, r) = rest.split_at(n.min(rest.len()));
            let (whole, tail) = part.split_at(part.len() / SECTOR * SECTOR);
            if !whole.is_empty() {
                self.dev.write(lba, whole)?;
            }
            if !tail.is_empty() {
                let mut last = [0; SECTOR];
                last[..tail.len()].copy_from_slice(tail);
                self.dev.write(lba + (whole.len() / SECTOR) as u64, &last)?;
            }
            rest = r;
        }
        for (i, c) in clus.iter().enumerate() {
            self.fat_set(*c, clus.get(i + 1).copied().unwrap_or(END))?;
        }
        self.sync_fat()?;
        self.dev.flush()?;
        Ok(clus)
    }

    /// Boş küme olduğu bilinirken çağrılır.
    fn next_free(&self) -> u32 {
        let (mut c, end) = (self.hint, self.clusters + 2);
        loop {
            if c >= end {
                c = 2;
            }
            if c.is_multiple_of(8) && self.used[c as usize / 8] == 0xFF {
                c += 8;
            } else if bit(&self.used, c) {
                c += 1;
            } else {
                return c;
            }
        }
    }

    /// Yazmaya başlamadan yer var mı bakar; FSInfo'daki sayıyı "bilinmiyor" yapar ki yarıda
    /// kalınırsa yanlış sayı kalmasın.
    fn reserve(&mut self, clusters: usize) -> Result<()> {
        if clusters > self.free as usize {
            return Err(Error::NoSpace);
        }
        if !self.info_open {
            self.write_info(UNKNOWN, UNKNOWN)?;
            self.dev.flush()?;
            self.info_open = true;
        }
        Ok(())
    }

    fn write_info(&mut self, free: u32, next: u32) -> Result<()> {
        if let Some(lba) = self.info {
            let mut b = [0; SECTOR];
            self.dev.read(lba as u64, &mut b)?;
            b[488..492].copy_from_slice(&free.to_le_bytes());
            b[492..496].copy_from_slice(&next.to_le_bytes());
            self.dev.write(lba as u64, &b)?;
        }
        Ok(())
    }

    /// Artık hiçbir girdinin göstermediği zinciri boşaltır.
    fn release(&mut self, first: u32) -> Result<()> {
        if first == 0 {
            return Ok(());
        }
        for c in self.chain(first)? {
            self.fat_set(c, 0)?;
            self.used[c as usize / 8] &= !(1 << (c % 8));
            self.free += 1;
        }
        self.sync_fat()
    }

    fn chain(&mut self, first: u32) -> Result<Vec<u32>> {
        let mut out = Vec::new();
        self.walk(first, |c| {
            out.push(c);
            Ok(())
        })?;
        Ok(out)
    }

    /// Zinciri gezer, uzunluğunu döndürür.
    fn walk(&mut self, first: u32, mut f: impl FnMut(u32) -> Result<()>) -> Result<u32> {
        let (mut c, mut n) = (first, 0);
        loop {
            // Döngü olsa da en geç küme sayısında durur.
            if !(2..self.clusters + 2).contains(&c) || n == self.clusters {
                return Err(Error::Corrupt);
            }
            f(c)?;
            n += 1;
            let i = c as usize % 128 * 4;
            c = u32_at(&self.fat_sector(c / 128)?.0, i) & END;
            if c >= 0x0FFF_FFF8 {
                return Ok(n);
            }
        }
    }

    fn fat_sector(&mut self, s: u32) -> Result<&mut ([u8; SECTOR], bool)> {
        if self.cache.len() >= 2048 && !self.cache.contains_key(&s) {
            self.cache.retain(|_, (_, dirty)| *dirty);
        }
        if !self.cache.contains_key(&s) {
            debug_assert!(s < self.fat_len);
            let mut b = [0; SECTOR];
            self.dev.read((self.fat_start + s) as u64, &mut b)?;
            self.cache.insert(s, (b, false));
        }
        self.cache.get_mut(&s).ok_or(Error::Corrupt)
    }

    /// Yalnız bellekte değiştirir; üstteki 4 bit korunur.
    fn fat_set(&mut self, c: u32, v: u32) -> Result<()> {
        let (b, dirty) = self.fat_sector(c / 128)?;
        let i = c as usize % 128 * 4;
        let v = u32_at(b, i) & !END | v;
        b[i..i + 4].copy_from_slice(&v.to_le_bytes());
        *dirty = true;
        Ok(())
    }

    /// Değişen FAT sektörlerini bütün kopyalara yazar.
    fn sync_fat(&mut self) -> Result<()> {
        for copy in 0..self.copies {
            for (s, (b, dirty)) in &self.cache {
                if *dirty {
                    self.dev
                        .write((self.fat_start + copy * self.fat_len + s) as u64, b)?;
                }
            }
        }
        self.cache
            .values_mut()
            .for_each(|(_, dirty)| *dirty = false);
        Ok(())
    }
}

/// `/a/b/c` -> (`/a/b`, `c`)
fn split(path: &str) -> Result<(&str, &str)> {
    let p = path.trim_end_matches('/');
    match p.rsplit_once('/').unwrap_or(("", p)) {
        (_, "") => Err(Error::IsDir),
        r => Ok(r),
    }
}
