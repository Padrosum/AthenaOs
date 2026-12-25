//! Kalıcı disk: FAT32 birimini bulur ve bağlar; `/Home` ve sistemdeki her değişiklik oradadır
//! (bkz. `hstd::kalici`).
//!
//! Yalnız etiketi tam olarak `ATHENAOS` (ya da eski `RUSTTEMPLE`) olan birime yazılır; ötekiler yalnız okunur, çünkü
//! kullanıcının gerçek diskleri takılı olabilir.
use crate::global::Global;
use crate::{ahci, con, ekran, gorev, heap, nvme, pencere, usbdisk, virtio};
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
use uefi::boot::image_handle;
use uefi::proto::device_path::media::{HardDrive, PartitionSignature};
use uefi::proto::device_path::DevicePath;
use uefi::proto::loaded_image::LoadedImage;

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

/// Kalıcı disk olmayanlar; yalnız [`ReadOnly`] üzerinden okunur. Sürücüler bir kez kurulur:
/// yeniden aramak, bağlı diskin denetleyicisini sıfırlardı.
static REST: Global<Vec<Box<dyn BlockDev>>> = Global::new(Vec::new());

fn all() -> impl Iterator<Item = Box<dyn BlockDev>> {
    let v = virtio::find().into_iter().map(|d| Box::new(d) as Box<dyn BlockDev>);
    v.chain(ahci::find()).chain(nvme::find()).chain(usbdisk::find())
}

/// Sistemin açıldığı bölümün kimliği.
static BOOT: Global<Option<bolum::Id>> = Global::new(None);

/// ExitBootServices'ten önce çağrılır. CD'den ya da bölümsüz diskten açılınca kimlik yoktur.
pub fn find_boot() {
    let id = || {
        let from = ekran::open::<LoadedImage>(image_handle())?.device()?;
        let path = ekran::open::<DevicePath>(from)?;
        let disk = path.node_iter().find_map(|n| <&HardDrive>::try_from(n).ok())?;
        match disk.partition_signature() {
            PartitionSignature::Mbr(s) if s != [0; 4] => Some(bolum::Id::Mbr(s)),
            PartitionSignature::Guid(g) => Some(bolum::Id::Gpt(g.to_bytes())),
            _ => None,
        }
    };
    *BOOT.get() = id();
}

/// Diskteki ilk `ATHENAOS` bölümü.
fn ours(dev: &mut Box<dyn BlockDev>) -> Option<bolum::Region> {
    bolum::scan(dev).unwrap_or_default().into_iter().find(|r| {
        match Fat::mount(Part { dev: ReadOnly(dev), start: r.start, len: r.len }) {
            Ok(f) => LABELS.contains(&f.label()),
            Err(e) => {
                if e == fat::Error::Corrupt {
                    red("Bozuk bir FAT32 birimi atlandı.");
                }
                false
            }
        }
    })
}

/// `ATHENAOS` birimini bağlar; birden çoksa sistemin açıldığı disktekini, o yoksa ilkini.
/// Disk yoksa sessizdir.
pub fn init() {
    let mut devs: Vec<_> = all().collect();
    let found: Vec<_> =
        devs.iter_mut().enumerate().filter_map(|(i, d)| Some((i, ours(d)?))).collect();
    let boot = BOOT.get().as_ref();
    let own = found.iter().find(|(i, _)| boot.is_some_and(|b| bolum::has(&mut devs[*i], b)));
    if own.is_none() && found.len() > 1 {
        red("Birden çok ATHENAOS diski takılı; ilk bulunan kullanılıyor.");
    }
    let Some((i, r)) = own.or(found.first()).copied() else {
        *REST.get() = devs;
        return;
    };
    let dev = devs.remove(i);
    *REST.get() = devs;
    // Çalışırken sığan, açılışta da sığsın: `Mem::fits_file` ile aynı pay.
    let limit = heap::HEAP.free().saturating_sub(heap::HEAP.total() / 8);
    let done = Fat::mount(Part { dev, start: r.start, len: r.len })
        .and_then(|f| kalici::mount(f, limit, red));
    match done {
        Ok(()) => print_info(),
        Err(e) => red(&format!("Kalıcı disk bağlanmadı: {e}. Dosyalar RAM'de kalacak.")),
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
            "Kalıcı disk: {}, {}, {} boş\n",
            i.label,
            size(i.total),
            size(free)
        )),
        Err(e) => red(&format!("Kalıcı disk okunamıyor: {e}")),
    }
    if !i.system {
        red("Diskteki Sistem ve AthenaOs-Sistem klasörleri sizin; yalnız /Home saklanıyor.");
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
        // Kopya diske de iner; yarıda dolmasın diye önceden sayılır, sekizde biri boş kalır.
        let mut room = kalici::info().and_then(|i| i.free.ok()).map_or(u64::MAX, |f| f - f / 8);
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
                let need = (data.len() as u64).next_multiple_of(4096) + 256;
                room = room
                    .checked_sub(need)
                    .ok_or_else(|| Error::msg("RedSea: kalıcı diskte yer yetmiyor"))?;
                let dst = format!("{to}{name}");
                fs::write(&dst, data).map_err(|e| io(&dst, e))?;
                n += 1;
            }
        }
        return Ok(n);
    }
    Err(Error::msg("TempleOS (RedSea) diski bulunamadı ya da başka pencere onu okuyor"))
}
