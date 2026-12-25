//! HolyC'den çağrılabilen çekirdek işlevleri.
use crate::gfx::{self, TRANSPARENT};
use crate::{arch, con, heap, kbd};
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
        let s = vm.stringify(&a[2]);
        gfx::get().print(int(a, 0), int(a, 1), &s, color(a, 3));
        Ok(Nil)
    };
    "GrFlip", 0, |_, _| { con::flip(); Ok(Nil) };
    // Klavye ve fare
    "KeyGet", 0, |_, _| match con::wait_key() {
        Some(k) => Ok(I64(k as i64)),
        None => Err(Error::msg("interrupted (Ctrl+Alt+C)")),
    };
    "KeyScan", 0, |_, _| Ok(I64(kbd::pop().unwrap_or(0) as i64));
    "KeyDown", 1, |_, a| Ok(Bool(kbd::is_down(int(a, 0) as usize)));
    "KbdUS", 1, |_, a| { kbd::LAYOUT_US.store(int(a, 0) != 0, Relaxed); Ok(Nil) };
    "MsX", 0, |_, _| Ok(I64(kbd::MOUSE_X.load(Relaxed) as i64));
    "MsY", 0, |_, _| Ok(I64(kbd::MOUSE_Y.load(Relaxed) as i64));
    "MsBtn", 0, |_, _| Ok(I64(kbd::MOUSE_B.load(Relaxed) as i64));
    // Ses ve sistem
    "Snd", 1, |_, a| { arch::sound(int(a, 0).clamp(0, 20_000) as u32); Ok(Nil) };
    "Ticks", 0, |_, _| Ok(I64(arch::ticks() as i64));
    "MemUsed", 0, |_, _| Ok(I64(heap::HEAP.used() as i64));
    "DskUsed", 0, |_, _| Ok(I64(hstd::fs::used() as i64));
    "Reboot", 0, |_, _| -> R { crate::reset(false) };
    "ShutDown", 0, |_, _| -> R { crate::reset(true) };
}
