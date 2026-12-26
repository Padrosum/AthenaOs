//! PS/2 klavye ve fare. Çözümleme kesmede yapılır; tuşlar ve fare düğmeleri oluş sırasıyla tek
//! halka tampona girer. Tamponu yalnız pencere yöneticisi okur ([`next`]) ve odaktaki pencereye
//! dağıtır; programlar buraya doğrudan bakmaz.
use crate::arch::{inb, outb};
use crate::gfx;
use core::sync::atomic::{
    AtomicBool, AtomicI32, AtomicU8, AtomicU64, AtomicUsize, Ordering::*,
};

pub const SHIFT: u32 = 1 << 24;
pub const CTRL: u32 = 1 << 25;
pub const ALT: u32 = 1 << 26;
/// Karakteri olmayan tuşlar: SPECIAL + tarama kodu.
pub const SPECIAL: u32 = 0x1F_0000;
pub const UP: u32 = SPECIAL + 0x48;
pub const DOWN: u32 = SPECIAL + 0x50;
pub const LEFT: u32 = SPECIAL + 0x4B;
pub const RIGHT: u32 = SPECIAL + 0x4D;
pub const HOME: u32 = SPECIAL + 0x47;
pub const END: u32 = SPECIAL + 0x4F;
pub const PGUP: u32 = SPECIAL + 0x49;
pub const PGDN: u32 = SPECIAL + 0x51;
pub const DEL: u32 = SPECIAL + 0x53;

const N: usize = 512;
/// Halkada bırakmalar ve fare için ayrılan yer; doluyken yeni basmalar atılır.
const SPARE: usize = 128;
static BUF: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];
static HEAD: AtomicUsize = AtomicUsize::new(0);
static TAIL: AtomicUsize = AtomicUsize::new(0);
/// Basılı tuşlar; genişletilmiş kodlar +128.
static DOWNS: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];
static EXT: AtomicBool = AtomicBool::new(false);
static CAPS: AtomicBool = AtomicBool::new(false);
pub static LAYOUT_US: AtomicBool = AtomicBool::new(false);

pub static MOUSE_X: AtomicI32 = AtomicI32::new(320);
pub static MOUSE_Y: AtomicI32 = AtomicI32::new(240);
pub static MOUSE_B: AtomicU8 = AtomicU8::new(0);
pub static MOUSE_SEEN: AtomicBool = AtomicBool::new(false);
static MP: [AtomicU8; 3] = [const { AtomicU8::new(0) }; 3];
/// PS/2 fare tekerlekli: paket dört bayt.
static WHEELED: AtomicBool = AtomicBool::new(false);
static MI: AtomicUsize = AtomicUsize::new(0);

// Tarama kodu 0x02..=0x0D, 0x10..=0x1B, 0x1E..=0x29, 0x2B, 0x2C..=0x35, 0x56
type Map = [&'static str; 6];
const TR: Map = ["1234567890*-", "qwertyuıopğü", "asdfghjklşi\"", ",", "zxcvbnmöç.", "<"];
const TR_SHIFT: Map = ["!'^+%&/()=?_", "QWERTYUIOPĞÜ", "ASDFGHJKLŞİé", ";", "ZXCVBNMÖÇ:", ">"];
const TR_ALTGR: Map = [" £#$½ {[]}\\|", "@ €        ~", "           <", "`", "          ", "|"];
const US: Map = ["1234567890-=", "qwertyuiop[]", "asdfghjkl;'`", "\\", "zxcvbnm,./", "\\"];
const US_SHIFT: Map = ["!@#$%^&*()_+", "QWERTYUIOP{}", "ASDFGHJKL:\"~", "|", "ZXCVBNM<>?", "|"];

fn lookup(m: &Map, sc: u8) -> Option<char> {
    let (row, i) = match sc {
        0x02..=0x0D => (0, sc - 0x02),
        0x10..=0x1B => (1, sc - 0x10),
        0x1E..=0x29 => (2, sc - 0x1E),
        0x2B => (3, 0),
        0x2C..=0x35 => (4, sc - 0x2C),
        0x56 => (5, 0),
        _ => return None,
    };
    m[row].chars().nth(i as usize)
}

fn wait(mask: u8, want: u8) -> bool {
    (0..100_000).any(|_| inb(0x64) & mask == want)
}
fn cmd(c: u8) {
    wait(2, 0);
    outb(0x64, c);
}
fn data(d: u8) {
    wait(2, 0);
    outb(0x60, d);
}
fn reply() -> Option<u8> {
    wait(1, 1).then(|| inb(0x60))
}

pub fn init() {
    // PS/2 denetleyicisi olmayan bilgisayar: yanıt beklemek açılışı 10 sn geciktirir.
    if inb(0x64) == 0xFF {
        return;
    }
    cmd(0xAD);
    cmd(0xA7);
    while inb(0x64) & 1 != 0 && inb(0x64) != 0xFF {
        inb(0x60);
    }
    cmd(0x20);
    // Kesmeler açık, saatler açık, tarama kodu kümesi 1'e çevrilsin.
    let cfg = (reply().unwrap_or(0) | 0x43) & !0x30;
    cmd(0x60);
    data(cfg);
    cmd(0xAE);
    cmd(0xA8);
    let aux = |c| {
        cmd(0xD4);
        data(c);
        reply()
    };
    if aux(0xF6) == Some(0xFA) {
        // Tekerlek ancak bu hız dizisinden sonra bildirilir; fare o zaman kendini 3 diye tanıtır.
        for c in [0xF3, 200, 0xF3, 100, 0xF3, 80] {
            aux(c);
        }
        WHEELED.store(aux(0xF2) == Some(0xFA) && reply() == Some(3), Relaxed);
        aux(0xF3);
        aux(100);
    }
    aux(0xF4);
    data(0xF4);
    reply();
}

pub fn on_irq() {
    for _ in 0..16 {
        let st = inb(0x64);
        if st & 1 == 0 || st == 0xFF {
            return;
        }
        let b = inb(0x60);
        if st & 0x20 != 0 { mouse_byte(b) } else { key_byte(b) }
    }
}

fn mouse_byte(b: u8) {
    let i = MI.load(Relaxed);
    if i == 0 && b & 8 == 0 {
        return; // eşzaman kaydı
    }
    let last = if WHEELED.load(Relaxed) { 3 } else { 2 };
    if i < last {
        MP[i].store(b, Relaxed);
        MI.store(i + 1, Relaxed);
        return;
    }
    MI.store(0, Relaxed);
    let f = MP[0].load(Relaxed) as i32;
    let y = if last == 3 {
        // Alt dört bit adım, aşağı artı; üstünde kimi farelerde ek düğmeler durur.
        wheel(((b << 4) as i8 >> 4) as i32);
        MP[2].load(Relaxed)
    } else {
        b
    };
    if f & 0xC0 != 0 {
        return;
    }
    let dx = MP[1].load(Relaxed) as i32 - (f << 4 & 0x100);
    let dy = y as i32 - (f << 3 & 0x100);
    move_mouse(dx, -dy, f as u8);
}

/// Halkadaki kayıt.
pub enum Input {
    /// `ix` tarama kodu (genişletilmişler +128); `key` çözülmüş tuş, yoksa 0. `repeat`: tuş zaten
    /// basılıydı.
    Key { ix: usize, press: bool, repeat: bool, key: u32 },
    /// Düğmeler değişti; yer, değiştiği andaki yerdir.
    Mouse { x: usize, y: usize, buttons: u8 },
    /// Tekerlek döndü; aşağı artı.
    Wheel { x: usize, y: usize, by: i8 },
}

const PRESS: u64 = 1 << 40;
const REPEAT: u64 = 1 << 41;
const MOUSE: u64 = 1 << 42;
const WHEEL: u64 = 1 << 43;

fn push(v: u64, spare: usize) {
    let h = HEAD.load(Relaxed);
    if h.wrapping_sub(TAIL.load(Acquire)) < N - spare {
        BUF[h % N].store(v, Relaxed);
        HEAD.store(h.wrapping_add(1), Release);
    }
}

pub fn next() -> Option<Input> {
    let t = TAIL.load(Relaxed);
    if t == HEAD.load(Acquire) {
        return None;
    }
    let v = BUF[t % N].load(Relaxed);
    TAIL.store(t.wrapping_add(1), Release);
    let (x, y) = ((v >> 8 & 0xFFF) as usize, (v >> 20 & 0xFFF) as usize);
    Some(if v & WHEEL != 0 {
        Input::Wheel { x, y, by: v as i8 }
    } else if v & MOUSE != 0 {
        Input::Mouse { x, y, buttons: v as u8 }
    } else {
        Input::Key {
            ix: (v >> 32 & 0xFF) as usize,
            press: v & PRESS != 0,
            repeat: v & REPEAT != 0,
            key: v as u32,
        }
    })
}

fn key_byte(b: u8) {
    if b == 0xE0 {
        EXT.store(true, Relaxed);
        return;
    }
    if b >= 0xFA || b == 0xE1 {
        return; // ACK, yeniden gönder, Pause öneki
    }
    let ext = EXT.swap(false, Relaxed);
    let sc = b & 0x7F;
    key(sc as usize + if ext { 128 } else { 0 }, b & 0x80 == 0);
}

/// USB klavyeden bir basma ya da bırakma. `ix` `KeyDown` dizinidir: küme 1 tarama kodu,
/// genişletilmişler +128. Basılı tutma yinelemesi yeni basmayla bildirilir. Yalnız kesmeden.
pub fn usb_key(ix: u8, press: bool) {
    key(ix as usize, press);
}

/// USB fareden göreli hareket (sağ ve aşağı artı) ve düğmeler. Yalnız kesmeden.
pub fn usb_mouse(dx: i32, dy: i32, buttons: u8) {
    move_mouse(dx, dy, buttons);
}

/// Tekerlek adımı, aşağı artı. Yalnız kesmeden. Halka doluysa atılır; düğme bırakmalarına yer kalır.
pub fn wheel(by: i32) {
    if by != 0 {
        let (x, y) = (MOUSE_X.load(Relaxed) as u64, MOUSE_Y.load(Relaxed) as u64);
        push(WHEEL | y << 20 | x << 8 | by.clamp(-127, 127) as i8 as u8 as u64, SPARE);
    }
}

fn move_mouse(dx: i32, dy: i32, buttons: u8) {
    let x = (MOUSE_X.load(Relaxed) + dx).clamp(0, gfx::w() as i32 - 1);
    let y = (MOUSE_Y.load(Relaxed) + dy).clamp(0, gfx::h() as i32 - 1);
    MOUSE_X.store(x, Relaxed);
    MOUSE_Y.store(y, Relaxed);
    let buttons = buttons & 7;
    if MOUSE_B.swap(buttons, Relaxed) != buttons {
        push(MOUSE | (y as u64) << 20 | (x as u64) << 8 | buttons as u64, 0);
    }
    MOUSE_SEEN.store(true, Relaxed);
}

fn key(ix: usize, press: bool) {
    let (sc, ext) = (ix as u8 & 0x7F, ix >= 128);
    let was_down = DOWNS[ix].swap(press, Relaxed);
    if sc == 0 {
        return;
    }
    let at = (ix as u64) << 32;
    if press {
        let repeat = if was_down { REPEAT } else { 0 };
        push(at | PRESS | repeat | translate(sc, ext) as u64, SPARE);
    } else {
        push(at, 0);
    }
}

/// Basılan tuşun karakteri ya da özel kodu, değiştirici bitleriyle; kendi başına tuş üretmiyorsa 0.
fn translate(sc: u8, ext: bool) -> u32 {
    let on = |i: usize| DOWNS[i].load(Relaxed);
    let shift = on(0x2A) || on(0x36);
    let ctrl = on(0x1D) || on(0x1D + 128);
    let (alt, altgr) = (on(0x38), on(0x38 + 128));
    if sc == 0x3A {
        CAPS.fetch_xor(true, Relaxed);
        return 0;
    }
    let us = LAYOUT_US.load(Relaxed);
    let ch = if ext {
        match sc {
            0x1C => Some('\n'),
            0x35 => Some('/'),
            _ => None,
        }
    } else {
        match sc {
            0x01 => Some('\x1b'),
            0x0E => Some('\x08'),
            0x0F => Some('\t'),
            0x1C => Some('\n'),
            0x39 => Some(' '),
            0x37 => Some('*'),
            0x4A => Some('-'),
            0x4E => Some('+'),
            _ if altgr && !us => lookup(&TR_ALTGR, sc).filter(|c| *c != ' '),
            _ => {
                let (lo, hi) = if us { (&US, &US_SHIFT) } else { (&TR, &TR_SHIFT) };
                let c = lookup(lo, sc);
                let caps = CAPS.load(Relaxed) && c.is_some_and(char::is_alphabetic);
                if shift != caps { lookup(hi, sc) } else { c }
            }
        }
    };
    let mut k = match ch {
        Some(c) => c as u32,
        // Shift, Ctrl ve Alt tek başına tuş üretmez.
        None if matches!(sc, 0x2A | 0x36 | 0x1D | 0x38 | 0x45 | 0x46) => return 0,
        None => SPECIAL + sc as u32,
    };
    k |= if shift { SHIFT } else { 0 } | if ctrl { CTRL } else { 0 } | if alt { ALT } else { 0 };
    k
}
