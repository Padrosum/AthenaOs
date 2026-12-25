//! Kalıcı disk: FAT32 birimini bulur ve `/Home` olarak bağlar (bkz. `hstd::kalici`).
//!
//! Yalnız etiketi tam olarak `RUSTTEMPLE` olan birime yazılır; ötekiler yalnız okunur, çünkü
//! kullanıcının gerçek diskleri takılı olabilir.
use crate::{ahci, con, heap, nvme, virtio};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use blok::{BlockDev, Part, bolum};
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
use fat::Fat;
use holyp::{Error, Result};
use hstd::kalici;

const LABEL: &str = "RUSTTEMPLE";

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
    con::fresh_line();
    con::set_fg(4);
    con::print_raw(s);
    con::reset_color();
    con::print_raw("\n");
}

fn all() -> impl Iterator<Item = Box<dyn BlockDev>> {
    let v = virtio::find().into_iter().map(|d| Box::new(d) as Box<dyn BlockDev>);
    v.chain(ahci::find()).chain(nvme::find())
}

/// İlk `RUSTTEMPLE` birimini bağlar. Disk yoksa sessizdir.
pub fn init() {
    for mut dev in all() {
        for r in bolum::scan(&mut dev).unwrap_or_default() {
            match Fat::mount(Part {
                dev: ReadOnly(&mut dev),
                start: r.start,
                len: r.len,
            }) {
                Ok(f) if f.label() == LABEL => {}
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
                    "{LABEL} bağlanmadı: {e}. Dosyalar RAM'de kalacak."
                )),
            }
            return;
        }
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
