//! KatharsisOS: UEFI'den açılan, ring 0'da HolyC çalıştıran pencereli sistem.
#![no_main]
#![no_std]

extern crate alloc;

mod acpi;
mod ahci;
mod api;
mod arch;
mod arkheos;
mod ayar;
mod belge;
mod con;
mod disk;
mod dma;
mod donanim;
mod ed;
mod ekran;
mod gfx;
mod global;
mod goruntu;
mod gorev;
mod hda;
mod heap;
mod ipucu;
mod kasa;
mod kbd;
mod kuran;
mod net;
mod nvme;
mod pci;
mod pencere;
mod pil;
mod ses;
mod virtio;
mod usbdisk;
mod wav;
mod xhci;
mod yazi;

use alloc::string::String;
use core::arch::asm;
use hstd::hal::Hal;
use uefi::boot::{self, AllocateType, MemoryType};
use uefi::prelude::*;
use uefi::runtime::ResetType;

/// Açılışın ve zamanlayıcının yığını; pencerelerinki `gorev`dedir.
const STACK: usize = 1 << 20;

static DISK: &[(&str, hstd::fs::Builtin)] = include!(concat!(env!("OUT_DIR"), "/disk.rs"));

static HAL: Hal = Hal {
    write: |mut s| {
        // Uzun metin öbür pencereleri bekletmesin, kesilebilsin diye parça parça yazılır.
        while !s.is_empty() && !pencere::cur().break_pending() {
            let max = s.floor_char_boundary(4096);
            let cut = if max < s.len() { s[..max].rfind('\n').map_or(max, |i| i + 1) } else { max };
            con::print(&s[..cut]);
            s = &s[cut..];
            gorev::check();
        }
    },
    read_line: || {
        con::read_line(false).map(|mut l| {
            l.push('\n');
            l
        })
    },
    sleep_ms: |ms| {
        let end = arch::ticks().saturating_add(ms);
        while arch::ticks() < end && !pencere::cur().break_pending() {
            gorev::sleep_until(end);
        }
    },
    now_ms: arch::yerel_ms,
    interrupted: || {
        gorev::check();
        pencere::cur().take_break()
    },
    cwd: || pencere::cur().cwd.clone(),
    mem: || heap::HEAP.mem(),
    yigin: gorev::kalan,
};

#[entry]
fn main() -> Status {
    let _ = boot::set_watchdog_timer(0, 0x10000, None);
    let Some(fb) = ekran::pick() else {
        // Ürün yazılımının yazı tipinde yalnız Latin-1 var; metin ona göre seçildi.
        uefi::system::with_stdout(|o| {
            let _ = o.output_string(cstr16!(
                "\r\nKatharsisOS: 640x480 veya daha büyük, uygun bir ekran yok (GOP).\r\n10 saniye sonra geri dönülüyor.\r\n"
            ));
        });
        boot::stall(10_000_000);
        return Status::UNSUPPORTED;
    };
    acpi::init();
    donanim::init();
    disk::find_boot();
    net::mt7921::firmware_oku();
    let mut size = 512usize << 20;
    let base = loop {
        // Önce 4 GB'ın altı: bazı kartlar (Wi-Fi) DMA'yı 32 bit adresle yapar.
        let al = |t| boot::allocate_pages(t, MemoryType::LOADER_DATA, size >> 12);
        match al(AllocateType::MaxAddress(u32::MAX.into())).or_else(|_| al(AllocateType::AnyPages)) {
            Ok(p) => break p.as_ptr() as usize,
            Err(_) if size > 64 << 20 => size /= 2,
            Err(e) => return e.status(),
        }
    };
    unsafe {
        // Buradan sonra makine bizim; UEFI'den yalnız yeniden başlatma kalır.
        let harita = boot::exit_boot_services(None);
        asm!("cli");
        pil::harita(&harita);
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
    let fb = FB.get().unwrap();
    gfx::init(fb);
    pencere::init();
    arch::init();
    dma::write_combine(fb.base as u64, (fb.stride * fb.h * 4) as u64);
    #[cfg(feature = "disk-dene")]
    virtio::disk_dene();
    #[cfg(feature = "ag-dene")]
    net::ag_dene();
    hstd::hal::set(&HAL);
    holyp::host::register(api::FNS);
    hstd::fs::install(DISK);
    hda::init();
    xhci::init();
    disk::init();
    ayar::load();
    pil::baslat();
    pencere::run()
}

/// HolyP dizgisi olarak yazar.
fn quote(s: &str) -> String {
    let s = s.replace('\\', "\\\\").replace('"', "\\\"").replace('$', "$$");
    alloc::format!("\"{s}\"")
}

const ALONE: [(&str, &str); 14] = [
    ("exit", "exit"),
    ("clear", "Clear;"),
    ("help", "Help;"),
    ("giris", "DocOpen(\"/Doc/Giris.DD\");"),
    ("giriş", "DocOpen(\"/Doc/Giris.DD\");"),
    ("ayarlar", "Ayarlar;"),
    ("shutdown", "ShutDown;"),
    ("wifi", "Wifi;"),
    ("ressam", "Ressam;"),
    ("muzik", "Arinma;"),
    ("müzik", "Arinma;"),
    ("not", "Not;"),
    ("notlar", "Not;"),
    ("rapor", "#include \"/Lib/Rapor.HC\"\nRapor;"),
];
const WITH_ARG: [(&str, &str); 15] = [
    ("cd", "Cd"),
    ("ls", "Ls"),
    ("pwd", "Pwd"),
    ("cat", "Type"),
    ("mkdir", "NewDir"),
    ("rm", "Rm"),
    ("ed", "Ed"),
    ("pvim", "Pvim"),
    ("web", "Web"),
    ("wav", "Wav"),
    ("paylas", "Paylas"),
    ("kuran", "Quran"),
    ("kasa", "Kasa"),
    ("pkg", "Pkg"),
    ("arkheos", "Arkheos"),
];

/// `/Arac` klasöründeki betiğin yolu: `gorev` yazılınca `/Arac/gorev.motorice` çalışır.
fn arac(ad: &str) -> Option<String> {
    let uygun = !ad.is_empty() && ad.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    let yol = alloc::format!("/Arac/{ad}{}", arkheos::UZANTI);
    (uygun && hstd::fs::is_file(&yol)).then_some(yol)
}

/// Kabuğa HolyP yerine yazılabilen kısa komutlar. `ALONE` tek başına yazılır, harf boyu
/// önemsizdir. Ötekiler `cd Demo` biçimindedir: satırın kalanı olduğu gibi tek dosya adı ya da adrestir.
/// `exit` pencereyi kapatır; programların içindeki `Exit` bundan etkilenmez.
fn shell_word(src: &str) -> Option<String> {
    let line = src.trim().trim_end_matches(';').trim_end();
    let word = line.strip_suffix("()").unwrap_or(line);
    if let Some((_, cmd)) = ALONE.iter().find(|(k, _)| word.eq_ignore_ascii_case(k)) {
        return Some(String::from(*cmd));
    }
    let (name, arg) = line.split_once(' ').unwrap_or((word, ""));
    // `Yedekle.motorice /Home/Yedek`: betik adıyla da çalışır. Tırnaklar değerleri ayırır.
    let arac = arac(name);
    if name == "arkheos" || arac.is_some() || arkheos::betik_mi(name) {
        let kalan = arg.trim();
        let satir = match &arac {
            Some(yol) => alloc::format!("{yol} {kalan}"),
            None if name == "arkheos" => kalan.into(),
            None => line.into(),
        };
        let kod = kalan.starts_with(|c| "=(+-*<>&|!?^%,[".contains(c)) || satir.contains('\n');
        return (!kod).then(|| alloc::format!("Arkheos({});", quote(&satir)));
    }
    let (_, f) = WITH_ARG.iter().find(|(k, _)| *k == name)?;
    let arg = arg.trim();
    // `cd = 5` gibi satırlar bu adda bir değişkendir; çok satırlı metin de HolyP'dir.
    if arg.contains('\n') || arg.starts_with(|c| "=(+-*<>&|!?^%,[".contains(c)) {
        return None;
    }
    let arg = arg.strip_prefix('"').and_then(|a| a.strip_suffix('"')).unwrap_or(arg);
    // Paket yöneticisi yalnız kullanılınca yüklenir: her pencerede 1 MB tutmasın.
    let pre = if name == "pkg" { "#include \"/Lib/Pkg.HC\"\n" } else { "" };
    Some(if arg.is_empty() { alloc::format!("{pre}{f};") } else { alloc::format!("{pre}{f}({});", quote(arg)) })
}

/// Uçbirim penceresinin görevi. `first` boş değilse ilk komuttur.
pub fn shell(first: String) {
    let mut s = holyp::ReplSession::new_stdout();
    // Karşılama yazısı yalnız ilk pencerede çıkar.
    pencere::cur().con.muted = pencere::cur().id != 1;
    let adam = eval(&mut s, "#include \"/Adam.HC\"");
    pencere::cur().con.muted = false;
    if let Err(e) = adam {
        print_error(&e, &s, "");
        rescue();
    } else if pencere::cur().id == 1 && s.adlar().any(|a| a == "KulKarsila") {
        // Kullanıcının kendi Adam.HC'sinde bu işlev bulunmayabilir.
        run(&mut s, "KulKarsila;");
    }
    if !first.is_empty() {
        run(&mut s, &first);
    }
    let mut buf = String::new();
    while !pencere::cur().closing() {
        con::print("$FG,18$");
        if buf.is_empty() {
            let cwd = pencere::cur().cwd.clone();
            con::print_raw(if cwd.is_empty() { "/" } else { &cwd });
            con::print(">$FG$ ");
        } else {
            con::print("..$FG$ ");
        }
        let Some(line) = con::read_line(true) else {
            buf.clear();
            ses::stop_of(pencere::cur().id);
            continue;
        };
        buf.push_str(&line);
        buf.push('\n');
        if holyp::balanced(&buf) {
            let src = core::mem::take(&mut buf);
            match shell_word(&src).as_deref() {
                Some("exit") => _ = pencere::close(pencere::cur().id),
                Some(cmd) => run(&mut s, cmd),
                None if src.trim().is_empty() => {}
                None => run(&mut s, &src),
            }
        }
    }
}

/// Kullanıcı sistem dosyalarını bozmuş ya da silmiş olabilir; kilitli kalmasın.
fn rescue() {
    con::set_fg(4);
    con::print_raw(
        "Bir sistem dosyası yüklenemedi; bazı komutlar eksik olabilir.\n\
         Kabukta şunu yazarak dosyayı ilk hâline döndürün, sonra yeniden başlatın:\n  \
         FileReset(\"/Adam.HC\");   (hata başka dosyadaysa onun adıyla: /Lib/Ses.HC, /Ayarlar.HC)\n",
    );
    con::reset_color();
}

fn run(s: &mut holyp::ReplSession, src: &str) {
    let t0 = arch::tsc();
    let r = eval(s, src);
    let us = arch::tsc_us(arch::tsc() - t0);
    match r {
        Ok(ans) if !ans.is_empty() && ans != "NULL" => {
            con::print(&alloc::format!("$FG,2${}.{:06}s ans=", us / 1_000_000, us % 1_000_000));
            con::print_raw(&ans);
            con::print("$FG$\n");
        }
        Ok(_) => {}
        Err(e) => print_error(&e, s, src),
    }
}

/// Çalıştırır ve programın bıraktığını toparlar: ton, renk, elle yenileme, bekleyen kesme.
fn eval(s: &mut holyp::ReplSession, src: &str) -> holyp::Result<String> {
    let http = net::istemci::isaret();
    pencere::cur().take_wheel(); // önceki programdan kalan
    let r = s.eval(src);
    let w = pencere::cur();
    ses::tone_off_of(w.id);
    con::reset_color();
    w.manual = false;
    w.area = None;
    w.take_break();
    con::fresh_line();
    hstd::kalici::sync(false);
    match r {
        Ok(o) => Ok(o.ans),
        Err(e) if e.message == holyp::EXIT_MSG => Ok(String::new()),
        Err(mut e) => {
            // Yarıda kalan program açtığı istekleri artık kapatamaz.
            net::istemci::kapat_pencerenin(w.id, http);
            if e.message.starts_with("interrupted") {
                ses::stop_of(w.id);
                w.layer.clear();
            }
            // Oturum, dosyadaki hataya komut satırının metnini ekler; doğrusu diskten okunur.
            if e.span.as_ref().is_some_and(|s| !s.file.starts_with('<')) {
                e.source_line = None;
            }
            Err(e)
        }
    }
}

/// `satir`: kabuğa yazılan metin; dosyadan çalışan programda boş.
fn print_error(e: &holyp::Error, s: &holyp::ReplSession, satir: &str) {
    let i = ipucu::bul(s, satir, e);
    if !matches!(i, Some(ipucu::Ipucu::Komut(_))) {
        con::set_fg(4);
        con::print_raw(&alloc::format!("{e}\n"));
        con::reset_color();
    }
    if let Some(ipucu::Ipucu::Komut(m) | ipucu::Ipucu::Ek(m)) = i {
        con::print("$FG,18$İpucu:$FG$ ");
        con::print_raw(&m);
        con::print("\n");
    }
}

/// Editörün F5'i: dosya, kabuk komutları yüklü yeni bir oturumda çalışır. Kabuğun tanımlarını
/// ne görür ne bozar; oturum sonunda atıldığından ikinci çalıştırma da temiz başlar.
fn run_file(path: &str) -> holyp::Result<()> {
    if arkheos::betik_mi(path) {
        let r = arkheos::dosya(path, &[]);
        con::reset_color();
        con::fresh_line();
        pencere::cur().take_break();
        hstd::kalici::sync(false);
        return r;
    }
    let mut s = holyp::ReplSession::new_stdout();
    pencere::cur().con.muted = true;
    let adam = eval(&mut s, "#include \"/Adam.HC\";");
    pencere::cur().con.muted = false;
    if let Err(e) = adam {
        print_error(&e, &s, "");
        rescue();
    }
    let r = eval(&mut s, &alloc::format!("#include {};", quote(path)));
    if let Err(e) = &r {
        print_error(e, &s, "");
    }
    net::istemci::kapat_pencerenin(pencere::cur().id, 0);
    r.map(|_| ())
}

/// Çalıştırma penceresinin görevi: sıradaki işi yapar, sonra bir tuş ya da yeni F5 bekler.
pub fn runner() {
    while let Some(path) = pencere::cur().job.take() {
        let w = pencere::cur();
        w.take_break();
        w.keys.clear();
        ses::stop_of(w.id);
        con::clear();
        con::print_raw(&alloc::format!("── {path} ──\n"));
        let r = run_file(&path);
        if pencere::cur().job.is_some() {
            continue; // yeni F5 bunu kesti
        }
        pencere::report(r);
        con::print("$FG,18$[Kapatmak için bir tuşa bas]$FG$");
        // Programın okumadığı tuşlar beklemeyi atlatmasın.
        pencere::cur().keys.clear();
        con::wait_key();
    }
    pencere::back_to_editor();
}

/// Ayarlar penceresinin görevi; program bitince pencere kapanır.
pub fn settings() {
    sistem_programi("/Ayarlar.HC");
}

/// Not defteri penceresinin görevi.
pub fn notlar() {
    sistem_programi("/Notlar.HC");
}

fn sistem_programi(yol: &str) {
    if run_file(yol).is_err() && !pencere::cur().closing() {
        rescue();
        con::wait_key();
    }
}

/// Önce UEFI, olmazsa ACPI; kapatma hiç olmazsa kullanıcıya bırakılır.
pub fn reset(off: bool) -> ! {
    net::yigin::kapat();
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
    pencere::draw();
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
    net::yigin::kapat();
    let _ = writeln!(Serial, "\nÇEKİRDEK PANİĞİ: {info}");
    if gfx::ready() {
        // Yığın bellek bitmiş olabilir; ekrana ayırma yapmadan yazılır.
        struct Screen(usize, usize);
        impl Write for Screen {
            fn write_str(&mut self, s: &str) -> core::fmt::Result {
                for c in s.chars() {
                    if c == '\n' || self.0 >= gfx::cols() - 2 {
                        (self.0, self.1) = (2, (self.1 + 1).min(gfx::rows() - 1));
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
        g.owner.fill(gfx::NO_LAYER);
        g.cursor = None;
        let _ = write!(Screen(2, 2), "ÇEKİRDEK PANİĞİ\n\n{info}\n\nMakineyi yeniden başlatın.");
        g.present(false, &[]);
    }
    arch::halt()
}
