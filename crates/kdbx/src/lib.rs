//! KeePass 4 kasası (KDBX4), yalnız okuma. Açılan parolalar bellekten silinerek bırakılır.
//!
//! Sıra: başlık → paroladan anahtar → başlığın ve blokların HMAC'ı → şifre → sıkıştırma → iç başlık →
//! XML. HMAC tutmadan hiçbir şey çözülmez; bozuk ya da kötü niyetli dosya hata verir, çökertmez.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
mod xml;

use aes::{Aes256, Block};
use aes::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit, KeyIvInit, StreamCipher};
use alloc::string::String;
use alloc::vec::Vec;
use chacha20::ChaCha20;
use core::fmt;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256, Sha512};
use zeroize::{Zeroize, Zeroizing};

/// Paroladan anahtar üretirken kabul edilen en büyük bellek. KeePassXC'nin sunduğu üst sınır 1 GB'tır.
const BELLEK: u64 = 1 << 30;
/// Anahtar üretiminin üst sınırları: hazırlanmış bir dosya bilgisayarı saatlerce kilitleyemesin.
const AES_TUR: u64 = 500_000_000;
const ARGON_IS: u64 = 256 << 30;
/// Açılmış içeriğin üst sınırı: ufak bir dosya belleği dolduramasın.
const ICERIK: usize = 128 << 20;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hata {
    /// KeePass dosyası değil.
    Yabanci,
    /// KDBX 3 ya da daha eski.
    Eski,
    /// Yanlış parola (ya da anahtar dosyası da gereken kasa).
    Parola,
    Bozuk,
    /// Bu sürümün tanımadığı şifre ya da anahtar üretimi.
    Desteksiz,
    Bellek,
}

impl fmt::Display for Hata {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Hata::Yabanci => "Bu bir KeePass kasası değil",
            Hata::Eski => "Eski biçimli kasa (KDBX 3): KeePassXC'de KDBX 4 olarak kaydet",
            Hata::Parola => "Parola yanlış. Kasa anahtar dosyası da istiyorsa burada açılmaz",
            Hata::Bozuk => "Kasa dosyası bozuk",
            Hata::Desteksiz => "Kasanın şifreleme türü desteklenmiyor",
            Hata::Bellek => "Kasayı açmaya bellek yetmiyor",
        })
    }
}

pub type Sonuc<T> = Result<T, Hata>;

/// Kaydın bir alanı. `gizli`: dosyada korumalı işaretli.
#[derive(Default)]
pub struct Alan {
    pub ad: String,
    pub deger: Zeroizing<String>,
    pub gizli: bool,
}

#[derive(Default)]
pub struct Kayit {
    /// Kök grubun altındaki yol: `Banka/Kartlar`; kökteyse boş.
    pub grup: String,
    pub baslik: String,
    pub kullanici: Zeroizing<String>,
    pub parola: Zeroizing<String>,
    pub adres: String,
    pub not: Zeroizing<String>,
    /// Öteki alanlar, dosyadaki sırayla.
    pub diger: Vec<Alan>,
}

pub struct Kasa {
    pub ad: String,
    /// Başlığa göre sıralı; geçmiş sürümler ve çöp kutusu yoktur.
    pub kayitlar: Vec<Kayit>,
}

/// Baştan parça parça okur; yetmezse `Bozuk`.
struct Okur<'a>(&'a [u8]);

impl<'a> Okur<'a> {
    fn al(&mut self, n: usize) -> Sonuc<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n).ok_or(Hata::Bozuk)?;
        self.0 = b;
        Ok(a)
    }
    fn dizi<const N: usize>(&mut self) -> Sonuc<[u8; N]> {
        dizi(self.al(N)?)
    }
    fn u32(&mut self) -> Sonuc<u32> {
        self.dizi().map(u32::from_le_bytes)
    }
}

fn dizi<const N: usize>(b: &[u8]) -> Sonuc<[u8; N]> {
    b.try_into().map_err(|_| Hata::Bozuk)
}

enum Sifre {
    Aes([u8; 16]),
    ChaCha([u8; 12]),
}

enum Turet {
    Aes { tur: u64, tuz: [u8; 32] },
    Argon { tip: argon2::Algorithm, surum: argon2::Version, tuz: Vec<u8>, bellek: u32, tur: u32, kol: u32 },
}

struct Baslik {
    sifre: Sifre,
    sikisik: bool,
    tohum: [u8; 32],
    turet: Turet,
}

const AES: [u8; 16] = *b"\x31\xc1\xf2\xe6\xbf\x71\x43\x50\xbe\x58\x05\x21\x6a\xfc\x5a\xff";
const CHACHA: [u8; 16] = *b"\xd6\x03\x8a\x2b\x8b\x6f\x4c\xb5\xa5\x24\x33\x9a\x31\xdb\xb5\x9a";
/// KDBX 3'ten kalan ve KDBX 4'e özgü AES anahtar üretimi; ikisi aynı işi yapar.
const AES_KDF: [[u8; 16]; 2] = [
    *b"\xc9\xd9\xf3\x9a\x62\x8a\x44\x60\xbf\x74\x0d\x08\xc1\x8a\x4f\xea",
    *b"\x7c\x02\xbb\x82\x79\xa7\x4a\xc0\x92\x7d\x11\x4a\x00\x64\x82\x38",
];
const ARGON2D: [u8; 16] = *b"\xef\x63\x6d\xdf\x8c\x29\x44\x4b\x91\xf7\xa9\xa4\x03\xe3\x0a\x0c";
const ARGON2ID: [u8; 16] = *b"\x9e\x29\x8b\x19\x56\xdb\x47\x73\xb2\x3d\xfc\x3e\xc6\xf0\xa1\xe6";

/// Anahtar üretiminin değerleri (KeePass'ın "VariantDictionary"si).
fn turet_oku(veri: &[u8]) -> Sonuc<Turet> {
    let mut o = Okur(veri);
    if o.dizi::<2>()?[1] != 1 {
        return Err(Hata::Desteksiz);
    }
    let mut alanlar: Vec<(&[u8], &[u8])> = Vec::new();
    while o.al(1)?[0] != 0 {
        let n = o.u32()? as usize;
        let ad = o.al(n)?;
        let n = o.u32()? as usize;
        alanlar.push((ad, o.al(n)?));
    }
    let al = |ad: &[u8]| alanlar.iter().find(|a| a.0 == ad).map(|a| a.1).ok_or(Hata::Bozuk);
    // Sayılar 4 ya da 8 bayttır.
    let sayi = |ad: &[u8]| {
        let b = al(ad)?;
        let mut n = [0; 8];
        n.get_mut(..b.len()).ok_or(Hata::Bozuk)?.copy_from_slice(b);
        Ok(u64::from_le_bytes(n))
    };
    let kimlik: [u8; 16] = dizi(al(b"$UUID")?)?;
    if AES_KDF.contains(&kimlik) {
        let tur = sayi(b"R")?;
        if tur > AES_TUR {
            return Err(Hata::Desteksiz);
        }
        return Ok(Turet::Aes { tur, tuz: dizi(al(b"S")?)? });
    }
    let tip = match kimlik {
        ARGON2D => argon2::Algorithm::Argon2d,
        ARGON2ID => argon2::Algorithm::Argon2id,
        _ => return Err(Hata::Desteksiz),
    };
    let surum = match sayi(b"V")? {
        0x10 => argon2::Version::V0x10,
        0x13 => argon2::Version::V0x13,
        _ => return Err(Hata::Desteksiz),
    };
    let bellek = sayi(b"M")?;
    if bellek > BELLEK {
        return Err(Hata::Bellek);
    }
    if sayi(b"I")?.saturating_mul(bellek) > ARGON_IS {
        return Err(Hata::Desteksiz);
    }
    let kucuk = |n: u64| u32::try_from(n).map_err(|_| Hata::Bozuk);
    Ok(Turet::Argon { tip, surum, tuz: al(b"S")?.into(), bellek: (bellek / 1024) as u32, tur: kucuk(sayi(b"I")?)?, kol: kucuk(sayi(b"P")?)? })
}

/// Başlık ve dosyadaki boyu.
fn baslik_oku(dosya: &[u8]) -> Sonuc<(Baslik, usize)> {
    let mut o = Okur(dosya);
    if o.al(4) != Ok(b"\x03\xd9\xa2\x9a") {
        return Err(Hata::Yabanci);
    }
    match o.u32()? {
        0xB54B_FB67 => {}
        0xB54B_FB65 | 0xB54B_FB66 => return Err(Hata::Eski),
        _ => return Err(Hata::Yabanci),
    }
    match o.u32()? >> 16 {
        0..=3 => return Err(Hata::Eski),
        4 => {}
        _ => return Err(Hata::Desteksiz),
    }
    let (mut tur, mut sikisik, mut tohum, mut iv, mut turet) = (None, None, None, None, None);
    loop {
        let no = o.al(1)?[0];
        let n = o.u32()? as usize;
        let v = o.al(n)?;
        match no {
            0 => break,
            2 => tur = Some(dizi::<16>(v)?),
            3 => sikisik = Some(match u32::from_le_bytes(dizi(v)?) {
                0 => false,
                1 => true,
                _ => return Err(Hata::Desteksiz),
            }),
            4 => tohum = Some(dizi(v)?),
            7 => iv = Some(v),
            11 => turet = Some(turet_oku(v)?),
            _ => {}
        }
    }
    let iv = iv.ok_or(Hata::Bozuk)?;
    let sifre = match tur.ok_or(Hata::Bozuk)? {
        AES => Sifre::Aes(dizi(iv)?),
        CHACHA => Sifre::ChaCha(dizi(iv)?),
        _ => return Err(Hata::Desteksiz),
    };
    let b = Baslik {
        sifre,
        sikisik: sikisik.unwrap_or(false),
        tohum: tohum.ok_or(Hata::Bozuk)?,
        turet: turet.ok_or(Hata::Bozuk)?,
    };
    Ok((b, dosya.len() - o.0.len()))
}

fn sha256(parcalar: &[&[u8]]) -> Zeroizing<[u8; 32]> {
    let h = parcalar.iter().fold(Sha256::new(), |h, p| h.chain_update(p));
    Zeroizing::new(h.finalize().into())
}

fn sha512(parcalar: &[&[u8]]) -> Zeroizing<[u8; 64]> {
    let h = parcalar.iter().fold(Sha512::new(), |h, p| h.chain_update(p));
    Zeroizing::new(h.finalize().into())
}

/// Ana paroladan ağır hesapla üretilen anahtar.
fn turet(t: &Turet, parola: &str) -> Sonuc<Zeroizing<[u8; 32]>> {
    let k = sha256(&[&*sha256(&[parola.as_bytes()])]);
    match t {
        Turet::Aes { tur, tuz } => {
            let aes = Aes256::new(tuz.into());
            let mut a = k;
            let (p, _) = a.as_chunks_mut::<16>();
            // İki yarı birbirinden bağımsızdır; birlikte işlemek yazılım AES'inde iki kat hızlıdır.
            let bloklar = Block::cast_slice_from_core_mut(p);
            for _ in 0..*tur {
                aes.encrypt_blocks(bloklar);
            }
            Ok(sha256(&[&*a]))
        }
        Turet::Argon { tip, surum, tuz, bellek, tur, kol } => {
            let p = argon2::Params::new(*bellek, *tur, *kol, Some(32)).map_err(|_| Hata::Bozuk)?;
            let n = p.block_count();
            let mut m = Vec::new();
            m.try_reserve_exact(n).map_err(|_| Hata::Bellek)?;
            m.resize(n, argon2::Block::default());
            let mut out = Zeroizing::new([0; 32]);
            argon2::Argon2::new(*tip, *surum, p)
                .hash_password_into_with_memory(&*k, tuz, &mut *out, &mut m)
                .map_err(|_| Hata::Bozuk)?;
            // Son bloklardan anahtar yeniden bulunabilir.
            m.fill(argon2::Block::default());
            core::hint::black_box(&m);
            Ok(out)
        }
    }
}

/// HMAC doğru mu; `taban` bütün blokların anahtarının tohumudur.
fn hmac_tut(taban: &[u8; 64], sira: u64, parcalar: &[&[u8]], beklenen: &[u8]) -> bool {
    let k = sha512(&[&sira.to_le_bytes(), taban]);
    let m = <Hmac<Sha256> as KeyInit>::new_from_slice(&*k).expect("HMAC her boyda anahtar alır");
    parcalar.iter().fold(m, |m, p| m.chain_update(p)).verify_slice(beklenen).is_ok()
}

fn sifre_coz(s: &Sifre, anahtar: &[u8; 32], veri: &mut Vec<u8>) -> Sonuc<()> {
    match s {
        Sifre::ChaCha(iv) => ChaCha20::new(anahtar.into(), iv.into()).try_apply_keystream(veri).map_err(|_| Hata::Bozuk)?,
        Sifre::Aes(iv) => {
            // CBC, PKCS#7 dolgulu.
            let aes = Aes256::new(anahtar.into());
            let (bloklar, artan) = veri.as_chunks_mut::<16>();
            if !artan.is_empty() {
                return Err(Hata::Bozuk);
            }
            let mut once = *iv;
            for b in bloklar {
                let sifreli = *b;
                aes.decrypt_block((&mut *b).into());
                b.iter_mut().zip(once).for_each(|(a, o)| *a ^= o);
                once = sifreli;
            }
            let dolgu = *veri.last().ok_or(Hata::Bozuk)?;
            if !(1..=16).contains(&dolgu) || !veri.ends_with(&[dolgu; 16][..dolgu as usize]) {
                return Err(Hata::Bozuk);
            }
            veri.truncate(veri.len() - dolgu as usize);
        }
    }
    Ok(())
}

/// Gzip. Sonundaki CRC'ye bakılmaz: veri HMAC'tan geçmiştir.
fn gzip_ac(v: &[u8]) -> Sonuc<Zeroizing<Vec<u8>>> {
    let mut o = Okur(v);
    let b: [u8; 10] = o.dizi()?;
    if b[..3] != [0x1F, 0x8B, 8] {
        return Err(Hata::Bozuk);
    }
    if b[3] & 4 != 0 {
        let n = u16::from_le_bytes(o.dizi()?);
        o.al(n as usize)?;
    }
    for bit in [8, 16] {
        if b[3] & bit != 0 {
            while o.al(1)?[0] != 0 {}
        }
    }
    if b[3] & 2 != 0 {
        o.al(2)?;
    }
    miniz_oxide::inflate::decompress_to_vec_with_limit(o.0, ICERIK).map(Zeroizing::new).map_err(|_| Hata::Bozuk)
}

/// Korumalı alanların anahtar akışı; alanlar dosyadaki sırayla çözülür.
type Akis = ChaCha20;

/// XML'in önündeki iç başlık: korumalı alanların anahtarı ve ekler.
fn ic_baslik<'a>(o: &mut Okur<'a>) -> Sonuc<Akis> {
    let (mut tur, mut anahtar) = (0, None);
    loop {
        let no = o.al(1)?[0];
        let n = o.u32()? as usize;
        let v = o.al(n)?;
        match no {
            0 => break,
            1 => tur = u32::from_le_bytes(dizi(v)?),
            2 => anahtar = Some(v),
            _ => {}
        }
    }
    if tur != 3 {
        return Err(Hata::Desteksiz);
    }
    let h = sha512(&[anahtar.ok_or(Hata::Bozuk)?]);
    ChaCha20::new_from_slices(&h[..32], &h[32..44]).map_err(|_| Hata::Bozuk)
}

/// Dosya bir KDBX4 kasasına benziyor mu; parola sormadan önce bakılır.
pub fn yokla(dosya: &[u8]) -> Sonuc<()> {
    baslik_oku(dosya).map(|_| ())
}

/// Kasayı açar. Uzun sürer: anahtar üretimi bilerek ağırdır.
pub fn ac(dosya: &[u8], parola: &str) -> Sonuc<Kasa> {
    let (b, boy) = baslik_oku(dosya)?;
    let mut o = Okur(dosya);
    let baslik = o.al(boy)?;
    if *sha256(&[baslik]) != o.dizi()? {
        return Err(Hata::Bozuk);
    }
    let ozet = o.al(32)?;
    let t = turet(&b.turet, parola)?;
    let taban = sha512(&[&b.tohum, &*t, &[1]]);
    if !hmac_tut(&taban, u64::MAX, &[baslik], ozet) {
        return Err(Hata::Parola);
    }
    let mut veri = Zeroizing::new(Vec::new());
    veri.try_reserve_exact(o.0.len()).map_err(|_| Hata::Bellek)?;
    for sira in 0u64.. {
        let ozet = o.al(32)?;
        let n: [u8; 4] = o.dizi()?;
        let blok = o.al(u32::from_le_bytes(n) as usize)?;
        if !hmac_tut(&taban, sira, &[&sira.to_le_bytes(), &n, blok], ozet) {
            return Err(Hata::Bozuk);
        }
        if blok.is_empty() {
            break;
        }
        veri.extend_from_slice(blok);
    }
    sifre_coz(&b.sifre, &sha256(&[&b.tohum, &*t]), &mut veri)?;
    if b.sikisik {
        veri = gzip_ac(&veri)?;
    }
    let mut o = Okur(&veri);
    let akis = ic_baslik(&mut o)?;
    let mut k = xml::oku(core::str::from_utf8(o.0).map_err(|_| Hata::Bozuk)?, akis)?;
    k.kayitlar.sort_by_cached_key(|k| k.baslik.to_lowercase());
    Ok(k)
}

/// Sınama için: XML katmanı, sıfır anahtarlı akışla. Bozuk XML'i HMAC'tan geçirmeden dener.
#[doc(hidden)]
pub fn xml_dene(s: &str) -> Sonuc<Kasa> {
    xml::oku(s, ChaCha20::new(&[0; 32].into(), &[0; 12].into()))
}

impl Drop for Kayit {
    fn drop(&mut self) {
        self.baslik.zeroize();
        self.adres.zeroize();
    }
}
