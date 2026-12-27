use super::*;
use alloc::vec::Vec;

const TABLO: u64 = 0x1000;
const GIRIS: u64 = 0x100;

fn yapi(tur: u8, govde: &[u8], yazilar: &[&str]) -> Vec<u8> {
    let mut v = alloc::vec![tur, govde.len() as u8 + 4, 0, 0];
    v.extend(govde);
    for y in yazilar {
        v.extend(y.as_bytes());
        v.push(0);
    }
    v.push(0);
    if yazilar.is_empty() {
        v.push(0);
    }
    v
}

fn bellek(mb: u16, ek: u32) -> Vec<u8> {
    let mut g = [0u8; 0x1C];
    g[8..10].copy_from_slice(&mb.to_le_bytes());
    g[0x18..0x1C].copy_from_slice(&ek.to_le_bytes());
    yapi(17, &g, &[])
}

fn tablo_ornek() -> Vec<u8> {
    let mut t = yapi(0, &[1, 2, 0, 0, 3], &["LENOVO", "R2AET35W", "10/11/2023"]);
    t.extend(yapi(1, &[1, 2, 3, 4], &["LENOVO", "21JN", "ThinkPad E16 Gen 1 ", "PF-GIZLI-SERI"]));
    t.extend(yapi(2, &[1, 2, 0, 3], &["LENOVO", "21JNX", "L1-GIZLI"]));
    t.extend(yapi(2, &[1, 2], &["Baska", "Kart"]));
    t.extend(bellek(8192, 0));
    t.extend(bellek(0x7FFF, 32768));
    t.extend(bellek(0, 0));
    t.extend(bellek(0xFFFF, 0));
    t.extend(bellek(0x8000 | 2048, 0));
    t.extend(yapi(127, &[], &[]));
    t
}

fn giris(uc: bool, boy: usize) -> Vec<u8> {
    let mut g = if uc {
        let mut g = alloc::vec![0u8; 0x18];
        g[..5].copy_from_slice(b"_SM3_");
        g[6] = 0x18;
        g[0x0C..0x10].copy_from_slice(&(boy as u32).to_le_bytes());
        g[0x10..0x18].copy_from_slice(&TABLO.to_le_bytes());
        g
    } else {
        let mut g = alloc::vec![0u8; 0x1F];
        g[..4].copy_from_slice(b"_SM_");
        g[5] = 0x1F;
        g[0x16..0x18].copy_from_slice(&(boy as u16).to_le_bytes());
        g[0x18..0x1C].copy_from_slice(&(TABLO as u32).to_le_bytes());
        g
    };
    let i = if uc { 5 } else { 4 };
    g[i] = g.iter().fold(0u8, |t, b| t.wrapping_add(*b)).wrapping_neg();
    g
}

fn dene(g: &[u8], t: &[u8]) -> Option<Bilgi> {
    let oku = |a: u64, n: usize| match a {
        GIRIS => g.get(..n),
        TABLO => t.get(..n),
        _ => None,
    };
    coz(&oku, GIRIS)
}

#[test]
fn iki_giris_noktasi() {
    let t = tablo_ornek();
    for uc in [false, true] {
        // 24 baytlık ilk okuma 3.x girişinin tamamıdır.
        let b = dene(&giris(uc, t.len()), &t).unwrap();
        assert_eq!((&*b.uretici, &*b.urun, &*b.surum), ("LENOVO", "21JN", "ThinkPad E16 Gen 1"));
        assert_eq!((&*b.anakart_uretici, &*b.anakart), ("LENOVO", "21JNX"));
        assert_eq!((&*b.bios_uretici, &*b.bios, &*b.bios_tarih), ("LENOVO", "R2AET35W", "10/11/2023"));
        assert_eq!(b.bellek_mb, 8192 + 32768 + 2);
        assert!(!alloc::format!("{b:?}").contains("GIZLI"));
    }
}

#[test]
fn bozuk_girdi() {
    let t = tablo_ornek();
    let mut g = giris(true, t.len());
    g[8] ^= 1;
    assert_eq!(dene(&g, &t), None);
    assert_eq!(dene(&[0; 24], &t), None);
    assert_eq!(dene(&[], &t), None);
    // Her yerden kesilmiş ve her baytı bozulmuş tabloda panik yok.
    for n in 0..t.len() {
        dene(&giris(true, n), &t[..n]).unwrap();
        for v in [0, 1, 127, 255] {
            let mut u = t.clone();
            u[n] = v;
            dene(&giris(true, u.len()), &u).unwrap();
        }
    }
}

#[test]
fn yazdirilamayan_harf() {
    let t = yapi(1, &[1, 9, 0], &["A\x1b[2J\u{fc}B"]);
    let b = dene(&giris(true, t.len()), &t).unwrap();
    assert_eq!((&*b.uretici, &*b.urun, &*b.surum), ("A [2J  B", "", ""));
}
