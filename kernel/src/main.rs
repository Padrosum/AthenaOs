//! RustTemple: UEFI'den açılan, ring 0'da HolyC çalıştıran tek görevli sistem.
#![no_main]
#![no_std]

extern crate alloc;

mod acpi;
mod ahci;
mod api;
mod arch;
mod con;
mod disk;
mod dma;
mod ed;
mod gfx;
mod global;
mod hda;
mod heap;
mod kbd;
mod nvme;
mod pci;
mod ses;
mod virtio;
mod usbdisk;
mod xhci;

use alloc::string::String;
use core::arch::asm;
use core::sync::atomic::Ordering::Relaxed;
use hstd::hal::Hal;
use uefi::boot::{self, AllocateType, MemoryType};
use uefi::prelude::*;
use uefi::proto::console::gop::{GraphicsOutput, PixelFormat};
use uefi::runtime::ResetType;

const STACK: usize = 16 << 20;

static DISK: &[(&str, Option<&[u8]>)] = include!(concat!(env!("OUT_DIR"), "/disk.rs"));

static HAL: Hal = Hal {
    write: con::print,
    read_line: || {
        con::read_line(false).map(|mut l| {
            l.push('\n');
            l
        })
    },
    sleep_ms: |ms| {
        let end = arch::ticks().saturating_add(ms);
        while arch::ticks() < end && !kbd::break_pending() {
            con::tick();
            arch::idle();
        }
    },
    now_ms: arch::unix_ms,
    interrupted: || {
        con::tick();
        kbd::take_break()
    },
};

/// 640x480'in tam katı olan en büyük kipi seçer.
fn pick_mode() -> gfx::Fb {
    let h = boot::get_handle_for_protocol::<GraphicsOutput>().expect("GOP yok");
    let mut gop = boot::open_protocol_exclusive::<GraphicsOutput>(h).expect("GOP açılamadı");
    let usable = |f: PixelFormat| matches!(f, PixelFormat::Rgb | PixelFormat::Bgr);
    let best = gop
        .modes()
        .filter(|m| usable(m.info().pixel_format()))
        .filter(|m| {
            let (w, h) = m.info().resolution();
            (640..=1920).contains(&w) && (480..=1440).contains(&h)
        })
        .max_by_key(|m| {
            let (w, h) = m.info().resolution();
            let s = (w / 640).min(h / 480);
            // Önce ölçek, sonra en az boş kenar.
            (s, usize::MAX - (w * h - s * s * 640 * 480))
        });
    if let Some(m) = best {
        // Olmazsa ürün yazılımının açık kipiyle devam edilir.
        let _ = gop.set_mode(&m);
    }
    let i = gop.current_mode_info();
    assert!(usable(i.pixel_format()), "Doğrusal çerçeve arabelleği yok");
    let (w, h) = i.resolution();
    gfx::Fb {
        base: gop.frame_buffer().as_mut_ptr() as *mut u32,
        w,
        h,
        stride: i.stride(),
        rgb: i.pixel_format() == PixelFormat::Rgb,
    }
}

#[entry]
fn main() -> Status {
    let _ = boot::set_watchdog_timer(0, 0x10000, None);
    let fb = pick_mode();
    acpi::init();
    let mut size = 512usize << 20;
    let base = loop {
        match boot::allocate_pages(AllocateType::AnyPages, MemoryType::LOADER_DATA, size >> 12) {
            Ok(p) => break p.as_ptr() as usize,
            Err(_) if size > 64 << 20 => size /= 2,
            Err(e) => return e.status(),
        }
    };
    unsafe {
        // Buradan sonra makine bizim; UEFI'den yalnız yeniden başlatma kalır.
        let _ = boot::exit_boot_services(None);
        asm!("cli");
        heap::HEAP.init(base + STACK, size - STACK);
        FB.get().replace(fb);
        asm!(
            "mov rsp, {sp}",
            "xor ebp, ebp",
            "sub rsp, 32",
            "call {f}",
            "ud2",
            sp = in(reg) base + STACK,
            f = sym kernel,
            options(noreturn)
        )
    }
}

static FB: global::Global<Option<gfx::Fb>> = global::Global::new(None);

extern "win64" fn kernel() -> ! {
    gfx::init(FB.get().unwrap());
    con::init();
    arch::init();
    #[cfg(feature = "disk-dene")]
    virtio::disk_dene();
    hstd::hal::set(&HAL);
    holyp::host::register(api::FNS);
    for (path, data) in DISK {
        let r = match data {
            Some(d) => hstd::fs::write(path, d.to_vec()),
            None => hstd::fs::create_dir(path),
        };
        r.expect("RAM disk doldurulamadı");
    }
    hda::init();
    xhci::init();
    disk::init();
    shell()
}

fn shell() -> ! {
    let mut s = holyp::ReplSession::new_stdout();
    run(&mut s, "#include \"/Adam.HC\"", false);
    let mut buf = String::new();
    let mut clip = None;
    loop {
        while let Some(path) = ed::take_request() {
            if let Err(e) = ed::run(&path, &mut clip) {
                con::set_fg(4);
                con::print_raw(&alloc::format!("Ed: {e}\n"));
                con::reset_color();
            }
        }
        con::print(if buf.is_empty() { "$FG,4$/>$FG$ " } else { "$FG,4$..$FG$ " });
        let Some(line) = con::read_line(true) else {
            buf.clear();
            ses::stop();
            continue;
        };
        buf.push_str(&line);
        buf.push('\n');
        if holyp::balanced(&buf) {
            let src = core::mem::take(&mut buf);
            if !src.trim().is_empty() {
                run(&mut s, &src, true);
            }
        }
    }
}

fn run(s: &mut holyp::ReplSession, src: &str, show: bool) {
    let t0 = arch::tsc();
    let r = eval(s, src);
    let us = arch::tsc_us(arch::tsc() - t0);
    match r {
        Ok(ans) if show && !ans.is_empty() && ans != "NULL" => {
            con::print(&alloc::format!("$FG,2${}.{:06}s ans=", us / 1_000_000, us % 1_000_000));
            con::print_raw(&ans);
            con::print("$FG$\n");
        }
        Ok(_) => {}
        Err(e) => print_error(&e),
    }
}

/// Çalıştırır ve programın bıraktığını toparlar: ton, renk, elle yenileme, bekleyen kesme.
fn eval(s: &mut holyp::ReplSession, src: &str) -> holyp::Result<String> {
    let r = s.eval(src);
    ses::tone(0);
    con::reset_color();
    con::auto_draw();
    kbd::take_break();
    con::fresh_line();
    hstd::kalici::sync(false);
    match r {
        Ok(o) => Ok(o.ans),
        Err(e) if e.message == holyp::EXIT_MSG => Ok(String::new()),
        Err(mut e) => {
            if e.message.starts_with("interrupted") {
                ses::stop();
                gfx::get().dc.fill(gfx::TRANSPARENT);
            }
            // Oturum, dosyadaki hataya komut satırının metnini ekler; doğrusu diskten okunur.
            if e.span.as_ref().is_some_and(|s| !s.file.starts_with('<')) {
                e.source_line = None;
            }
            Err(e)
        }
    }
}

fn print_error(e: &holyp::Error) {
    con::set_fg(4);
    con::print_raw(&alloc::format!("{e}\n"));
    con::reset_color();
}

/// Editörün F5'i: dosya, kabuk komutları yüklü yeni bir oturumda çalışır. Kabuğun tanımlarını
/// ne görür ne bozar; oturum sonunda atıldığından ikinci çalıştırma da temiz başlar.
pub fn run_file(path: &str) -> holyp::Result<()> {
    let mut s = holyp::ReplSession::new_stdout();
    con::MUTED.store(true, Relaxed);
    let adam = eval(&mut s, "#include \"/Adam.HC\";");
    con::MUTED.store(false, Relaxed);
    let path = path.replace('\\', "\\\\").replace('"', "\\\"").replace('$', "$$");
    let r = adam.and_then(|_| eval(&mut s, &alloc::format!("#include \"{path}\";")));
    if let Err(e) = &r {
        print_error(e);
    }
    r.map(|_| ())
}

/// Önce UEFI, olmazsa ACPI; kapatma hiç olmazsa kullanıcıya bırakılır.
pub fn reset(off: bool) -> ! {
    uefi_reset(off);
    unsafe { asm!("cli") };
    ses::speaker(0);
    hda::shut();
    if !off {
        acpi::reboot();
    }
    acpi::power_off();
    con::fresh_line();
    con::print("$FG,4$Makine kapatılamadı. Güç düğmesinden elle kapatabilirsiniz.$FG$\n");
    con::draw();
    arch::halt()
}

/// `runtime::reset` hiç dönmez sayılır (`-> !`); çalışmayan ürün yazılımında dönülebilsin diye
/// ResetSystem, sistem tablosundan dönüş türü boş bir işlev olarak çağrılır. `!` türüyle
/// çağrılsaydı derleyici çağrıdan sonrasını silerdi.
fn uefi_reset(off: bool) {
    type Reset = unsafe extern "efiapi" fn(ResetType, Status, usize, *const u8);
    let ty = if off { ResetType::SHUTDOWN } else { ResetType::COLD };
    let Some(st) = uefi::table::system_table_raw() else { return };
    unsafe {
        let Some(rt) = st.as_ref().runtime_services.as_ref() else { return };
        let f: Reset = core::mem::transmute(rt.reset_system as *const ());
        f(ty, Status::SUCCESS, 0, core::ptr::null());
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    use core::fmt::Write;
    use core::sync::atomic::{AtomicBool, Ordering};
    static AGAIN: AtomicBool = AtomicBool::new(false);
    struct Serial;
    impl Write for Serial {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            arch::serial(s);
            Ok(())
        }
    }
    unsafe { asm!("cli") };
    ses::speaker(0);
    hda::shut();
    if AGAIN.swap(true, Ordering::Relaxed) {
        arch::halt();
    }
    let _ = writeln!(Serial, "\nÇEKİRDEK PANİĞİ: {info}");
    if gfx::ready() {
        // Yığın bellek bitmiş olabilir; ekrana ayırma yapmadan yazılır.
        struct Screen(usize, usize);
        impl Write for Screen {
            fn write_str(&mut self, s: &str) -> core::fmt::Result {
                for c in s.chars() {
                    if c == '\n' || self.0 >= gfx::COLS - 2 {
                        (self.0, self.1) = (2, (self.1 + 1).min(gfx::ROWS - 1));
                    }
                    if c != '\n' {
                        let mut b = [0; 4];
                        gfx::get().text(self.0, self.1, c.encode_utf8(&mut b), 15, 4);
                        self.0 += 1;
                    }
                }
                Ok(())
            }
        }
        let g = gfx::get();
        g.cells.fill(gfx::Cell { ch: b' ', fg: 15, bg: 4 });
        g.dc.fill(gfx::TRANSPARENT);
        g.cursor = None;
        let _ = write!(Screen(2, 2), "ÇEKİRDEK PANİĞİ\n\n{info}\n\nMakineyi yeniden başlatın.");
        g.present(false);
    }
    arch::halt()
}
