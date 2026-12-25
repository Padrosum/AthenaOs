//! LUKS2 birimi. Yalnız `cryptsetup`ın AES-XTS birimleri açılır; başlığa hiç yazılmaz, bu yüzden
//! elektrik kesilmesi parolayı bozamaz. Biçim: "LUKS2 On-Disk Format Specification" 1.1.
#![no_std]
extern crate alloc;

use aes::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use aes::{Aes256, Block};
use alloc::string::String;
use alloc::vec::Vec;
use blok::{BlockDev, SECTOR};
use core::fmt;
use serde_json::Value;
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Io(blok::Error),
    /// Başlık okunamadı ya da özeti tutmuyor.
    Corrupt,
    /// Bizim açamadığımız bir şifre, sektör boyu ya da anahtar türü.
    Unsupported,
    WrongPassword,
    Memory,
}

impl From<blok::Error> for Error {
    fn from(e: blok::Error) -> Self {
        Error::Io(e)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::Io(e) => return e.fmt(f),
            Error::Corrupt => "şifreli bölümün başlığı bozuk",
            Error::Unsupported => "bu şifreleme türü desteklenmiyor",
            Error::WrongPassword => "parola yanlış",
            Error::Memory => "parolayı denemeye bellek yetmiyor",
        })
    }
}

pub type Result<T> = core::result::Result<T, Error>;

const BIN: usize = 4096;
/// Belirtimin izin verdiği en büyük başlık.
const MAX_HEADER: u64 = 4 << 20;
/// AES-256-XTS: iki 32 baytlık anahtar.
const KEY: usize = 64;

pub struct Header {
    pub label: String,
    json: Value,
}

fn be(b: &[u8]) -> u64 {
    b.iter().fold(0, |n, x| n << 8 | u64::from(*x))
}

fn header_at<D: BlockDev>(dev: &mut D, at: u64, magic: &[u8; 6]) -> Result<Header> {
    let mut head = alloc::vec![0; BIN];
    dev.read(at / SECTOR as u64, &mut head)?;
    let size = be(&head[8..16]);
    if head[..6] != *magic || be(&head[6..8]) != 2 || be(&head[256..264]) != at {
        return Err(Error::Corrupt);
    }
    if !(16 << 10..=MAX_HEADER).contains(&size) || !size.is_power_of_two() || &head[72..79] != b"sha256\0" {
        return Err(Error::Unsupported);
    }
    let mut all = head;
    all.resize(size as usize, 0);
    dev.read((at + BIN as u64) / SECTOR as u64, &mut all[BIN..])?;
    let sum: [u8; 32] = all[448..480].try_into().unwrap();
    all[448..512].fill(0);
    if Sha256::digest(&all)[..] != sum {
        return Err(Error::Corrupt);
    }
    let text = |b: &[u8]| String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap_or(b)).into_owned();
    let json = all[BIN..].split(|c| *c == 0).next().unwrap_or(&[]);
    let json = serde_json::from_slice(json).map_err(|_| Error::Corrupt)?;
    Ok(Header { label: text(&all[24..72]), json })
}

/// LUKS2 birimi değilse `None`. Birinci başlık bozuksa yedeği kullanılır.
pub fn probe<D: BlockDev>(dev: &mut D) -> Option<Header> {
    const FIRST: &[u8; 6] = b"LUKS\xba\xbe";
    const SECOND: &[u8; 6] = b"SKUL\xba\xbe";
    header_at(dev, 0, FIRST).ok().or_else(|| {
        // Yedeğin yeri başlığın boyudur; birincisi bozukken olası boyların hepsine bakılır.
        (14..=22).find_map(|n| header_at(dev, 1 << n, SECOND).ok())
    })
}

/// JSON'daki 64 bitlik sayılar dizgidir, küçükler sayı.
fn num(v: &Value) -> Result<u64> {
    v.as_u64().or_else(|| v.as_str()?.parse().ok()).ok_or(Error::Corrupt)
}

fn small(v: &Value) -> Result<u32> {
    num(v)?.try_into().map_err(|_| Error::Corrupt)
}

fn base64(v: &Value) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let (mut bits, mut n) = (0u32, 0);
    for c in v.as_str().ok_or(Error::Corrupt)?.bytes().filter(|c| *c != b'=') {
        let d = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err(Error::Corrupt),
        };
        bits = bits << 6 | u32::from(d);
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    Ok(out)
}

fn derive(kdf: &Value, pass: &[u8]) -> Result<Zeroizing<[u8; KEY]>> {
    let mut out = Zeroizing::new([0; KEY]);
    let salt = base64(&kdf["salt"])?;
    let algorithm = match kdf["type"].as_str() {
        Some("argon2id") => argon2::Algorithm::Argon2id,
        Some("argon2i") => argon2::Algorithm::Argon2i,
        Some("pbkdf2") if kdf["hash"] == "sha256" => {
            pbkdf2::pbkdf2_hmac::<Sha256>(pass, &salt, small(&kdf["iterations"])?, &mut *out);
            return Ok(out);
        }
        _ => return Err(Error::Unsupported),
    };
    let params = argon2::Params::new(small(&kdf["memory"])?, small(&kdf["time"])?, small(&kdf["cpus"])?, Some(KEY))
        .map_err(|_| Error::Corrupt)?;
    let mut memory = Vec::new();
    let blocks = params.block_count();
    memory.try_reserve_exact(blocks).map_err(|_| Error::Memory)?;
    memory.resize(blocks, argon2::Block::default());
    argon2::Argon2::new(algorithm, argon2::Version::V0x13, params)
        .hash_password_into_with_memory(pass, &salt, &mut *out, &mut memory)
        .map_err(|_| Error::Corrupt)?;
    Ok(out)
}

/// Anahtarı `stripes` parçaya yayılmış halinden toplar (LUKS1 AF, SHA-256).
fn merge(parts: &[u8]) -> Zeroizing<[u8; KEY]> {
    let mut d = Zeroizing::new([0; KEY]);
    let last = parts.len() / KEY - 1;
    for (i, p) in parts.chunks_exact(KEY).enumerate() {
        d.iter_mut().zip(p).for_each(|(a, b)| *a ^= b);
        if i < last {
            for (n, c) in d.chunks_mut(32).enumerate() {
                let h = Sha256::new().chain_update((n as u32).to_be_bytes()).chain_update(&*c).finalize();
                c.copy_from_slice(&h);
            }
        }
    }
    d
}

fn is_xts(v: &Value) -> bool {
    v["encryption"] == "aes-xts-plain64"
}

impl Header {
    /// Parola doğruysa çözülmüş birimi döndürür; yanlışsa aygıtı geri verir.
    pub fn unlock<D: BlockDev>(&self, mut dev: D, pass: &[u8]) -> core::result::Result<Crypt<D>, (D, Error)> {
        match self.open(&mut dev, pass) {
            Ok((xts, start, len)) => Ok(Crypt { dev, xts, start, len, buf: Vec::new() }),
            Err(e) => Err((dev, e)),
        }
    }

    fn open<D: BlockDev>(&self, dev: &mut D, pass: &[u8]) -> Result<(Xts, u64, u64)> {
        let segments = self.json["segments"].as_object().ok_or(Error::Corrupt)?;
        let (id, seg) = segments.iter().next().ok_or(Error::Corrupt)?;
        // Birden çok parça yarım kalmış yeniden şifrelemedir.
        let plain = seg["type"] == "crypt" && is_xts(seg) && num(&seg["sector_size"])? == SECTOR as u64;
        if segments.len() != 1 || !plain || num(&seg["iv_tweak"])? != 0 || !seg["integrity"].is_null() {
            return Err(Error::Unsupported);
        }
        let total = dev.sectors();
        let offset = num(&seg["offset"])?;
        let start = offset / SECTOR as u64;
        let len = match seg["size"].as_str() {
            Some("dynamic") => total.checked_sub(start).ok_or(Error::Corrupt)?,
            _ => num(&seg["size"])? / SECTOR as u64,
        };
        if !offset.is_multiple_of(SECTOR as u64) || start.checked_add(len).is_none_or(|e| e > total) {
            return Err(Error::Corrupt);
        }
        let lists = |v: &Value, id: &str| v.as_array().is_some_and(|l| l.iter().any(|x| x == id));
        let digest = self.json["digests"].as_object().ok_or(Error::Corrupt)?.values();
        let digest = digest.into_iter().find(|d| lists(&d["segments"], id)).ok_or(Error::Corrupt)?;
        if digest["type"] != "pbkdf2" || digest["hash"] != "sha256" {
            return Err(Error::Unsupported);
        }
        let (salt, want) = (base64(&digest["salt"])?, base64(&digest["digest"])?);
        if want.len() != 32 {
            return Err(Error::Corrupt);
        }
        let mut last = Error::Unsupported;
        for (id, slot) in self.json["keyslots"].as_object().ok_or(Error::Corrupt)? {
            if !lists(&digest["keyslots"], id) {
                continue;
            }
            let key = match slot_key(dev, slot, pass) {
                Ok(k) => k,
                Err(e @ Error::Io(_)) => return Err(e),
                Err(e) => {
                    last = e;
                    continue;
                }
            };
            let mut got = [0; 32];
            pbkdf2::pbkdf2_hmac::<Sha256>(&*key, &salt, small(&digest["iterations"])?, &mut got);
            if got[..] == want[..] {
                return Ok((Xts::new(&key), start, len));
            }
            last = Error::WrongPassword;
        }
        Err(last)
    }
}

/// Bir anahtar yuvasından çıkan anahtar; doğru olup olmadığını özet söyler.
fn slot_key<D: BlockDev>(dev: &mut D, slot: &Value, pass: &[u8]) -> Result<Zeroizing<[u8; KEY]>> {
    let (area, af) = (&slot["area"], &slot["af"]);
    let known = slot["type"] == "luks2" && area["type"] == "raw" && af["type"] == "luks1" && af["hash"] == "sha256";
    if !known || !is_xts(area) || num(&area["key_size"])? != KEY as u64 || num(&slot["key_size"])? != KEY as u64 {
        return Err(Error::Unsupported);
    }
    let (offset, stripes) = (num(&area["offset"])?, num(&af["stripes"])?);
    if !offset.is_multiple_of(SECTOR as u64) || !(1..=1 << 16).contains(&stripes) {
        return Err(Error::Corrupt);
    }
    let size = stripes as usize * KEY;
    let mut parts = Zeroizing::new(alloc::vec![0; size.next_multiple_of(SECTOR)]);
    dev.read(offset / SECTOR as u64, &mut parts)?;
    Xts::new(&*derive(&slot["kdf"], pass)?).decrypt(0, &mut parts);
    Ok(merge(&parts[..size]))
}

/// AES-256-XTS, "plain64" sayacıyla: her 512 bayt kendi numarasıyla şifrelenir.
struct Xts {
    data: Aes256,
    tweak: Aes256,
}

impl Xts {
    fn new(key: &[u8; KEY]) -> Self {
        let k = |b: &[u8]| Aes256::new_from_slice(b).unwrap();
        Xts { data: k(&key[..32]), tweak: k(&key[32..]) }
    }

    fn each(&self, first: u64, buf: &mut [u8], f: impl Fn(&mut [Block])) {
        const N: usize = SECTOR / 16;
        for (i, sector) in buf.chunks_exact_mut(SECTOR).enumerate() {
            let mut t = Block::default();
            t[..8].copy_from_slice(&(first + i as u64).to_le_bytes());
            self.tweak.encrypt_block(&mut t);
            let mut t = u128::from_le_bytes(t.into());
            let (mut masks, mut blocks) = ([0u128; N], [Block::default(); N]);
            for ((m, b), src) in masks.iter_mut().zip(&mut blocks).zip(sector.chunks_exact(16)) {
                *m = t;
                *b = (u128::from_le_bytes(src.try_into().unwrap()) ^ t).to_le_bytes().into();
                t = t << 1 ^ (t >> 127) * 0x87;
            }
            f(&mut blocks);
            for ((m, b), dst) in masks.iter().zip(&blocks).zip(sector.chunks_exact_mut(16)) {
                dst.copy_from_slice(&(u128::from_le_bytes((*b).into()) ^ m).to_le_bytes());
            }
        }
    }

    fn decrypt(&self, first: u64, buf: &mut [u8]) {
        self.each(first, buf, |b| self.data.decrypt_blocks(b));
    }

    fn encrypt(&self, first: u64, buf: &mut [u8]) {
        self.each(first, buf, |b| self.data.encrypt_blocks(b));
    }
}

/// Açılmış birim: okurken çözer, yazarken şifreler.
pub struct Crypt<D> {
    dev: D,
    xts: Xts,
    start: u64,
    len: u64,
    buf: Vec<u8>,
}

impl<D: BlockDev> BlockDev for Crypt<D> {
    fn sectors(&self) -> u64 {
        self.len
    }
    fn read(&mut self, lba: u64, buf: &mut [u8]) -> blok::Result<()> {
        blok::check(self.len, lba, buf.len())?;
        self.dev.read(self.start + lba, buf)?;
        self.xts.decrypt(lba, buf);
        Ok(())
    }
    fn write(&mut self, lba: u64, buf: &[u8]) -> blok::Result<()> {
        blok::check(self.len, lba, buf.len())?;
        self.buf.clear();
        self.buf.extend_from_slice(buf);
        self.xts.encrypt(lba, &mut self.buf);
        let r = self.dev.write(self.start + lba, &self.buf);
        // Büyük bir yazmadan sonra tampon elde tutulmaz.
        if self.buf.capacity() > 1 << 20 {
            self.buf = Vec::new();
        }
        r
    }
    fn flush(&mut self) -> blok::Result<()> {
        self.dev.flush()
    }
}

/// Parolayı bellekten siler.
pub fn wipe(s: &mut String) {
    s.zeroize();
}
