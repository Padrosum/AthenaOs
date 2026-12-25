//! TempleOS'un FontStd.HC dosyasından 256x8 baytlık yazı tipi tablosu,
//! disk/ klasöründen RAM disk içeriği üretir.
use std::{env, fs, path::Path};

/// CP437'de olmayan Türkçe harfler, MescidOs'taki gibi 0xA0-0xA5 yuvalarında.
/// Her bayt bir satır, en düşük bit en soldaki piksel.
const TR: [[u8; 8]; 6] = [
    [0x00, 0x00, 0x1C, 0x18, 0x18, 0x18, 0x3C, 0x00], // ı
    [0x18, 0x00, 0x3C, 0x18, 0x18, 0x18, 0x3C, 0x00], // İ
    [0x00, 0x7C, 0x06, 0x3C, 0x60, 0x3E, 0x18, 0x0C], // ş
    [0x3C, 0x66, 0x0E, 0x38, 0x66, 0x3C, 0x18, 0x0C], // Ş
    [0x24, 0x18, 0x7C, 0x66, 0x66, 0x7C, 0x60, 0x3C], // ğ
    [0x24, 0x18, 0x3C, 0x06, 0x76, 0x66, 0x7C, 0x00], // Ğ
];

fn walk(dir: &Path, root: &Path, out: &mut String) {
    let mut es: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    es.sort();
    for p in es {
        let name = format!("/{}", p.strip_prefix(root).unwrap().display());
        if p.is_dir() {
            out.push_str(&format!("({name:?}, None),\n"));
            walk(&p, root, out);
        } else if !name.contains("/.") {
            out.push_str(&format!("({name:?}, Some(include_bytes!({:?}))),\n", p.display()));
        }
    }
}

fn main() {
    let out = env::var("OUT_DIR").unwrap();
    println!("cargo:rerun-if-changed=assets/FontStd.HC");
    println!("cargo:rerun-if-changed=../disk");
    let raw = fs::read("assets/FontStd.HC").unwrap();
    let mut font = Vec::new();
    for line in raw.split(|b| *b == b'\n').filter(|l| l.starts_with(b"0x")) {
        let line = String::from_utf8_lossy(line);
        for n in line.split("//").next().unwrap().split(',').filter(|s| !s.is_empty()) {
            let n = n.trim().trim_start_matches("0x");
            font.extend(u64::from_str_radix(n, 16).unwrap().to_le_bytes());
        }
    }
    assert_eq!(font.len(), 256 * 8, "FontStd.HC beklenen boyda değil");
    for (i, g) in TR.iter().enumerate() {
        font[(0xA0 + i) * 8..][..8].copy_from_slice(g);
    }
    // ♪: yazı tipinde boş duran 0x0E yuvası
    font[0x0E * 8..][..8].copy_from_slice(&[0x70, 0x5C, 0x44, 0x04, 0x04, 0x07, 0x07, 0x00]);
    fs::write(format!("{out}/font.bin"), font).unwrap();

    let root = fs::canonicalize("../disk").unwrap();
    let mut s = String::from("&[\n");
    walk(&root, &root, &mut s);
    s.push(']');
    fs::write(format!("{out}/disk.rs"), s).unwrap();
}
