//! Metinleri sıkıştırır: çekirdeğe 2,3 MB yerine yaklaşık dörtte biri girer.
use std::{env, fs};

fn main() {
    let out = env::var("OUT_DIR").unwrap();
    println!("cargo:rerun-if-changed=veri");
    for ad in ["arapca", "meal"] {
        let d = fs::read(format!("veri/{ad}.txt")).unwrap();
        fs::write(format!("{out}/{ad}.z"), miniz_oxide::deflate::compress_to_vec(&d, 9)).unwrap();
    }
}
