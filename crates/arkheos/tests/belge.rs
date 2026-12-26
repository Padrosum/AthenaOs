//! Sistemdeki her Arkheos dersi ve aracı ayrıştırılabilmeli, her işlevin imzası başvuru sayfasında olmalı.
use arkheos::YERLESIK;
use std::fs;

#[test]
fn imzalar_belgede() {
    let b = fs::read_to_string("../../disk/Doc/Arkheos.DD").unwrap();
    let eksik: Vec<_> = YERLESIK.iter().filter(|y| !b.contains(&format!("\n  {} ", y.imza))).map(|y| y.ad).collect();
    assert!(eksik.is_empty(), "{eksik:?}");
}
