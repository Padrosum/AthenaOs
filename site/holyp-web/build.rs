//! Yazı tipi tablosunu çekirdeğin `build.rs` dosyasındaki gibi FontStd.HC'den üretir.
use std::{env, fs};

const FONT: &str = "../../kernel/assets/FontStd.HC";
const CEKIRDEK: &str = "../../kernel/build.rs";

fn main() {
    println!("cargo:rerun-if-changed={FONT}");
    println!("cargo:rerun-if-changed={CEKIRDEK}");
    let mut font = Vec::new();
    for line in fs::read(FONT).unwrap().split(|b| *b == b'\n').filter(|l| l.starts_with(b"0x")) {
        let line = String::from_utf8_lossy(line);
        for n in line.split("//").next().unwrap().split(',').filter(|s| !s.trim().is_empty()) {
            font.extend(u64::from_str_radix(n.trim().trim_start_matches("0x"), 16).unwrap().to_le_bytes());
        }
    }
    assert_eq!(font.len(), 256 * 8);
    // Türkçe harfler çekirdeğin tablosundan okunur; iki yerde ayrı ayrı durmasın.
    let k = fs::read_to_string(CEKIRDEK).unwrap();
    let tablo = k.split("const TR:").nth(1).unwrap().split("];\n").next().unwrap();
    let baytlar: Vec<u8> = tablo
        .split("0x")
        .skip(1)
        .map(|s| u8::from_str_radix(&s[..2], 16).unwrap())
        .collect();
    assert_eq!(baytlar.len(), 48);
    font[0xA0 * 8..][..48].copy_from_slice(&baytlar);
    fs::write(format!("{}/font.bin", env::var("OUT_DIR").unwrap()), font).unwrap();
}
