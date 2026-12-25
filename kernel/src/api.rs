//! HolyC'den çağrılabilen çekirdek işlevleri.
use crate::gfx::{self, TRANSPARENT};
use crate::{arch, con, disk, heap, kbd, ses};
use core::sync::atomic::Ordering::Relaxed;
use holyp::host::HostFn;
use holyp::{Error, Result, Value, Vm};
use Value::{Bool, I64, Nil};

type R = Result<Value>;

fn int(a: &[Value], i: usize) -> i64 {
    a.get(i).map_or(0, Value::as_i64)
}
/// Renk 0-15; dışındaki her değer (ör. TRANSPARENT) katmanı siler.
fn color(a: &[Value], i: usize) -> u8 {
    u8::try_from(int(a, i)).ok().filter(|c| *c < 16).unwrap_or(TRANSPARENT)
}

macro_rules! host {
    ($($name:literal, $n:literal, $f:expr;)*) => {
        pub static FNS: &[HostFn] = &[$(HostFn { name: $name, arity: $n, run: $f }),*];
    };
}

host! {
    // Ekran
    "Cls", 0, |_, _| { con::clear(); Ok(Nil) };
    "GrCls", 0, |_, _| { gfx::get().dc.fill(TRANSPARENT); Ok(Nil) };
    "GrPlot", 3, |_, a| { gfx::get().plot(int(a, 0), int(a, 1), color(a, 2)); Ok(Nil) };
    "GrLine", 5, |_, a| {
        gfx::get().line(int(a, 0), int(a, 1), int(a, 2), int(a, 3), color(a, 4));
        Ok(Nil)
    };
    "GrRect", 5, |_, a| {
        gfx::get().rect(int(a, 0), int(a, 1), int(a, 2), int(a, 3), color(a, 4));
        Ok(Nil)
    };
    "GrCircle", 4, |_, a| {
        gfx::get().circle(int(a, 0), int(a, 1), int(a, 2), color(a, 3));
        Ok(Nil)
    };
    "GrPrint", 4, |vm: &mut Vm, a: &[Value]| {
        let s = a.get(2).map_or_else(alloc::string::String::new, |v| vm.stringify(v));
        gfx::get().print(int(a, 0), int(a, 1), &s, color(a, 3));
        Ok(Nil)
    };
    "GrSprite", 6, |vm: &mut Vm, a: &[Value]| {
        let (w, h) = (int(a, 2), int(a, 3));
        if !(1..=gfx::W as i64).contains(&w) {
            return Err(Error::msg("GrSprite: genişlik 1-640 olmalı"));
        }
        if !(1..=gfx::H as i64).contains(&h) {
            return Err(Error::msg("GrSprite: yükseklik 1-480 olmalı"));
        }
        let ptr = a.get(4).ok_or_else(|| Error::msg("GrSprite: piksel göstericisi yok"))?;
        let (w, h) = (w as usize, h as usize);
        let pix = vm.copy_from(ptr, w * h)?;
        if pix.len() < w * h {
            return Err(Error::msg("GrSprite: piksel verisi eksik"));
        }
        gfx::get().sprite(int(a, 0), int(a, 1), w, h, &pix, int(a, 5));
        Ok(Nil)
    };
    "GrFill", 3, |_, a| {
        gfx::get().fill(int(a, 0), int(a, 1), color(a, 2));
        Ok(Nil)
    };
    "GrScroll", 2, |_, a| {
        gfx::get().scroll(int(a, 0), int(a, 1));
        Ok(Nil)
    };
    "GrPeek", 2, |_, a| Ok(I64(gfx::get().peek(int(a, 0), int(a, 1))));
    "GrFlip", 0, |_, _| { con::flip(); Ok(Nil) };
    // Klavye ve fare
    "KeyGet", 0, |_, _| match con::wait_key() {
        Some(k) => Ok(I64(k as i64)),
        None => Err(Error::msg("interrupted (Ctrl+Alt+C)")),
    };
    "KeyScan", 0, |_, _| Ok(I64(kbd::pop().unwrap_or(0) as i64));
    "KeyEvent", 0, |_, _| Ok(I64(kbd::pop_event() as i64));
    "KeyDown", 1, |_, a| Ok(Bool(kbd::is_down(int(a, 0) as usize)));
    "KbdUS", 1, |_, a| { kbd::LAYOUT_US.store(int(a, 0) != 0, Relaxed); Ok(Nil) };
    "MsX", 0, |_, _| Ok(I64(kbd::MOUSE_X.load(Relaxed) as i64));
    "MsY", 0, |_, _| Ok(I64(kbd::MOUSE_Y.load(Relaxed) as i64));
    "MsBtn", 0, |_, _| Ok(I64(kbd::MOUSE_B.load(Relaxed) as i64));
    // Ses
    "Snd", 1, |_, a| { ses::tone(int(a, 0)); Ok(Nil) };
    "Sweep", 3, |_, a| { ses::sweep(int(a, 0), int(a, 1), int(a, 2)); Ok(Nil) };
    "Play", 1, |vm: &mut Vm, a: &[Value]| {
        ses::play(&vm.stringify(&a[0])).map(|_| Nil).map_err(Error::msg)
    };
    "PlayWait", 0, |_, _| {
        while ses::playing() && !kbd::break_pending() {
            con::tick();
            arch::idle();
        }
        Ok(Nil)
    };
    "PlayStop", 0, |_, _| { ses::stop(); Ok(Nil) };
    "Playing", 0, |_, _| Ok(Bool(ses::playing()));
    "Tempo", 1, |_, a| { ses::tempo(int(a, 0)); Ok(Nil) };
    "Mute", 1, |_, a| { ses::mute(int(a, 0) != 0); Ok(Nil) };
    // Sistem
    "Date", 0, |_, _| { con::print_raw(&con::clock()); con::print_raw("\n"); Ok(Nil) };
    "History", 0, |_, _| { con::print_history(); Ok(Nil) };
    "Color", 2, |_, a| match (color(a, 0), color(a, 1)) {
        (fg, bg) if fg < 16 && bg < 16 && fg != bg => { con::set_theme(fg, bg); Ok(Nil) }
        _ => Err(Error::msg("Color: iki farklı renk ister, 0-15")),
    };
    "Ticks", 0, |_, _| Ok(I64(arch::ticks() as i64));
    "MemUsed", 0, |_, _| Ok(I64(heap::HEAP.used() as i64));
    "MemTotal", 0, |_, _| Ok(I64(heap::HEAP.total() as i64));
    "DskUsed", 0, |_, _| Ok(I64(hstd::fs::used() as i64));
    "DskInfo", 0, |_, _| { disk::print_info(); Ok(Nil) };
    "Sync", 0, |_, _| match hstd::kalici::sync(true) {
        0 => Ok(Nil),
        n => Err(Error::msg(alloc::format!("{n} dosya diske yazılamadı"))),
    };
    // Adam.HC'deki `Ed` bunu çağırır; editör komut bitince açılır.
    "EdOpen", 1, |vm: &mut Vm, a: &[Value]| {
        crate::ed::request(match &a[0] {
            Value::Str(_) | Value::Ptr(_) => vm.stringify(&a[0]),
            _ => alloc::string::String::new(),
        });
        Ok(Nil)
    };
    "RsCopy", 1, |vm: &mut Vm, a: &[Value]| {
        let to = a.first().map_or_else(alloc::string::String::new, |v| vm.stringify(v));
        disk::copy_redsea(&to).map(I64)
    };
    "Reboot", 0, |_, _| -> R { disk::before_off()?; crate::reset(false) };
    "ShutDown", 0, |_, _| -> R { disk::before_off()?; crate::reset(true) };
}
