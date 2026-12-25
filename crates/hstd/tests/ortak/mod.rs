//! Sınamaların ortak diski: bellekteki FAT32 birimi.
#![allow(dead_code)]
use blok::{BlockDev, MemDisk};
use fat::Fat;
use hstd::kalici;
use std::cell::RefCell;
use std::process::Command;

#[derive(Default)]
pub struct State {
    pub img: Vec<u8>,
    pub writes: usize,
    pub broken: bool,
    said: Vec<String>,
    /// Her yazma: (bayt konumu, veri). Kesilme sınamaları bunu yarıda bırakır.
    pub log: Vec<(usize, Vec<u8>)>,
}
thread_local!(pub static S: RefCell<State> = RefCell::default());

pub struct Dev;
impl BlockDev for Dev {
    fn sectors(&self) -> u64 {
        S.with_borrow(|s| s.img.len() as u64 / 512)
    }
    fn read(&mut self, lba: u64, buf: &mut [u8]) -> blok::Result<()> {
        S.with_borrow(|s| {
            blok::check(s.img.len() as u64 / 512, lba, buf.len())?;
            buf.copy_from_slice(&s.img[lba as usize * 512..][..buf.len()]);
            Ok(())
        })
    }
    fn write(&mut self, lba: u64, buf: &[u8]) -> blok::Result<()> {
        S.with_borrow_mut(|s| {
            if s.broken {
                return Err(blok::Error::Io);
            }
            blok::check(s.img.len() as u64 / 512, lba, buf.len())?;
            s.writes += 1;
            s.log.push((lba as usize * 512, buf.to_vec()));
            s.img[lba as usize * 512..][..buf.len()].copy_from_slice(buf);
            Ok(())
        })
    }
    fn flush(&mut self) -> blok::Result<()> {
        Ok(())
    }
}

pub fn said() -> Vec<String> {
    S.with_borrow_mut(|s| std::mem::take(&mut s.said))
}
/// Elektrik şimdi kesilse diskte bulunacak olan.
pub fn on_disk(path: &str) -> Option<Vec<u8>> {
    let img = S.with_borrow(|s| s.img.clone());
    Fat::mount(MemDisk(img)).unwrap().read(path).ok()
}
pub fn fsck() {
    let p = std::env::temp_dir().join(format!("hstd-fsck-{}", std::process::id()));
    std::fs::write(&p, S.with_borrow(|s| s.img.clone())).unwrap();
    if let Ok(o) = Command::new("fsck.fat").arg("-n").arg(&p).output() {
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stdout));
    }
    std::fs::remove_file(p).unwrap();
}
pub fn mount(limit: usize) -> fat::Result<()> {
    let report = |s: &str| S.with_borrow_mut(|st| st.said.push(s.into()));
    kalici::mount(Fat::mount(Dev).unwrap(), limit, report)
}

/// mkfs.fat ile boş birim; araç yoksa `false`.
pub fn format() -> bool {
    let p = std::env::temp_dir().join(format!("hstd-kalici-{}", std::process::id()));
    std::fs::write(&p, vec![0; 34 << 20]).unwrap();
    let mk = Command::new("mkfs.fat")
        .args(["-F", "32", "-s", "1", "-n", "ATHENAOS"])
        .arg(&p)
        .output();
    let ok = mk.is_ok_and(|o| o.status.success());
    if ok {
        S.with_borrow_mut(|s| s.img = std::fs::read(&p).unwrap());
    } else {
        eprintln!("ATLANDI: mkfs.fat yok");
    }
    std::fs::remove_file(p).unwrap();
    ok
}
