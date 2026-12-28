//! RAM diskin disk tarafı. RAM disk asıl kopyadır; buradaki kod değişiklikleri FAT32'ye taşır.
//!
//! Birimin kökü `/Home`'dur. `/Home` dışı ayrılmış klasöre (`Sistem/<yol>`) gider ve yalnız sistemle
//! gelenden ([`fs::install`]) farklı olanlar yazılır. İçindeki [`LIST`] hem klasörün bizim olduğunu
//! gösterir hem sistemle gelip de silinenleri sayar. Açılışta sıra: sistemle gelenler, silinenler,
//! diskteki kopyalar. Bir dosya hem listede hem diskteyse var demektir; her işlem buna göre, yarıda
//! kesilince eski ya da yeni hali bırakacak sırayla yazar.
//!
//! Klasör açma, silme ve taşıma hemen diske iner, olmazsa RAM'de de olmaz. Dosya içeriği ise
//! kirli sayılır ve [`sync`] ile topluca yazılır: komut bitince, [`tick`] ile en geç bir saniye
//! sonra ve her silme ile taşımadan önce. Böylece bayt bayt ekleyen döngü diski yormaz, silme de
//! kendinden önceki yazmanın önüne geçmez.
use crate::fs;
use crate::io::{Error, Result};
use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use blok::BlockDev;
use core::cell::UnsafeCell;
use fat::{Fat, same_name};

pub const ROOT: &str = "/Home";
/// Ayrılmış klasörün adı. Sistemin eski adını taşır; değişirse kurulu disklerdeki değişiklikler tanınmaz.
/// İlki kullanıcınınsa (içinde [`LIST`] yoksa) ikincisi denenir.
const DIRS: [&str; 2] = ["Sistem", "AthenaOs-Sistem"];
const LIST: &str = "/.athenaos";
const LIST_HEAD: &str = "KatharsisOS sistem klasörü; bu dosyayı silmeyin. Silinen sistem dosyaları:\n";

/// Aygıt türünü gizler; tek uygulayanı [`Disk`].
pub(crate) trait Store {
    fn touch(&mut self, path: &str);
    fn mkdir(&mut self, path: &str) -> Result<()>;
    fn remove(&mut self, path: &str) -> Result<()>;
    fn rename(&mut self, from: &str, to: &str) -> Result<()>;
    fn sync(&mut self, all: bool) -> usize;
    fn tick(&mut self, ms: u64);
    fn info(&mut self) -> Info;
    /// Yol ayrılmış klasöre mi düşüyor?
    fn reserved(&self, path: &str) -> bool;
}

pub struct Info {
    pub label: String,
    pub total: u64,
    /// Disk okunamıyorsa hata.
    pub free: fat::Result<u64>,
    /// `/Home` dışı da saklanıyor mu? İki ad da kullanıcınınsa saklanmaz.
    pub system: bool,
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
    get().filter(|_| kept(path))
}

pub fn mounted() -> bool {
    unsafe { &*STORE.0.get() }.is_some()
}

/// Diske yansıyan bir yol mu?
pub(crate) fn covers(path: &str) -> bool {
    mounted() && kept(path)
}

/// Kullanıcının açamayacağı ad mı?
pub(crate) fn reserved(path: &str) -> bool {
    get().is_some_and(|s| s.reserved(path))
}

/// Kök ile `/Home`'un kendisi dışında her şey.
fn kept(path: &str) -> bool {
    !path.is_empty() && path != ROOT
}

/// `/Home`'un içinde mi?
pub(crate) fn home(path: &str) -> bool {
    path != ROOT && below(path, ROOT)
}

pub(crate) fn below(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir)
        .is_some_and(|r| r.is_empty() || r.starts_with('/'))
}

/// Birimi denetler, `limit` baytı aşmıyorsa RAM'e yükler ve bağlar. Hata olursa ne RAM'e ne
/// diske dokunur. `report` kullanıcıya gösterilecek hataları alır.
pub fn mount<D: BlockDev + 'static>(
    mut fat: Fat<D>,
    limit: usize,
    report: fn(&str),
) -> fat::Result<()> {
    let top = fat.list("")?;
    let has = |n: &str| top.iter().find(|e| same_name(&e.name, n));
    let (mut dir, mut gone) = (None, None);
    for name in DIRS {
        if has(name).is_some_and(|e| e.is_dir) {
            match fat.read(&format!("/{name}{LIST}")) {
                Ok(b) => gone = Some(paths(&b)),
                Err(fat::Error::NotFound) => continue,
                Err(e) => return Err(e),
            }
            dir = Some(name);
            break;
        }
    }
    let dir = dir.or_else(|| DIRS.into_iter().find(|n| has(n).is_none()));
    let system = dir.map(|d| format!("/{d}"));
    // Diskteki yolun RAM'deki karşılığı; yüklenmeyecekse `None`.
    let place = |path: &str| match system.as_ref().filter(|_| gone.is_some()) {
        Some(s) if path.get(..s.len()).is_some_and(|p| same_name(p, s)) && below(path, &path[..s.len()]) => {
            let p = &path[s.len()..];
            let skip = same_name(p, LIST) || p.get(..ROOT.len()).is_some_and(|r| same_name(r, ROOT) && below(p, r));
            (!skip).then(|| p.to_string())
        }
        _ => Some(format!("{ROOT}{path}")),
    };
    let (mut out, mut todo, mut left) = (Vec::new(), vec![String::new()], limit);
    while let Some(dir) = todo.pop() {
        for e in fat.list(&dir)? {
            let path = format!("{dir}/{}", e.name);
            let Some(to) = place(&path) else { continue };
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
            // Boş `to` ayrılmış klasörün kendisidir.
            if !to.is_empty() {
                out.push((to, data));
            }
        }
    }
    let ours = gone.is_some();
    let gone = gone.unwrap_or_default();
    let mut copies: BTreeMap<_, _> = fs::load(&gone, out).into_iter().collect();
    copies.retain(|p, _| !home(p));
    let disk = Disk {
        fat,
        system,
        ours,
        gone,
        copies,
        list_bad: false,
        dirty: BTreeMap::new(),
        changed: false,
        failed: false,
        since: 0,
        report,
    };
    unsafe { *STORE.0.get() = Some(Box::new(disk)) };
    Ok(())
}

fn paths(list: &[u8]) -> BTreeSet<String> {
    let text = String::from_utf8_lossy(list);
    text.lines().filter(|l| l.starts_with('/')).map(String::from).collect()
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
    /// Ayrılmış klasör, `/Sistem`; `None` ise `/Home` dışı saklanmaz.
    system: Option<String>,
    /// Klasör diskte kurulu mu? İlk değişiklikte kurulur.
    ours: bool,
    /// Diskteki [`LIST`]in içeriği.
    gone: BTreeSet<String>,
    /// Ayrılmış klasördekiler; `true` klasör.
    copies: BTreeMap<String, bool>,
    /// Liste yazılamadı ve hatası gösterildi.
    list_bad: bool,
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
            match fs::peek(&path, |data| self.put(&path, data)) {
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
        let seen = self.list_bad;
        if !dead && self.save_list(fs::exists).is_err() && !seen {
            result = Err(Error::Disk);
        }
        result
    }

    /// Yolun diskteki yeri; `None` ise saklanmıyor.
    fn at(&self, path: &str) -> Option<String> {
        if home(path) {
            return Some(path[ROOT.len()..].to_string());
        }
        self.system.as_ref().map(|s| format!("{s}{path}"))
    }

    fn put(&mut self, path: &str, data: &[u8]) -> fat::Result<()> {
        let Some(at) = self.at(path) else { return Ok(()) };
        if !home(path) {
            if fs::builtin(path) == Some(Some(data)) {
                return self.drop_copy(path);
            }
            self.parents(path)?;
        }
        self.fat.write(&at, data)?;
        if !home(path) {
            self.copies.insert(path.to_string(), false);
        }
        Ok(())
    }

    fn put_dir(&mut self, path: &str) -> fat::Result<()> {
        let Some(at) = self.at(path) else { return Ok(()) };
        if !home(path) {
            if fs::builtin(path) == Some(None) || self.copies.contains_key(path) {
                return Ok(());
            }
            self.parents(path)?;
        }
        self.fat.mkdir(&at)?;
        if !home(path) {
            self.copies.insert(path.to_string(), true);
        }
        Ok(())
    }

    /// Ayrılmış klasörü ve içinde `path`in üst klasörlerini açar.
    fn parents(&mut self, path: &str) -> fat::Result<()> {
        self.setup()?;
        for (i, _) in path.match_indices('/').skip(1) {
            let up = &path[..i];
            if let Some(at) = self.at(up).filter(|_| !self.copies.contains_key(up)) {
                self.fat.mkdir(&at)?;
                self.copies.insert(up.to_string(), true);
            }
        }
        Ok(())
    }

    fn setup(&mut self) -> fat::Result<()> {
        let Some(s) = self.system.as_ref().filter(|_| !self.ours) else { return Ok(()) };
        self.fat.mkdir(s)?;
        if let Err(e) = self.fat.write(&format!("{s}{LIST}"), LIST_HEAD.as_bytes()) {
            let _ = self.fat.remove(s);
            return Err(e);
        }
        self.ours = true;
        Ok(())
    }

    fn erase(&mut self, path: &str) -> fat::Result<()> {
        if !home(path) {
            return self.drop_copy(path);
        }
        self.fat.remove(&path[ROOT.len()..])
    }

    /// Ayrılmış klasördeki kopyayı ve onunla boşalan, sistemde zaten olan üst klasörleri siler.
    fn drop_copy(&mut self, path: &str) -> fat::Result<()> {
        let mut path = path;
        while self.copies.contains_key(path) {
            let Some(at) = self.at(path) else { break };
            match self.fat.remove(&at) {
                Ok(()) | Err(fat::Error::NotFound) => self.copies.remove(path),
                Err(e) => return Err(e),
            };
            path = path.rsplit_once('/').map_or("", |p| p.0);
            let pre = format!("{path}/");
            let next = self.copies.range(pre.clone()..).next();
            if fs::builtin(path) != Some(None) || next.is_some_and(|(k, _)| k.starts_with(&pre)) {
                break;
            }
        }
        Ok(())
    }

    /// Sistemle gelip `there`e göre olmayanları listeler; liste değişmediyse diske dokunmaz.
    fn save_list(&mut self, there: impl Fn(&str) -> bool) -> Result<()> {
        let gone = fs::missing(there);
        let Some(s) = self.system.clone().filter(|_| gone != self.gone) else {
            self.list_bad = false;
            return Ok(());
        };
        let mut text = LIST_HEAD.to_string();
        for p in &gone {
            text += p;
            text.push('\n');
        }
        let at = format!("{s}{LIST}");
        match self.setup().and_then(|_| self.fat.write(&at, text.as_bytes())) {
            Ok(()) => (self.gone, self.list_bad) = (gone, false),
            Err(_) if self.list_bad => return Err(Error::Disk),
            Err(e) => {
                self.list_bad = true;
                return Err(self.fail("silinen dosyaların listesi", e));
            }
        }
        Ok(())
    }

    /// `from` ağacını RAM'den okuyup diskte `to` altına yazar. Olmazsa yazdıklarını geri alır.
    fn copy_tree(&mut self, from: &str, to: &str) -> Result<()> {
        let mut made: Vec<String> = Vec::new();
        for (path, is_dir) in fs::tree(from) {
            let dst = format!("{to}{}", &path[from.len()..]);
            let r = if is_dir {
                self.put_dir(&dst)
            } else {
                fs::peek(&path, |data| self.put(&dst, data)).unwrap_or(Ok(()))
            };
            if let Err(e) = r {
                for m in made.iter().rev() {
                    let _ = self.erase(m);
                }
                return Err(self.fail(&dst, e));
            }
            made.push(dst);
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
        self.put_dir(path).map_err(|e| self.fail(path, e))?;
        match fs::builtin(path) {
            Some(_) => self.save_list(|p| p == path || fs::exists(p)),
            None => Ok(()),
        }
    }

    fn remove(&mut self, path: &str) -> Result<()> {
        self.changed = true;
        let own = self.dirty.remove(path);
        // Daha yeni yazılan bir kopya diske inmediyse aslı silinmez. Hatası önceden
        // gösterilenler engel değildir; yoksa dolu diskte yer açılamazdı.
        let r = self
            .write_dirty()
            // Önce liste: tersi yarıda kalsa, silinen dosyanın yerine sistemle geleni çıkardı.
            .and_then(|_| match fs::builtin(path) {
                Some(_) => self.save_list(|p| p != path && fs::exists(p)),
                None => Ok(()),
            })
            .and_then(|_| match self.erase(path) {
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
        self.copy_tree(from, to)?;
        let old = fs::tree(from).into_iter().rev();
        if let Err(e) = self.save_list(|p| match below(p, to) {
            true => fs::exists(&format!("{from}{}", &p[to.len()..])),
            false => fs::exists(p) && !below(p, from),
        }) {
            for (path, _) in old {
                let dst = format!("{to}{}", &path[from.len()..]);
                if fs::exists(&dst) {
                    self.dirty.insert(dst, false); // üstüne yazılacaktı, eskisi durur
                } else {
                    let _ = self.erase(&dst);
                }
            }
            return Err(e);
        }
        for (path, _) in old {
            match self.erase(&path) {
                Ok(()) | Err(fat::Error::NotFound) => {}
                Err(e) => return Err(self.fail(&path, e)),
            }
        }
        self.dirty.retain(|p, _| !below(p, from) && p != to);
        Ok(())
    }

    fn sync(&mut self, all: bool) -> usize {
        self.failed = false;
        if all {
            self.dirty.values_mut().for_each(|seen| *seen = false);
            self.list_bad = false;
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
        self.dirty.len() + self.list_bad as usize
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
            system: self.system.is_some(),
        }
    }

    fn reserved(&self, path: &str) -> bool {
        let Some(s) = &self.system else { return false };
        same_name(path, LIST) || same_name(path, &format!("{ROOT}{s}"))
    }
}
