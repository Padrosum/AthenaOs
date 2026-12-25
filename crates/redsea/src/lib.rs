//! RedSea, TempleOS'un dosya sistemi, `no_std`.
//!
//! Kaynak: kamu malı TempleOS (github.com/cia-foundation/TempleOS): `Doc/RedSea.DD`,
//! `Kernel/KernelA.HH`, `Kernel/BlkDev/{FileSysRedSea,DskStrA,DskAddDev}.HC`, `Kernel/KDate.HC`,
//! `Kernel/StrA.HC`, `Adam/Opt/Boot/DskISORedSea.HC`. Yalnız biçim alındı.
//!
//! Biçim (little-endian, sektör = küme = 512 bayt):
//! - Önyükleme sektörü: 3. bayt 0x88; 8'den başlayarak i64 `drv_offset`, `sects`, `root_clus`,
//!   `bitmap_sects`, `unique_id`; sonda 0x55AA.
//! - Bit haritası 1. sektörden `bitmap_sects` sektördür; 1 = dolu. 0. bit birimin
//!   `bitmap_sects`'inci sektörüdür (haritanın son sektörü, hep dolu), 1. bit ilk veri sektörü.
//! - Küme numaraları mutlaktır: birime göre sektör + `drv_offset`.
//! - Dizin girdisi 64 bayt: u16 öznitelik, 38 bayt ad (sıfırla biter), i64 küme, i64 boy,
//!   u32 günün kesri (2^-32 gün), i32 0 yılından beri gün.
//! - Öznitelik: 0x10 klasör, 0x100 silinmiş, 0x400 sıkıştırılmış (`.Z`), 0x800 bitişik.
//! - Dosyalar bitişiktir. Boş dosyanın kümesi -1'dir. Klasörün 0. girdisi kendisi, 1. girdisi
//!   `..`'dır; ilk baytı 0 olan ad listeyi bitirir. `..`'nın kümesi eskimiş olabilir, okunmaz.
//! - Tanıma: MBR bölüm türü 0x88 (ya da önyükleme sektörü imzalı FAT32 türü). ISO'da (`CD001`)
//!   birim 88. sektörden başlar ve `drv_offset` 88'dir.
//!
//! Diskteki hiçbir değere güvenilmez. Okuma yalnız okuduğu yolu denetler. İlk yazmadan önce bütün
//! ağaç taranır; taşan ya da çakışan dosya varsa hiçbir şey yazılmaz ([`Error::Corrupt`]).
//! Yazma sırası, elektrik her an kesilse de eski ya da yeni dosyayı bırakır; en kötü sonuç
//! haritada dolu kalan sahipsiz sektörlerdir.
#![no_std]
extern crate alloc;

mod arc;

use alloc::string::String;
use alloc::vec::Vec;
pub use arc::expand;
use blok::{BlockDev, SECTOR, bolum};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Dev(blok::Error),
    NotRedSea,
    /// Birim ya da `.Z` verisi tutarsız.
    Corrupt,
    NotFound,
    Exists,
    IsDir,
    NotDir,
    NotEmpty,
    /// Yeterince uzun bitişik boş alan yok.
    NoSpace,
    BadName,
    /// Belleğe sığmıyor.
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
            Error::NotRedSea => "RedSea değil",
            Error::Corrupt => "dosya sistemi bozuk",
            Error::NotFound => "bulunamadı",
            Error::Exists => "zaten var",
            Error::IsDir => "bu bir klasör",
            Error::NotDir => "klasör değil",
            Error::NotEmpty => "klasör boş değil",
            Error::NoSpace => "disk dolu",
            Error::BadName => "ad RedSea'ye uymuyor",
            Error::TooBig => "sığmayacak kadar büyük",
        })
    }
}

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    /// Diskteki boy; `.Z` dosyasında sıkıştırılmış boydur.
    pub size: u64,
    pub unix_ms: i64,
}

const ENTRY: usize = 64;
const NAME_LEN: usize = 38;
const DIR: u16 = 0x10;
const DELETED: u16 = 0x100;
const COMPRESSED: u16 = 0x400;
const CONTIGUOUS: u16 = 0x800;
/// Klasör boyu sınırı (65536 girdi).
const MAX_DIR: u64 = 4 << 20;
/// ISO imajında birimin başladığı sektör.
const ISO_START: u64 = 88;
/// TempleOS takviminde 1.1.1970.
const EPOCH_DAY: i64 = 719_527;
const DAY_MS: i64 = 86_400_000;

fn le64(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(core::array::from_fn(|k| b[i + k]))
}

fn put64(b: &mut [u8], i: usize, v: u64) {
    b[i..i + 8].copy_from_slice(&v.to_le_bytes());
}

fn bit(map: &[u8], i: u64) -> bool {
    map[i as usize / 8] >> (i % 8) & 1 != 0
}

fn set_bit(map: &mut [u8], i: u64, on: bool) {
    let mask = 1 << (i % 8);
    let b = &mut map[i as usize / 8];
    *b = if on { *b | mask } else { *b & !mask };
}

fn zeros(n: usize) -> Result<Vec<u8>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| Error::TooBig)?;
    v.resize(n, 0);
    Ok(v)
}

/// Bir sektör bu biçimin önyükleme sektörü mü?
pub fn is_redsea(boot: &[u8]) -> bool {
    boot.len() >= SECTOR && boot[3] == 0x88 && boot[510..512] == [0x55, 0xAA]
}

/// Diskte ya da ISO imajında ilk RedSea birimini arar. Hiçbir şey yazmaz.
pub fn find<D: BlockDev>(dev: &mut D) -> Result<Option<bolum::Region>> {
    let total = dev.sectors();
    let mut b = [0; SECTOR];
    let mut at = |dev: &mut D, lba: u64| -> Result<Option<bolum::Region>> {
        if lba >= total {
            return Ok(None);
        }
        dev.read(lba, &mut b)?;
        let len = le64(&b, 16);
        Ok((is_redsea(&b) && len <= total - lba).then_some(bolum::Region { start: lba, len }))
    };
    if let Some(r) = at(dev, 0)? {
        return Ok(Some(r));
    }
    for region in bolum::scan(dev)? {
        if let Some(r) = at(dev, region.start)? {
            return Ok(Some(r));
        }
    }
    if total > ISO_START {
        let mut pvd = [0; SECTOR];
        dev.read(64, &mut pvd)?;
        if &pvd[1..6] == b"CD001" {
            return at(dev, ISO_START);
        }
    }
    Ok(None)
}

/// Aygıtın tamamına boş bir birim yazar.
pub fn format<D: BlockDev>(dev: &mut D) -> Result<()> {
    format_at(dev, 0)
}

/// `format`, ama birim diskin `drv_offset`'inci sektöründen başlayan bir bölümse.
pub fn format_at<D: BlockDev>(dev: &mut D, drv_offset: u64) -> Result<()> {
    let sects = dev.sectors();
    let bm = sects.div_ceil(SECTOR as u64 * 8);
    if sects < bm + 2 || drv_offset >= 1 << 48 {
        return Err(Error::NoSpace);
    }
    let root = drv_offset + bm + 1;

    let zero = [0; SECTOR];
    for at in 0..=bm {
        dev.write(at, &zero)?;
    }
    let mut s = [0; SECTOR];
    s[0] = 3;
    dev.write(1, &s)?;
    let mut dir = [0; SECTOR];
    put_entry(
        &mut dir[..ENTRY],
        DIR | CONTIGUOUS,
        b".",
        root,
        SECTOR as u64,
    );
    put_entry(&mut dir[ENTRY..][..ENTRY], DIR | CONTIGUOUS, b"..", root, 0);
    dev.write(bm + 1, &dir)?;
    dev.flush()?;

    // Önyükleme sektörü en son: yarıda kalan biçimleme birim gibi görünmez.
    let mut b = [0; SECTOR];
    b[3] = 0x88;
    for (i, v) in [drv_offset, sects, root, bm].into_iter().enumerate() {
        put64(&mut b, 8 + i * 8, v);
    }
    b[510..].copy_from_slice(&[0x55, 0xAA]);
    dev.write(0, &b)?;
    Ok(dev.flush()?)
}

fn put_entry(e: &mut [u8], attr: u16, name: &[u8], clus: u64, size: u64) {
    e.fill(0);
    e[..2].copy_from_slice(&attr.to_le_bytes());
    e[2..2 + name.len()].copy_from_slice(name);
    put64(e, 40, clus);
    put64(e, 48, size);
}

/// Adı TempleOS kabul eder mi: 1–37 bayt, `char_bmp_filename` kümesinden.
pub fn valid_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..")
        && name.len() < NAME_LEN
        && name
            .bytes()
            .all(|c| c >= b' ' && !b"\"*/:<=>?\\|\x7F".contains(&c))
}

/// UTF-8 değilse (TempleOS'un 8 bitlik harfleri) her bayt bir harftir.
fn decode(name: &[u8]) -> String {
    match core::str::from_utf8(name) {
        Ok(s) => s.into(),
        Err(_) => name.iter().map(|&b| b as char).collect(),
    }
}

fn name_of(e: &[u8]) -> &[u8] {
    let name = &e[2..2 + NAME_LEN];
    &name[..name.iter().position(|&b| b == 0).unwrap_or(NAME_LEN)]
}

fn attr_of(e: &[u8]) -> u16 {
    u16::from_le_bytes([e[0], e[1]])
}

/// Canlı girdiler (sıra, 64 bayt) ve listeyi bitiren girdinin sırası.
fn slots(buf: &[u8]) -> (impl Iterator<Item = (usize, &[u8])>, usize) {
    let all = buf.as_chunks::<ENTRY>().0;
    let end = all.iter().position(|e| e[2] == 0).unwrap_or(all.len());
    let live = all[..end]
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(_, e)| attr_of(*e) & DELETED == 0 && !matches!(name_of(*e), b"." | b".."))
        .map(|(i, e)| (i, &e[..]));
    (live, end)
}

fn lookup<'a>(buf: &'a [u8], name: &str) -> Option<(usize, &'a [u8])> {
    slots(buf).0.find(|(_, e)| decode(name_of(e)) == name)
}

struct Dir {
    /// Birime göre ilk sektör.
    start: u64,
    buf: Vec<u8>,
    /// Üst klasörde bu klasörü gösteren girdi: (sektör, bayt). Kökte yok.
    link: Option<(u64, usize)>,
}

struct Map {
    /// Diskteki bit haritasının kopyası.
    disk: Vec<u8>,
    /// Harita ∪ ağaçtaki dosyalar: ayırma yalnız ikisinde de boş olan sektörden yapılır.
    used: Vec<u8>,
}

/// Bağlı birim. Yollar `/a/b` biçimindedir, kök `/` ya da boş dizgidir. Adlar harf boyuna duyarlı.
pub struct RedSea<D> {
    dev: D,
    base: u64,
    sects: u64,
    bm: u64,
    root: u64,
    /// İlk yazmaya kadar boş.
    map: Option<Map>,
    stamp: (u32, i32),
}

impl<D: BlockDev> RedSea<D> {
    /// `dev`'in 0. sektörü önyükleme sektörüdür. Hiçbir şey yazmaz.
    pub fn mount(mut dev: D) -> Result<Self> {
        let mut b = [0; SECTOR];
        dev.read(0, &mut b)?;
        let [base, sects, root, bm] = core::array::from_fn(|i| le64(&b, 8 + i * 8));
        if !is_redsea(&b)
            || base >= 1 << 48
            || sects > dev.sectors()
            || bm == 0
            || bm >= sects
            // Harita bütün veri sektörlerini kapsamalı.
            || bm.saturating_mul(SECTOR as u64 * 8) < sects - bm
        {
            return Err(Error::NotRedSea);
        }
        let root = root
            .checked_sub(base)
            .filter(|r| *r > bm && *r < sects)
            .ok_or(Error::NotRedSea)?;
        Ok(RedSea {
            dev,
            base,
            sects,
            bm,
            root,
            map: None,
            stamp: (0, EPOCH_DAY as i32),
        })
    }

    /// Yeni yazılan dosyaların tarihi.
    pub fn set_clock(&mut self, unix_ms: i64) {
        let day = unix_ms.div_euclid(DAY_MS).saturating_add(EPOCH_DAY);
        let frac = ((unix_ms.rem_euclid(DAY_MS) as u64) << 32) / DAY_MS as u64;
        self.stamp = (frac as u32, i32::try_from(day).unwrap_or(0));
    }

    pub fn list(&mut self, path: &str) -> Result<Vec<Entry>> {
        let dir = self.open_dir(path)?;
        Ok(slots(&dir.buf).0.map(|(_, e)| entry(e)).collect())
    }

    /// Yolun girdisi; kökün girdisi yoktur.
    pub fn stat(&mut self, path: &str) -> Result<Entry> {
        let (parent, name) = split(path)?;
        let dir = self.open_dir(parent)?;
        lookup(&dir.buf, name)
            .map(|(_, e)| entry(e))
            .ok_or(Error::NotFound)
    }

    /// Diskteki baytlar; `.Z` dosyasını [`expand`] açar.
    pub fn read(&mut self, path: &str) -> Result<Vec<u8>> {
        let (parent, name) = split(path)?;
        let dir = self.open_dir(parent)?;
        let (_, e) = lookup(&dir.buf, name).ok_or(Error::NotFound)?;
        if attr_of(e) & DIR != 0 {
            return Err(Error::IsDir);
        }
        let (start, n) = self.extent(e)?;
        let mut buf = zeros(n as usize * SECTOR)?;
        if n != 0 {
            self.dev.read(start, &mut buf)?;
        }
        buf.truncate(le64(e, 48) as usize);
        Ok(buf)
    }

    /// Dosyayı bütünüyle yazar; varsa değiştirir. Üst klasör var olmalı. Baytlar olduğu gibi
    /// yazılır: `.Z` adlı dosyaya sıkıştırılmış veri vermek çağıranın işidir.
    pub fn write(&mut self, path: &str, data: &[u8]) -> Result<()> {
        self.change(|fs| {
            let (parent, name) = split(path)?;
            let dir = fs.open_dir(parent)?;
            let (slot, attr, old) = match lookup(&dir.buf, name) {
                Some((_, e)) if attr_of(e) & DIR != 0 => return Err(Error::IsDir),
                Some((i, e)) => (
                    Some(i),
                    attr_of(e),
                    Some((fs.extent(e)?, name_of(e).to_vec())),
                ),
                None if !valid_name(name) => return Err(Error::BadName),
                None => (None, 0, None),
            };
            let n = data.len().div_ceil(SECTOR) as u64;
            let start = fs.alloc(n)?;
            let whole = data.len() / SECTOR * SECTOR;
            if whole != 0 {
                fs.dev.write(start, &data[..whole])?;
            }
            if whole != data.len() {
                let mut last = [0; SECTOR];
                last[..data.len() - whole].copy_from_slice(&data[whole..]);
                fs.dev.write(start + (whole / SECTOR) as u64, &last)?;
            }
            // Var olan adın baytları korunur.
            let (old, name) = match old {
                Some((ext, bytes)) => (ext, bytes),
                None => ((0, 0), name.as_bytes().to_vec()),
            };
            let dot_z = name.ends_with(b".Z") && name.iter().filter(|&&c| c == b'.').count() > 1;
            let attr = attr & !COMPRESSED | CONTIGUOUS | if dot_z { COMPRESSED } else { 0 };
            let clus = if n == 0 { u64::MAX } else { start + fs.base };
            let e = fs.new_entry(attr, &name, clus, data.len() as u64);
            fs.put(dir, slot, &e, (start, n))?;
            fs.release(old)
        })
    }

    pub fn mkdir(&mut self, path: &str) -> Result<()> {
        self.change(|fs| {
            let (parent, name) = split(path)?;
            let dir = fs.open_dir(parent)?;
            if lookup(&dir.buf, name).is_some() {
                return Err(Error::Exists);
            }
            if !valid_name(name) {
                return Err(Error::BadName);
            }
            let start = fs.alloc(1)?;
            let (attr, me) = (DIR | CONTIGUOUS, start + fs.base);
            let mut body = [0; SECTOR];
            body[..ENTRY].copy_from_slice(&fs.new_entry(attr, name.as_bytes(), me, SECTOR as u64));
            body[ENTRY..2 * ENTRY].copy_from_slice(&fs.new_entry(
                attr,
                b"..",
                dir.start + fs.base,
                0,
            ));
            fs.dev.write(start, &body)?;
            let e = fs.new_entry(attr, name.as_bytes(), me, SECTOR as u64);
            fs.put(dir, None, &e, (start, 1))
        })
    }

    /// Dosyayı ya da boş klasörü siler.
    pub fn remove(&mut self, path: &str) -> Result<()> {
        self.change(|fs| {
            let (parent, name) = split(path)?;
            let dir = fs.open_dir(parent)?;
            let (i, e) = lookup(&dir.buf, name).ok_or(Error::NotFound)?;
            let attr = attr_of(e);
            let old = if attr & DIR != 0 {
                let sub = fs.load_dir(fs.rel(le64(e, 40))?, None)?;
                if slots(&sub.buf).0.next().is_some() {
                    return Err(Error::NotEmpty);
                }
                (sub.start, (sub.buf.len() / SECTOR) as u64)
            } else {
                fs.extent(e)?
            };
            let mut new = <[u8; ENTRY]>::try_from(e).map_err(|_| Error::Corrupt)?;
            new[..2].copy_from_slice(&(attr | DELETED).to_le_bytes());
            fs.patch(dir.start + (i / 8) as u64, i % 8 * ENTRY, &new)?;
            fs.release(old)
        })
    }

    /// Boş sektörlerin toplamı; tek dosya bunun bitişik en uzun parçası kadar olabilir.
    pub fn free_bytes(&mut self) -> Result<u64> {
        self.scan()?;
        let map = self.map.as_ref().ok_or(Error::Corrupt)?;
        let free = (1..self.sects - self.bm)
            .filter(|&i| !bit(&map.used, i))
            .count();
        Ok(free as u64 * SECTOR as u64)
    }

    pub fn total_bytes(&self) -> u64 {
        (self.sects - self.bm - 1) * SECTOR as u64
    }

    pub fn flush(&mut self) -> Result<()> {
        Ok(self.dev.flush()?)
    }

    // ---- İç işler

    /// Yazan işlemlerin kapısı: önce tarama. Yarıda kalırsa bellekteki harita atılır.
    fn change(&mut self, f: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        self.scan()?;
        let r = f(self);
        if r.is_err() {
            self.map = None;
        }
        r
    }

    /// Küme numarasını birime göre sektöre çevirir.
    fn rel(&self, clus: u64) -> Result<u64> {
        clus.checked_sub(self.base)
            .filter(|r| *r > self.bm && *r < self.sects)
            .ok_or(Error::Corrupt)
    }

    /// Girdinin kapladığı alan: (ilk sektör, sektör sayısı).
    fn extent(&self, e: &[u8]) -> Result<(u64, u64)> {
        let size = le64(e, 48);
        if size == 0 {
            return Ok((0, 0));
        }
        let (start, n) = (self.rel(le64(e, 40))?, size.div_ceil(SECTOR as u64));
        if n > self.sects - start {
            return Err(Error::Corrupt);
        }
        Ok((start, n))
    }

    /// Boyunu TempleOS gibi 0. girdiden alır.
    fn load_dir(&mut self, start: u64, link: Option<(u64, usize)>) -> Result<Dir> {
        let mut head = [0; SECTOR];
        self.dev.read(start, &mut head)?;
        let size = le64(&head, 48);
        if le64(&head, 40) != start + self.base
            || size == 0
            || !size.is_multiple_of(SECTOR as u64)
            || size > MAX_DIR
            || size / SECTOR as u64 > self.sects - start
        {
            return Err(Error::Corrupt);
        }
        let mut buf = zeros(size as usize)?;
        self.dev.read(start, &mut buf)?;
        Ok(Dir { start, buf, link })
    }

    fn open_dir(&mut self, path: &str) -> Result<Dir> {
        let mut dir = self.load_dir(self.root, None)?;
        for name in path.split('/').filter(|p| !p.is_empty()) {
            let (i, e) = lookup(&dir.buf, name).ok_or(Error::NotFound)?;
            if attr_of(e) & DIR == 0 {
                return Err(Error::NotDir);
            }
            let link = (dir.start + (i / 8) as u64, i % 8 * ENTRY);
            dir = self.load_dir(self.rel(le64(e, 40))?, Some(link))?;
        }
        Ok(dir)
    }

    /// Haritayı okur ve ağacı gezer. Her sektör en çok bir dosyanın olabilir; döngüyü de bu keser.
    fn scan(&mut self) -> Result<()> {
        if self.map.is_some() {
            return Ok(());
        }
        let bytes = usize::try_from(self.bm * SECTOR as u64).map_err(|_| Error::TooBig)?;
        let mut disk = zeros(bytes)?;
        self.dev.read(1, &mut disk)?;
        let mut seen = zeros(bytes)?;
        let bm = self.bm;
        let mut claim = |(start, n): (u64, u64)| {
            for i in (start..start + n).map(|s| s - bm) {
                if bit(&seen, i) {
                    return Err(Error::Corrupt);
                }
                set_bit(&mut seen, i, true);
            }
            Ok(())
        };
        // (ilk sektör, üst girdideki boy)
        let mut todo = alloc::vec![(self.root, None)];
        while let Some((start, want)) = todo.pop() {
            let dir = self.load_dir(start, None)?;
            if want.is_some_and(|w| w != dir.buf.len() as u64) {
                return Err(Error::Corrupt);
            }
            claim((start, (dir.buf.len() / SECTOR) as u64))?;
            for (_, e) in slots(&dir.buf).0 {
                if attr_of(e) & DIR != 0 {
                    todo.push((self.rel(le64(e, 40))?, Some(le64(e, 48))));
                } else {
                    claim(self.extent(e)?)?;
                }
            }
        }
        for (s, d) in seen.iter_mut().zip(&disk) {
            *s |= d;
        }
        seen[0] |= 1;
        self.map = Some(Map { disk, used: seen });
        Ok(())
    }

    /// En az artanlı bitişik boşluğu bellekte ayırır; diske `put` işler.
    fn alloc(&mut self, n: u64) -> Result<u64> {
        if n == 0 {
            return Ok(0);
        }
        let map = self.map.as_mut().ok_or(Error::Corrupt)?;
        let end = self.sects - self.bm;
        let (mut best, mut run): (Option<(u64, u64)>, u64) = (None, 0);
        for i in 1..=end {
            if i < end && !bit(&map.used, i) {
                run += 1;
                continue;
            }
            if run >= n && best.is_none_or(|(_, len)| run < len) {
                best = Some((i - run, run));
            }
            run = 0;
        }
        let (first, _) = best.ok_or(Error::NoSpace)?;
        (first..first + n).for_each(|i| set_bit(&mut map.used, i, true));
        Ok(first + self.bm)
    }

    /// Alanı diskteki haritada dolu ya da boş yapar.
    fn mark(&mut self, (start, n): (u64, u64), on: bool) -> Result<()> {
        if n == 0 {
            return Ok(());
        }
        let map = self.map.as_mut().ok_or(Error::Corrupt)?;
        let (first, last) = (start - self.bm, start - self.bm + n - 1);
        for i in first..=last {
            set_bit(&mut map.disk, i, on);
            set_bit(&mut map.used, i, on);
        }
        let bits = SECTOR as u64 * 8;
        let (from, to) = ((first / bits) as usize, (last / bits) as usize);
        self.dev
            .write(1 + from as u64, &map.disk[from * SECTOR..(to + 1) * SECTOR])?;
        Ok(())
    }

    fn release(&mut self, extent: (u64, u64)) -> Result<()> {
        self.mark(extent, false)
    }

    /// Tek sektörde bir parçayı değiştirir: bütün değişikliklerin görünür olduğu an.
    fn patch(&mut self, lba: u64, at: usize, bytes: &[u8]) -> Result<()> {
        let mut s = [0; SECTOR];
        self.dev.read(lba, &mut s)?;
        s[at..at + bytes.len()].copy_from_slice(bytes);
        self.dev.write(lba, &s)?;
        Ok(self.dev.flush()?)
    }

    fn new_entry(&self, attr: u16, name: &[u8], clus: u64, size: u64) -> [u8; ENTRY] {
        let mut e = [0; ENTRY];
        put_entry(&mut e, attr, name, clus, size);
        e[56..60].copy_from_slice(&self.stamp.0.to_le_bytes());
        e[60..].copy_from_slice(&self.stamp.1.to_le_bytes());
        e
    }

    /// Girdiyi `slot`'a, yoksa boş yere koyar. `data` girdinin göstereceği, yazılmış alandır.
    fn put(
        &mut self,
        dir: Dir,
        slot: Option<usize>,
        e: &[u8; ENTRY],
        data: (u64, u64),
    ) -> Result<()> {
        let cap = dir.buf.len() / ENTRY;
        let end = slots(&dir.buf).1;
        let deleted = (1..end).find(|i| attr_of(&dir.buf[i * ENTRY..]) & DELETED != 0);
        // Sona eklerken arkada bir bitiş girdisi kalmalı (TempleOS sınıra bakmadan arar).
        let slot = slot.or(deleted).or((end + 1 < cap).then_some(end));
        let Some(i) = slot else {
            return self.grow(dir, end, e, data);
        };
        self.mark(data, true)?;
        // Bitiş girdisinden sonrası çöp olabilir; yenisi önce sıfırlanır.
        if i == end && i + 1 < cap {
            let next = i + 1;
            self.patch(dir.start + (next / 8) as u64, next % 8 * ENTRY, &[0; ENTRY])?;
        }
        self.dev.flush()?;
        self.patch(dir.start + (i / 8) as u64, i % 8 * ENTRY, e)
    }

    /// Klasörü bir sektör büyütüp yeni yere yazar, sonra tek sektörle oraya geçer.
    fn grow(&mut self, dir: Dir, end: usize, e: &[u8; ENTRY], data: (u64, u64)) -> Result<()> {
        let old = (dir.start, (dir.buf.len() / SECTOR) as u64);
        let n = old.1 + 1;
        let size = n * SECTOR as u64;
        if size > MAX_DIR {
            return Err(Error::NoSpace);
        }
        let start = self.alloc(n)?;
        let clus = start + self.base;
        let mut buf = zeros(size as usize)?;
        buf[..end * ENTRY].copy_from_slice(&dir.buf[..end * ENTRY]);
        buf[end * ENTRY..][..ENTRY].copy_from_slice(e);
        put64(&mut buf, 40, clus);
        put64(&mut buf, 48, size);
        // Kökün `..`'sı kendisidir.
        if dir.link.is_none() && name_of(&buf[ENTRY..]) == b".." {
            put64(&mut buf, ENTRY + 40, clus);
        }
        self.dev.write(start, &buf)?;
        self.mark((start, n), true)?;
        self.mark(data, true)?;
        self.dev.flush()?;
        match dir.link {
            Some((lba, at)) => {
                let mut link = [0; 16];
                put64(&mut link, 0, clus);
                put64(&mut link, 8, size);
                self.patch(lba, at + 40, &link)?;
            }
            None => {
                self.patch(0, 24, &clus.to_le_bytes())?;
                self.root = start;
            }
        }
        self.release(old)
    }
}

fn entry(e: &[u8]) -> Entry {
    let frac = u64::from(u32::from_le_bytes([e[56], e[57], e[58], e[59]]));
    let day = i64::from(i32::from_le_bytes([e[60], e[61], e[62], e[63]]));
    Entry {
        name: decode(name_of(e)),
        is_dir: attr_of(e) & DIR != 0,
        size: le64(e, 48),
        unix_ms: (day - EPOCH_DAY) * DAY_MS + ((frac * DAY_MS as u64) >> 32) as i64,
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
