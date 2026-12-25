//! `/Home`'un disk tarafı. RAM disk asıl kopyadır; buradaki kod değişiklikleri FAT32'ye taşır.
//!
//! Klasör açma, silme ve taşıma hemen diske iner, olmazsa RAM'de de olmaz. Dosya içeriği ise
//! kirli sayılır ve [`sync`] ile topluca yazılır: komut bitince, [`tick`] ile en geç bir saniye
//! sonra ve her silme ile taşımadan önce. Böylece bayt bayt ekleyen döngü diski yormaz, silme de
//! kendinden önceki yazmanın önüne geçmez.
use crate::fs;
use crate::io::{Error, Result};
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use blok::BlockDev;
use core::cell::UnsafeCell;
use fat::{Fat, same_name};

pub const ROOT: &str = "/Home";

/// Aygıt türünü gizler; tek uygulayanı [`Disk`].
pub(crate) trait Store {
    fn touch(&mut self, path: &str);
    fn mkdir(&mut self, path: &str) -> Result<()>;
    fn remove(&mut self, path: &str) -> Result<()>;
    fn rename(&mut self, from: &str, to: &str) -> Result<()>;
    fn sync(&mut self, all: bool) -> usize;
    fn tick(&mut self, ms: u64);
    fn info(&mut self) -> Info;
}

pub struct Info {
    pub label: String,
    pub total: u64,
    /// Disk okunamıyorsa hata.
    pub free: fat::Result<u64>,
}

struct Slot(UnsafeCell<Option<Box<dyn Store>>>);
// RAM diskle aynı gerekçe: sıra ortada bırakılmaz, kesmeler dokunmaz. Aygıtlar ve `report` da
// sırayı bırakmamalı.
unsafe impl Sync for Slot {}
static STORE: Slot = Slot(UnsafeCell::new(None));

fn get() -> Option<&'static mut dyn Store> {
    unsafe { &mut *STORE.0.get() }.as_deref_mut()
}

/// Yol diske bağlı alandaysa disk tarafı. `Store` işlevleri `fs`'ye yalnız `peek` ve `tree` ile
/// bakar, buraya geri dönmez; böylece iki canlı başvuru olmaz.
pub(crate) fn store(path: &str) -> Option<&'static mut dyn Store> {
    get().filter(|_| inside(path))
}

pub fn mounted() -> bool {
    unsafe { &*STORE.0.get() }.is_some()
}

/// Diske bağlı alanın içinde mi (kökü hariç)?
pub(crate) fn covers(path: &str) -> bool {
    mounted() && inside(path)
}

fn inside(path: &str) -> bool {
    path.strip_prefix(ROOT).is_some_and(|r| r.starts_with('/'))
}

fn below(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir)
        .is_some_and(|r| r.is_empty() || r.starts_with('/'))
}

/// Birimi denetler, `limit` baytı aşmıyorsa `/Home`'a yükler ve bağlar. Hata olursa ne RAM'e ne
/// diske dokunur. `report` kullanıcıya gösterilecek hataları alır.
pub fn mount<D: BlockDev + 'static>(
    mut fat: Fat<D>,
    limit: usize,
    report: fn(&str),
) -> fat::Result<()> {
    let (mut out, mut todo, mut left) = (Vec::new(), vec![String::new()], limit);
    while let Some(dir) = todo.pop() {
        for e in fat.list(&dir)? {
            let path = format!("{dir}/{}", e.name);
            // Çekirdeğin yığını blokları ikinin kuvvetine yuvarlar.
            let cost = (e.size as usize).next_power_of_two() + path.len() + 128;
            left = left.checked_sub(cost).ok_or(fat::Error::TooBig)?;
            let data = if e.is_dir {
                None
            } else {
                Some(fat.read(&path)?)
            };
            if e.is_dir {
                todo.push(path.clone());
            }
            out.push((format!("{ROOT}{path}"), data));
        }
    }
    fs::load(out);
    let disk = Disk {
        fat,
        dirty: BTreeMap::new(),
        changed: false,
        failed: false,
        since: 0,
        report,
    };
    unsafe { *STORE.0.get() = Some(Box::new(disk)) };
    Ok(())
}

/// Bekleyenleri diske yazar, yazılamayan dosya sayısını döndürür. `all` değilse yalnız bir şey
/// değiştiyse dener ve eski hataları yinelemez.
pub fn sync(all: bool) -> usize {
    get().map_or(0, |s| s.sync(all))
}

/// Uzun süren programlar için: `ms` artan bir saattir.
pub fn tick(ms: u64) {
    if let Some(s) = get() {
        s.tick(ms);
    }
}

pub fn info() -> Option<Info> {
    get().map(|s| s.info())
}

struct Disk<D> {
    fat: Fat<D>,
    /// Diskteki hali eski olan dosyalar; `true` hatası gösterilmiş demektir.
    dirty: BTreeMap<String, bool>,
    /// Son `sync`'ten beri bir şey değişti.
    changed: bool,
    /// Bu komutta hata gösterildi; `tick` komut bitene kadar yeniden denemez.
    failed: bool,
    /// Değişikliğin `tick`'te ilk görüldüğü an.
    since: u64,
    report: fn(&str),
}

impl<D: BlockDev> Disk<D> {
    fn fail(&mut self, path: &str, e: fat::Error) -> Error {
        self.failed = true;
        (self.report)(&format!("Diske yazılamadı: {path}: {e}"));
        Error::Disk
    }

    /// Kirli dosyaları yazar; yeni bir hata çıktıysa `Err`.
    fn write_dirty(&mut self) -> Result<()> {
        self.fat.set_clock((crate::hal::get().now_ms)());
        let mut result = Ok(());
        // Aygıt ya da birim gittiyse kalanlar denenmez, her biri için beklenmez.
        let (mut dead, mut skipped) = (false, 0);
        for (path, seen) in core::mem::take(&mut self.dirty) {
            if dead {
                skipped += !seen as usize;
                self.dirty.insert(path, true);
                continue;
            }
            match fs::peek(&path, |data| self.fat.write(&path[ROOT.len()..], data)) {
                None | Some(Ok(())) => {}
                Some(Err(e)) => {
                    dead = matches!(e, fat::Error::Dev(_) | fat::Error::Corrupt);
                    if !seen {
                        result = Err(self.fail(&path, e));
                    }
                    self.dirty.insert(path, true);
                }
            }
        }
        if skipped > 0 {
            result = Err(Error::Disk);
            (self.report)(&format!("Diske yazılamayan {skipped} dosya daha var"));
        }
        result
    }

    /// `from` ağacını RAM'den okuyup diskte `to` altına yazar. Olmazsa yazdıklarını geri alır.
    fn copy_tree(&mut self, from: &str, to: &str) -> Result<()> {
        let mut made: Vec<String> = Vec::new();
        for (path, is_dir) in fs::tree(from) {
            let dst = format!("{to}{}", &path[from.len()..]);
            let rel = &dst[ROOT.len()..];
            // Dışarıdan gelen ağaçta yalnız harf boyu farklı iki ad olabilir; FAT'te olamaz.
            let r = if !inside(from) && made.iter().any(|m| same_name(m, rel)) {
                Err(fat::Error::Exists)
            } else if is_dir {
                self.fat.mkdir(rel)
            } else {
                fs::peek(&path, |data| self.fat.write(rel, data)).unwrap_or(Ok(()))
            };
            if let Err(e) = r {
                for m in made.iter().rev() {
                    let _ = self.fat.remove(m);
                }
                return Err(self.fail(&dst, e));
            }
            made.push(rel.to_string());
        }
        Ok(())
    }
}

impl<D: BlockDev> Store for Disk<D> {
    fn touch(&mut self, path: &str) {
        self.changed = true;
        self.dirty.insert(path.to_string(), false);
    }

    fn mkdir(&mut self, path: &str) -> Result<()> {
        self.changed = true;
        self.fat.set_clock((crate::hal::get().now_ms)());
        self.fat
            .mkdir(&path[ROOT.len()..])
            .map_err(|e| self.fail(path, e))
    }

    fn remove(&mut self, path: &str) -> Result<()> {
        self.changed = true;
        let own = self.dirty.remove(path);
        // Daha yeni yazılan bir kopya diske inmediyse aslı silinmez. Hatası önceden
        // gösterilenler engel değildir; yoksa dolu diskte yer açılamazdı.
        let r = self
            .write_dirty()
            .and_then(|_| match self.fat.remove(&path[ROOT.len()..]) {
                // Diske hiç inmemiş dosya.
                Err(fat::Error::NotFound) if own.is_some() => Ok(()),
                r => r.map_err(|e| self.fail(path, e)),
            });
        if let (Err(_), Some(seen)) = (r, own) {
            self.dirty.insert(path.to_string(), seen);
        }
        r
    }

    fn rename(&mut self, from: &str, to: &str) -> Result<()> {
        self.changed = true;
        self.write_dirty()?;
        // Önce yeni yer yazılır, sonra eskisi silinir: kesilirse ikisi de durur, dosya kaybolmaz.
        if inside(to) {
            self.copy_tree(from, to)?;
        }
        if inside(from) {
            for (path, _) in fs::tree(from).into_iter().rev() {
                match self.fat.remove(&path[ROOT.len()..]) {
                    Ok(()) | Err(fat::Error::NotFound) => {}
                    Err(e) => return Err(self.fail(&path, e)),
                }
            }
        }
        self.dirty.retain(|p, _| !below(p, from) && p != to);
        Ok(())
    }

    fn sync(&mut self, all: bool) -> usize {
        self.failed = false;
        if all {
            self.dirty.values_mut().for_each(|seen| *seen = false);
        }
        if all || self.changed {
            (self.changed, self.since) = (false, 0);
            let _ = self.write_dirty();
            if let Err(e) = self.fat.flush() {
                self.fail(ROOT, e);
                self.failed = false;
                return self.dirty.len().max(1);
            }
            self.failed = false;
        }
        self.dirty.len()
    }

    fn tick(&mut self, ms: u64) {
        if self.failed || self.dirty.values().all(|seen| *seen) {
            return;
        }
        if self.since == 0 {
            self.since = ms.max(1);
        } else if ms.saturating_sub(self.since) >= 1000 {
            self.since = 0;
            let _ = self.write_dirty();
        }
    }

    fn info(&mut self) -> Info {
        Info {
            label: self.fat.label().to_string(),
            total: self.fat.total_bytes(),
            free: self.fat.free_bytes(),
        }
    }
}
