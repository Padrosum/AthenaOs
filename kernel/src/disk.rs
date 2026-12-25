//! Kalıcı disk: FAT32 birimini bulur ve `/Home` olarak bağlar (bkz. `hstd::kalici`).
//!
//! Yalnız etiketi tam olarak `ATHENAOS` (ya da eski `RUSTTEMPLE`) olan birime yazılır; ötekiler yalnız okunur, çünkü
//! kullanıcının gerçek diskleri takılı olabilir.
use crate::global::Global;
use crate::{ahci, con, gorev, heap, nvme, pencere, usbdisk, virtio};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use blok::{BlockDev, Part, bolum};
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
use fat::Fat;
use holyp::{Error, Result};
use hstd::{fs, kalici};
use redsea::RedSea;

/// İkincisi projenin eski adı; o adla kurulan diskler de açılır.
const LABELS: [&str; 2] = ["ATHENAOS", "RUSTTEMPLE"];

/// Etiketi okurken aygıtı ödünç almak için. Yazmaz: tanınmayan birim güvende kalsın.
struct ReadOnly<'a>(&'a mut Box<dyn BlockDev>);

impl BlockDev for ReadOnly<'_> {
    fn sectors(&self) -> u64 {
        self.0.sectors()
    }
    fn read(&mut self, lba: u64, buf: &mut [u8]) -> blok::Result<()> {
        self.0.read(lba, buf)
    }
    fn write(&mut self, _: u64, _: &[u8]) -> blok::Result<()> {
        Err(blok::Error::Io)
    }
    fn flush(&mut self) -> blok::Result<()> {
        Err(blok::Error::Io)
    }
}

fn red(s: &str) {
    if pencere::cur().doc.is_some() {
        pencere::notice(s); // editör penceresinde uçbirim metni görünmez
    }
    con::fresh_line();
    con::set_fg(4);
    con::print_raw(s);
    con::reset_color();
    con::print_raw("\n");
}

/// `/Home` olmayan diskler; yalnız [`ReadOnly`] üzerinden okunur. Sürücüler bir kez kurulur:
/// yeniden aramak, bağlı diskin denetleyicisini sıfırlardı.
static REST: Global<Vec<Box<dyn BlockDev>>> = Global::new(Vec::new());

fn all() -> impl Iterator<Item = Box<dyn BlockDev>> {
    let v = virtio::find().into_iter().map(|d| Box::new(d) as Box<dyn BlockDev>);
    v.chain(ahci::find()).chain(nvme::find()).chain(usbdisk::find())
}

/// İlk `ATHENAOS` birimini bağlar. Disk yoksa sessizdir.
pub fn init() {
    let mut devs = all();
    while let Some(mut dev) = devs.next() {
        for r in bolum::scan(&mut dev).unwrap_or_default() {
            match Fat::mount(Part {
                dev: ReadOnly(&mut dev),
                start: r.start,
                len: r.len,
            }) {
                Ok(f) if LABELS.contains(&f.label()) => {}
                Err(fat::Error::Corrupt) => {
                    red("Bozuk bir FAT32 birimi atlandı.");
                    continue;
                }
                _ => continue,
            }
            let limit = heap::HEAP.total() / 2;
            let done = Fat::mount(Part {
                dev,
                start: r.start,
                len: r.len,
            })
            .and_then(|f| kalici::mount(f, limit, red));
            match done {
                Ok(()) => print_info(),
                Err(e) => red(&format!(
                    "/Home diski bağlanmadı: {e}. Dosyalar RAM'de kalacak."
                )),
            }
            REST.get().extend(devs);
            return;
        }
        REST.get().push(dev);
    }
}

fn size(n: u64) -> String {
    if n < 10 << 20 {
        format!("{} KB", n >> 10)
    } else {
        format!("{} MB", n >> 20)
    }
}

pub fn print_info() {
    let Some(i) = kalici::info() else {
        con::print_raw("Disk yok: dosyalar RAM'de, kapanınca silinir.\n");
        return;
    };
    match i.free {
        Ok(free) => con::print_raw(&format!(
            "/Home diskte: {}, {}, {} boş\n",
            i.label,
            size(i.total),
            size(free)
        )),
        Err(e) => red(&format!("/Home diski okunamıyor: {e}")),
    }
}

/// Kapanmadan önce her şeyi yazar. Yazılamayan varsa ilk seferde kapanmayı durdurur.
pub fn before_off() -> Result<()> {
    static WARNED: AtomicBool = AtomicBool::new(false);
    let n = kalici::sync(true);
    if !WARNED.swap(n > 0, Relaxed) && n > 0 {
        let s = format!("{n} dosya diske yazılamadı; kaybolmasını göze alıyorsan komutu yinele");
        return Err(Error::msg(s));
    }
    Ok(())
}

struct Rest(Vec<Box<dyn BlockDev>>);

impl Drop for Rest {
    fn drop(&mut self) {
        *REST.get() = core::mem::take(&mut self.0);
    }
}

/// İlk TempleOS (RedSea) birimini `to` klasörüne kopyalar, `.Z` dosyalarını açar. Diske yazmaz.
pub fn copy_redsea(to: &str) -> Result<i64> {
    let to = fs::canonical(to);
    let bad = |e: redsea::Error| Error::msg(format!("RedSea: {e}"));
    let io = |p: &str, e: hstd::io::Error| Error::msg(format!("{p}: {e}"));
    let mkdir = |p: &str| match fs::is_dir(p) {
        true => Ok(()),
        false => fs::create_dir(p).map_err(|e| io(p, e)),
    };
    // Kopyalarken sıra başka pencereye geçebilir; aygıtlar o sırada burada durur.
    let mut devs = Rest(core::mem::take(REST.get()));
    for dev in &mut devs.0 {
        let mut dev = ReadOnly(dev);
        let Ok(Some(r)) = redsea::find(&mut dev) else { continue };
        let mut rs = RedSea::mount(Part { dev, start: r.start, len: r.len }).map_err(bad)?;
        mkdir(&to)?;
        let (mut n, mut left) = (0, (heap::HEAP.total() - heap::HEAP.used()) / 2);
        let mut todo = alloc::vec![String::new()];
        while let Some(dir) = todo.pop() {
            for e in rs.list(&dir).map_err(bad)? {
                gorev::check();
                if pencere::cur().break_pending() {
                    return Err(Error::msg("interrupted (Ctrl+Alt+C)"));
                }
                let from = format!("{dir}/{}", e.name);
                if e.is_dir {
                    let dst = format!("{to}{from}");
                    mkdir(&dst)?;
                    todo.push(from);
                    continue;
                }
                let full = || Error::msg("RedSea: bellek yetmiyor");
                left = left.checked_sub(e.size as usize + 256).ok_or_else(full)?;
                let raw = rs.read(&from).map_err(bad)?;
                // Açılmayan dosya sıkıştırılmış haliyle kalır.
                let (name, data) = match from.strip_suffix(".Z").zip(redsea::expand(&raw).ok()) {
                    Some((name, data)) => (name, data),
                    None => (&*from, raw),
                };
                // Yığın blokları ikinin kuvvetine yuvarlar.
                left = left.checked_sub(data.len().next_power_of_two()).ok_or_else(full)?;
                let dst = format!("{to}{name}");
                fs::write(&dst, data).map_err(|e| io(&dst, e))?;
                n += 1;
            }
        }
        return Ok(n);
    }
    Err(Error::msg("TempleOS (RedSea) diski bulunamadı ya da başka pencere onu okuyor"))
}
