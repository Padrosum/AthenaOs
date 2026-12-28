//! HolyP'nin tarayıcı konağı. Derleyici ve VM, KatharsisOS'taki `crates/holyp` ile aynıdır; burada yalnız
//! donanımın yerini tutan katman vardır: yazı, saat ve 640x480 çizim alanı.
//!
//! Dosya, ağ, ses ve klavye işlevleri yoktur. Program bir Web Worker içinde koşar.
mod ekran;

use ekran::EKRAN;
use holyp::host::HostFn;
use holyp::{Error, ReplSession, Value, Vm};
use hstd::hal::{Hal, Mem};
use std::cell::{Cell, RefCell};

#[link(wasm_import_module = "konak")]
unsafe extern "C" {
    /// Program çıktısı (UTF-8).
    fn yaz(p: *const u8, n: usize);
    /// Çizim alanı hazır; sayfa onu kopyalar.
    fn kare(p: *const u8, n: usize);
    fn saat() -> f64;
    /// Yazıları siler.
    fn temizle();
}

const BELLEK: usize = 128 << 20;

thread_local! {
    static OTURUM: RefCell<Option<ReplSession>> = const { RefCell::new(None) };
    static SON: Cell<f64> = const { Cell::new(0.0) };
}

fn simdi() -> f64 {
    unsafe { saat() }
}

fn gonder(s: &str) {
    unsafe { yaz(s.as_ptr(), s.len()) }
}

fn ciz() {
    EKRAN.with_borrow(|e| unsafe { kare(e.px.as_ptr(), e.px.len()) });
}

fn bekle(ms: u64) {
    ciz();
    let son = (simdi() + ms as f64).min(SON.get());
    while simdi() < son {
        std::hint::spin_loop();
    }
}

fn bellek() -> Mem {
    let dolu = core::arch::wasm32::memory_size(0) << 16;
    let free = BELLEK.saturating_sub(dolu);
    Mem { free, largest: free, total: BELLEK }
}

static HAL: Hal = Hal {
    write: gonder,
    read_line: || None,
    sleep_ms: bekle,
    now_ms: || simdi() as i64,
    interrupted: || simdi() > SON.get(),
    mem: bellek,
    cwd: String::new,
    // Yığın belleğin başındadır ve sıfıra doğru büyür: bir yerelin adresi kalan yerdir.
    yigin: || {
        let x = 0u8;
        core::hint::black_box(&x) as *const u8 as usize
    },
};

fn int(a: &[Value], i: usize) -> i64 {
    a.get(i).map_or(0, Value::as_i64)
}

fn renk(a: &[Value], i: usize) -> u8 {
    u8::try_from(int(a, i)).ok().filter(|c| *c < 23).unwrap_or(ekran::SAYDAM)
}

macro_rules! konak {
    ($($ad:literal, $n:literal, $f:expr;)*) => {
        static ISLEVLER: &[HostFn] = &[$(HostFn { name: $ad, arity: $n, run: $f }),*];
    };
}

konak! {
    "Cls", 0, |_, _| { unsafe { temizle() }; Ok(Value::Nil) };
    "GrCls", 0, |_, _| { EKRAN.with_borrow_mut(|e| e.sil()); Ok(Value::Nil) };
    "GrPlot", 3, |_, a| {
        EKRAN.with_borrow_mut(|e| e.nokta(int(a, 0), int(a, 1), renk(a, 2)));
        Ok(Value::Nil)
    };
    "GrLine", 5, |_, a| {
        EKRAN.with_borrow_mut(|e| e.cizgi(int(a, 0), int(a, 1), int(a, 2), int(a, 3), renk(a, 4)));
        Ok(Value::Nil)
    };
    "GrRect", 5, |_, a| {
        EKRAN.with_borrow_mut(|e| e.kutu(int(a, 0), int(a, 1), int(a, 2), int(a, 3), renk(a, 4)));
        Ok(Value::Nil)
    };
    "GrCircle", 4, |_, a| {
        EKRAN.with_borrow_mut(|e| e.cember(int(a, 0), int(a, 1), int(a, 2), renk(a, 3)));
        Ok(Value::Nil)
    };
    "GrPrint", 4, |vm: &mut Vm, a: &[Value]| {
        let s = a.get(2).map_or_else(String::new, |v| vm.stringify(v));
        EKRAN.with_borrow_mut(|e| e.yazi(int(a, 0), int(a, 1), &s, renk(a, 3)));
        Ok(Value::Nil)
    };
    "GrFlip", 0, |_, _| { ciz(); Ok(Value::Nil) };
    "Ticks", 0, |_, _| Ok(Value::I64(simdi() as i64));
}

/// Sayfanın metni yazacağı yer.
#[unsafe(no_mangle)]
pub extern "C" fn ayir(n: usize) -> *mut u8 {
    Box::leak(vec![0u8; n].into_boxed_slice()).as_mut_ptr()
}

/// Metni en çok `sure` ms çalıştırır; sonsuz döngü de orada kesilir. 0: bitti, 1: HolyP hatası (iletisi yazıldı), 2: ayraç açık, satır sürüyor.
///
/// # Safety
/// `p`, `ayir(n)` ile alınmış ve UTF-8 ile doldurulmuş olmalı; burada geri verilir.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn calistir(p: *mut u8, n: usize, sure: f64) -> i32 {
    let b = unsafe { Box::from_raw(core::ptr::slice_from_raw_parts_mut(p, n)) };
    let src = String::from_utf8_lossy(&b);
    if !holyp::balanced(&src) {
        return 2;
    }
    OTURUM.with_borrow_mut(|o| {
        let s = o.get_or_insert_with(|| {
            hstd::hal::set(&HAL);
            holyp::host::register(ISLEVLER);
            ReplSession::new_stdout()
        });
        SON.set(simdi() + sure);
        let r = s.eval(&src);
        ciz();
        match r {
            Ok(o) if o.ans.is_empty() || o.ans == "NULL" => 0,
            Ok(o) => {
                gonder(&format!("$FG,2$ans={}$FG$\n", o.ans.replace('$', "$$")));
                0
            }
            Err(e) if e.message == holyp::EXIT_MSG => 0,
            Err(e) => {
                hata(&e);
                1
            }
        }
    })
}

fn hata(e: &Error) {
    gonder(&format!("$FG,4${}$FG$\n", e.to_string().replace('$', "$$")));
}
