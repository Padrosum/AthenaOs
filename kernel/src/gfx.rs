//! 16 renkli ekran. Metin katmanı ile pencerelerin çizim katmanları birleştirilip ekrana basılır.
//!
//! Panelin kipi açılışta seçilir ve değişmez. Değişen, çalışma alanının boyudur (`w`, `h`): küçük alan
//! büyütülerek, büyük alan nokta nokta basılır. Açılışta 640x480'dir, Ayarlar'dan değişir.
use crate::global::Global;
use crate::kbd;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Klasik alan; hiçbir kip bundan küçük değildir.
pub const W: usize = 640;
pub const H: usize = 480;
/// En büyük alan, piksel: her pencere iki katman tutar.
const MAX_AREA: usize = 2560 * 1600;
static WIDTH: AtomicUsize = AtomicUsize::new(W);
static HEIGHT: AtomicUsize = AtomicUsize::new(H);
static MODE: AtomicUsize = AtomicUsize::new(0);

/// Çalışma alanının eni, piksel; 8'in katıdır.
pub fn w() -> usize {
    WIDTH.load(Relaxed)
}
pub fn h() -> usize {
    HEIGHT.load(Relaxed)
}
pub fn cols() -> usize {
    w() / 8
}
pub fn rows() -> usize {
    h() / 8
}
pub const TRANSPARENT: u8 = 0xFF;
/// `Cell.fg` içinde altı çizili biti.
pub const UNDERLINE: u8 = 0x80;

static FONT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/font.bin"));

// TempleOS'un 16 rengi (0xRRGGBB).
const PALETTE: [u32; 16] = [
    0x000000, 0x0000AA, 0x00AA00, 0x00AAAA, 0xAA0000, 0xAA00AA, 0xAA5500, 0xAAAAAA,
    0x555555, 0x5555FF, 0x55FF55, 0x55FFFF, 0xFF5555, 0xFF55FF, 0xFFFF55, 0xFFFFFF,
];

// Tema renkleri: 16 rengin ardından gelir, Ayarlar'dan değişir. `$FG,18$` ve `Gr*` de tanır.
pub const TEXT: u8 = 16;
pub const GROUND: u8 = 17;
pub const HEAD: u8 = 18;
/// Vurgu; yalnız belgeler ve programlar kullanır.
const ACCENT: u8 = 19;
pub const LINK: u8 = 20;
pub const BAR_TEXT: u8 = 21;
pub const BAR: u8 = 22;
/// Kullanılabilen renk sayısı.
pub const COLORS: u8 = 23;

/// Yumuşak kenarlı yazının ara tonları: her çift 16 basamakta zeminden yazı rengine gider.
const TON_AT: usize = 0x20;
const TONLAR: [(u8, u8); 5] = [(TEXT, GROUND), (HEAD, GROUND), (ACCENT, GROUND), (LINK, GROUND), (BAR_TEXT, BAR)];

/// `c` renginin zeminiyle karışımı; `pay` 0 zemin, 15 rengin kendisi. Zemini belli olmayan renk
/// karışmaz: payı yarıyı geçiyorsa kendisi, geçmiyorsa saydamdır.
pub fn ton(c: u8, pay: u8) -> u8 {
    // Tonun tonu: soluk renkle yazılan yazının kenarı da yumuşak olur.
    if let Some(i) = (c as usize).checked_sub(TON_AT).filter(|i| *i < TONLAR.len() * 16) {
        return (TON_AT + i / 16 * 16 + (i % 16 * pay.min(15) as usize + 7) / 15) as u8;
    }
    match TONLAR.iter().position(|t| t.0 == c) {
        Some(i) => (TON_AT + i * 16) as u8 + pay.min(15),
        None if pay > 7 => c,
        None => TRANSPARENT,
    }
}

/// `var`, `yeni` ile aynı tonların daha koyusu mu?
pub fn ton_koyu(var: i64, yeni: u8) -> bool {
    let sira = |c: i64| usize::try_from(c).ok()?.checked_sub(TON_AT).filter(|i| *i < TONLAR.len() * 16);
    sira(var).zip(sira(yeni.into())).is_some_and(|(v, y)| v / 16 == y / 16 && v > y)
}

/// Programların verebildiği renk: temel renkler ve tonlar.
pub fn gecerli(c: u8) -> bool {
    c < COLORS || (TON_AT..TON_AT + TONLAR.len() * 16).contains(&(c as usize))
}

/// Sırasıyla `TEXT`..`BAR`: bordo, gece, TempleOS.
pub const THEMES: [[u32; 7]; 3] = [
    [0x6B0F22, 0xFFF5F2, 0xD01030, 0xD03A14, 0xA3154F, 0xFFF5F2, 0x7A1026],
    [0xFFD8D2, 0x26060F, 0xFF6B5E, 0xFFB070, 0xFF9EC0, 0xFFE9E5, 0x8C1230],
    [0x0000AA, 0xFFFFFF, 0xAA00AA, 0xAA0000, 0x00AA00, 0xFFFFFF, 0x0000AA],
];
static THEME: AtomicUsize = AtomicUsize::new(0);

pub fn theme() -> usize {
    THEME.load(Relaxed)
}

/// Temayı değiştirir; açık bütün pencereler hemen yeni renklere döner.
pub fn set_theme(n: usize) {
    THEME.store(n, Relaxed);
    let g = get();
    for i in TEXT as usize..TON_AT + TONLAR.len() * 16 {
        g.pal[i] = g.fb.color(rgb(i as u8));
    }
    g.prev_cells.fill(None);
    g.shown.fill(TRANSPARENT);
}

/// Koyu temada sabit renkler tema zemininde okunmaz; yalnız ekrana basılırken parlak eşine döner.
fn readable(fg: u8, bg: u8) -> u8 {
    match fg {
        _ if theme() != 1 => fg,
        TEXT if matches!(bg, 7 | 10..=15) => 0,
        0 | 8 if bg == GROUND => 7,
        1..=7 if bg == GROUND => fg | 8,
        _ => fg,
    }
}

/// UEFI'nin verdiği doğrusal çerçeve arabelleği.
#[derive(Clone, Copy)]
pub struct Fb {
    pub base: *mut u32,
    pub w: usize,
    pub h: usize,
    pub stride: usize,
    /// Kırmızı, yeşil ve mavinin pikseldeki yeri, bit.
    pub shifts: [u32; 3],
}

impl Fb {
    fn color(&self, c: u32) -> u32 {
        let [r, g, b] = self.shifts;
        (c >> 16) << r | (c >> 8 & 0xFF) << g | (c & 0xFF) << b
    }
}

/// Seçilebilen bir çalışma alanı.
#[derive(Clone, Copy)]
pub struct Mode {
    /// Ayar dosyasındaki değeri: 0 klasik, ötekiler `zoom`un kendisi. Listedeki sıra saklanmaz,
    /// çünkü USB bellek başka ekranlı bir bilgisayarda da açılabilir.
    pub id: usize,
    pub w: usize,
    pub h: usize,
    /// Büyütme, yarım kat cinsinden: 3 = 1,5 kat.
    pub zoom: usize,
}

impl Mode {
    pub fn name(&self) -> String {
        let kind = if self.id == 0 { "klasik" } else { "tam ekran" };
        let half = if self.zoom % 2 == 1 { ",5" } else { "" };
        format!("{}x{} ({kind}, {}{half} kat)", self.w, self.h, self.zoom / 2)
    }
}

/// Ekran dizinindeki rengin 0xRRGGBB karşılığı, açık temaya göre.
pub fn rgb(i: u8) -> u32 {
    let i = i as usize;
    if let Some((c, z)) = i.checked_sub(TON_AT).and_then(|t| TONLAR.get(t / 16)) {
        let (c, z, pay) = (rgb(*c), rgb(*z), (i % 16) as u32);
        let kanal = |k: u32| ((c >> k & 0xFF) * pay + (z >> k & 0xFF) * (15 - pay) + 7) / 15 << k;
        return kanal(16) | kanal(8) | kanal(0);
    }
    let own = i.checked_sub(POINTER_AT).and_then(|i| POINTER_PAL.get(i));
    let own = own.or(i.checked_sub(TEXT as usize).and_then(|i| THEMES[theme()].get(i)));
    *own.unwrap_or(&PALETTE[i & 15])
}

/// Bu ekranda seçilebilenler: önce klasik, sonra ekranı dolduranlar, küçük alandan büyüğe.
pub fn modes() -> Vec<Mode> {
    let fb = get().fb;
    let classic = Mode { id: 0, w: W, h: H, zoom: 2 * (fb.w / W).min(fb.h / H).max(1) };
    let mut all = vec![classic];
    for zoom in (2..=2 * (fb.w / W).max(1) + 1).rev() {
        let (w, h) = (fb.w * 2 / zoom & !7, fb.h * 2 / zoom & !7);
        // Fare olayında koordinat 12 bittir.
        let fits = w >= W && h >= H && w * h <= MAX_AREA && w.max(h) < 4096;
        if fits && (w, h, zoom) != (W, H, classic.zoom) {
            all.push(Mode { id: zoom, w, h, zoom });
        }
    }
    all
}

/// Açık olan alanın `Mode::id`si.
pub fn mode() -> usize {
    MODE.load(Relaxed)
}

/// Bellek yetmiyorsa `None`.
fn filled<T: Clone>(n: usize, v: T) -> Option<Vec<T>> {
    let mut a = Vec::new();
    a.try_reserve_exact(n).ok()?;
    a.resize(n, v);
    Some(a)
}

#[derive(Clone, Copy, PartialEq)]
pub struct Cell {
    pub ch: u8,
    pub fg: u8,
    pub bg: u8,
}

pub struct Gfx {
    pub fb: Fb,
    pal: [u32; 256],
    /// `Mode::zoom`.
    pub zoom: usize,
    pub cells: Vec<Cell>,
    prev_cells: Vec<Option<Cell>>,
    /// Hücrede çizimi görünen katmanın `present`e verilen dizideki sırası; `NO_LAYER` yalnız metin.
    pub owner: Vec<u8>,
    text_fb: Vec<u8>,
    shown: Vec<u8>,
    row: Vec<u8>,
    line: Vec<u32>,
    /// İmleç hücresi.
    pub cursor: Option<(usize, usize)>,
}

pub const NO_LAYER: u8 = 0xFF;

/// Bir pencerenin çizim katmanı. Pencere ne boyda olursa olsun çalışma alanı kadardır; pencere
/// bunun sol üstünden sığan kadarını gösterir. Editör pencerelerinde boştur.
pub struct Layer {
    pub px: Vec<u8>,
    /// Son silmeden beri çizildi mi? Çizilmediyse birleştirirken atlanır.
    pub used: bool,
}

/// Birleştirilecek katman ve sol üstünün ekrandaki hücresi.
pub struct Placed<'a> {
    pub px: &'a [u8],
    pub col: usize,
    pub row: usize,
}

static GFX: Global<Option<Gfx>> = Global::new(None);

pub fn init(fb: Fb) {
    let pal = core::array::from_fn(|i| fb.color(rgb(i as u8)));
    *GFX.get() = Some(Gfx {
        fb,
        pal,
        zoom: 2,
        cells: Vec::new(),
        prev_cells: Vec::new(),
        text_fb: Vec::new(),
        owner: Vec::new(),
        shown: Vec::new(),
        row: Vec::new(),
        line: Vec::new(),
        cursor: None,
    });
    assert!(resize(&modes()[0]), "ekran için bellek yetmiyor");
}

/// Çalışma alanını değiştirir ve ekranı karartır. Bellek yetmiyorsa hiçbir şey değişmez, `false`
/// döner. Pencereler buna `pencere::set_screen` ile uyar; doğrudan çağrılmaz.
pub fn resize(m: &Mode) -> bool {
    let (n, cells) = (m.w * m.h, m.w * m.h / 64);
    let blank = Cell { ch: b' ', fg: TEXT, bg: GROUND };
    let make = || {
        Some((
            filled(cells, blank)?,
            filled(cells, None)?,
            filled(cells, NO_LAYER)?,
            filled(n, 0)?,
            filled(n, TRANSPARENT)?,
            filled(m.w, 0)?,
            filled(m.w * m.zoom / 2, 0)?,
        ))
    };
    let Some(new) = make() else { return false };
    let g = get();
    (g.cells, g.prev_cells, g.owner, g.text_fb, g.shown, g.row, g.line) = new;
    g.zoom = m.zoom;
    g.cursor = None;
    WIDTH.store(m.w, Relaxed);
    HEIGHT.store(m.h, Relaxed);
    MODE.store(m.id, Relaxed);
    let fb = g.fb;
    for y in 0..fb.h {
        for x in 0..fb.w {
            unsafe { fb.base.add(y * fb.stride + x).write_volatile(0) };
        }
    }
    true
}

pub fn get() -> &'static mut Gfx {
    GFX.get().as_mut().expect("ekran hazır değil")
}
pub fn ready() -> bool {
    GFX.get().is_some()
}

/// Unicode karakterin yazı tipindeki yeri; yoksa `?`.
pub fn glyph(c: char) -> u8 {
    const HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒıİşŞğĞªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■";
    match c {
        ' '..='~' => c as u8,
        '♪' => 0x0E,
        _ => HIGH.chars().position(|h| h == c).map_or(b'?', |i| 0x80 + i as u8),
    }
}

/// Fare imleci: Alihan'ın çizdiği P. Harfler [`POINTER_PAL`] renkleri, boşluk saydam; ucu sol üst.
const POINTER: [&[u8]; 16] = [
    b"aaa           ",
    b"abeaaaaaaaa   ",
    b"abbbbbbbccca  ",
    b" abeeeeccccda ",
    b" abeeeaaaaddda",
    b"  abeeaaaaddfa",
    b"  abeecaaaddfa",
    b"   abecccddda ",
    b"   abcccddaa  ",
    b"    abccaa    ",
    b"    abcca     ",
    b"     abdda    ",
    b"     abdda    ",
    b"      abdfa   ",
    b"      abffa   ",
    b"       aaa    ",
];
/// İmlecin kendi renkleri; 16 rengin dışındadır, ekran dizininde [`POINTER_AT`]ten başlar.
const POINTER_PAL: [u32; 6] = [0x2B0511, 0xFF7A6B, 0xB3122B, 0x820D29, 0xE3202F, 0x5C0A20];
const POINTER_AT: usize = 0xE0;

impl Gfx {
    pub fn text(&mut self, col: usize, row: usize, s: &str, fg: u8, bg: u8) {
        for (i, c) in s.chars().enumerate().take(cols().saturating_sub(col)) {
            self.cells[row * cols() + col + i] = Cell { ch: glyph(c), fg, bg };
        }
    }
}

impl Layer {
    /// Bellek yetmiyorsa `None`.
    pub fn new() -> Option<Self> {
        Some(Self { px: filled(w() * h(), TRANSPARENT)?, used: false })
    }

    /// Yeni ekran boyunda, sığan çizimi koruyan kopya. Boş katman boş kalır; bellek yetmiyorsa `None`.
    pub fn resized(&self, m: &Mode) -> Option<Self> {
        if self.px.is_empty() {
            return Some(Self::empty());
        }
        let mut px = filled(m.w * m.h, TRANSPARENT)?;
        if self.used {
            let n = m.w.min(w());
            for (to, from) in px.chunks_exact_mut(m.w).zip(self.px.chunks_exact(w())) {
                to[..n].copy_from_slice(&from[..n]);
            }
        }
        Some(Self { px, used: self.used })
    }

    pub const fn empty() -> Self {
        Self { px: Vec::new(), used: false }
    }

    pub fn clear(&mut self) {
        if core::mem::take(&mut self.used) {
            self.px.fill(TRANSPARENT);
        }
    }

    pub fn plot(&mut self, x: i64, y: i64, c: u8) {
        if (0..w() as i64).contains(&x) && (0..h() as i64).contains(&y) {
            self.used = true;
            self.px[y as usize * w() + x as usize] = c;
        }
    }

    pub fn rect(&mut self, x: i64, y: i64, w: i64, h: i64, c: u8) {
        let (sw, sh) = (self::w(), self::h());
        let cl = |v: i64, m: usize| v.clamp(0, m as i64) as usize;
        let (x0, x1) = (cl(x, sw), cl(x.saturating_add(w), sw));
        if x0 < x1 {
            self.used = true;
            for r in cl(y, sh)..cl(y.saturating_add(h), sh) {
                self.px[r * sw + x0..r * sw + x1].fill(c);
            }
        }
    }

    pub fn line(&mut self, x0: i64, y0: i64, x1: i64, y1: i64, c: u8) {
        // Aşırı uzak uçlar döngüyü kilitlemesin.
        let cl = |v: i64| v.clamp(-10_000, 10_000);
        let (mut x, mut y, x1, y1) = (cl(x0), cl(y0), cl(x1), cl(y1));
        let (dx, dy) = ((x1 - x).abs(), -(y1 - y).abs());
        let (sx, sy) = ((x1 - x).signum(), (y1 - y).signum());
        let mut e = dx + dy;
        loop {
            self.plot(x, y, c);
            if x == x1 && y == y1 {
                return;
            }
            let e2 = 2 * e;
            if e2 >= dy {
                e += dy;
                x += sx;
            }
            if e2 <= dx {
                e += dx;
                y += sy;
            }
        }
    }

    pub fn circle(&mut self, cx: i64, cy: i64, r: i64, c: u8) {
        let (cx, cy) = (cx.clamp(-10_000, 10_000), cy.clamp(-10_000, 10_000));
        let (mut x, mut y) = (r.clamp(0, 10_000), 0);
        let mut e = 1 - x;
        while x >= y {
            for (a, b) in [(x, y), (y, x)] {
                for (sx, sy) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    self.plot(cx + a * sx, cy + b * sy, c);
                }
            }
            y += 1;
            if e < 0 {
                e += 2 * y + 1;
            } else {
                x -= 1;
                e += 2 * (y - x) + 1;
            }
        }
    }

    /// İki kat büyük tek harf.
    pub fn harf2(&mut self, x: i64, y: i64, ch: char, c: u8) {
        let g = glyph(ch) as usize * 8;
        for r in 0..8 {
            for b in (0..8).filter(|b| FONT[g + r] >> b & 1 != 0) {
                self.rect(x + b * 2, y + r as i64 * 2, 2, 2, c);
            }
        }
    }

    pub fn print(&mut self, x: i64, y: i64, s: &str, c: u8) {
        for (i, ch) in s.chars().enumerate().take(w() / 8 + 1) {
            let g = glyph(ch) as usize * 8;
            for r in 0..8 {
                for b in 0..8 {
                    if FONT[g + r] >> b & 1 != 0 {
                        let px = x.saturating_add(i as i64 * 8 + b);
                        self.plot(px, y.saturating_add(r as i64), c);
                    }
                }
            }
        }
    }

    /// Sprite çizer; 0-15 renk, 255 (ve >=16) saydam. flags: bit 0 yatay, bit 1 dikey ayna.
    pub fn sprite(&mut self, x: i64, y: i64, w: usize, h: usize, pixels: &[u8], flags: i64) {
        let (sw, sh) = (self::w(), self::h());
        if w == 0 || h == 0 || pixels.len() < w.saturating_mul(h) {
            return;
        }
        let x0 = x.max(0);
        let x1 = x.saturating_add(w as i64).min(sw as i64);
        let y0 = y.max(0);
        let y1 = y.saturating_add(h as i64).min(sh as i64);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let flip_x = flags & 1 != 0;
        self.used = true;
        let flip_y = flags & 2 != 0;
        let ox0 = (x0 - x) as usize;
        let dx0 = x0 as usize;
        let count = (x1 - x0) as usize;
        for dy in y0..y1 {
            let oy = (dy - y) as usize;
            let sy = if flip_y { h - 1 - oy } else { oy };
            let src = &pixels[sy * w..(sy + 1) * w];
            let dst = &mut self.px[dy as usize * sw + dx0..][..count];
            if flip_x {
                for (i, out) in dst.iter_mut().enumerate() {
                    let c = src[w - 1 - (ox0 + i)];
                    if c < COLORS {
                        *out = c;
                    }
                }
            } else {
                for (out, &c) in dst.iter_mut().zip(&src[ox0..ox0 + count]) {
                    if c < COLORS {
                        *out = c;
                    }
                }
            }
        }
    }

    /// Çizim katmanında aynı renkli bitişik alanı özyinelemesiz doldurur.
    pub fn fill(&mut self, x: i64, y: i64, c: u8) {
        let (sw, sh) = (self::w(), self::h());
        if !(0..sw as i64).contains(&x) || !(0..sh as i64).contains(&y) {
            return;
        }
        let (x, y) = (x as usize, y as usize);
        let target = self.px[y * sw + x];
        if target == c {
            return;
        }
        self.used = true;
        let fill_span = |dc: &mut [u8], sx: usize, sy: usize| -> (usize, usize) {
            let row = sy * sw;
            let mut lx = sx;
            while lx > 0 && dc[row + lx - 1] == target {
                lx -= 1;
            }
            let mut rx = sx;
            while rx + 1 < sw && dc[row + rx + 1] == target {
                rx += 1;
            }
            dc[row + lx..=row + rx].fill(c);
            (lx, rx)
        };
        // Her şerit yığına girmeden boyandığı için en çok ~W*H/4 şerit birikebilir.
        let (lx, rx) = fill_span(&mut self.px, x, y);
        let mut stack = Vec::with_capacity(256);
        stack.push((y as u16, lx as u16, rx as u16));
        while let Some((sy, lx, rx)) = stack.pop() {
            let (sy, lx, rx) = (sy as usize, lx as usize, rx as usize);
            let mut scan = |ny: usize| {
                let row = ny * sw;
                let mut px = lx;
                while px <= rx {
                    if self.px[row + px] == target {
                        let (nlx, nrx) = fill_span(&mut self.px, px, ny);
                        stack.push((ny as u16, nlx as u16, nrx as u16));
                        px = nrx + 1;
                    } else {
                        px += 1;
                    }
                }
            };
            if sy > 0 {
                scan(sy - 1);
            }
            if sy + 1 < sh {
                scan(sy + 1);
            }
        }
    }

    /// Çizim katmanını kaydırır; açılan alan saydam olur.
    pub fn scroll(&mut self, dx: i64, dy: i64) {
        let (sw, sh) = (self::w(), self::h());
        if dx == 0 && dy == 0 {
            return;
        }
        if dx <= -(sw as i64) || dx >= sw as i64 || dy <= -(sh as i64) || dy >= sh as i64 {
            self.clear();
            return;
        }
        let shift_row = |dc: &mut [u8], src_y: usize, dst_y: usize| {
            let (sr, dr) = (src_y * sw, dst_y * sw);
            if dx >= 0 {
                let ux = dx as usize;
                dc.copy_within(sr..sr + sw - ux, dr + ux);
                dc[dr..dr + ux].fill(TRANSPARENT);
            } else {
                let ux = (-dx) as usize;
                dc.copy_within(sr + ux..sr + sw, dr);
                dc[dr + sw - ux..dr + sw].fill(TRANSPARENT);
            }
        };
        if dy >= 0 {
            let uy = dy as usize;
            for dst_y in (uy..sh).rev() {
                shift_row(&mut self.px, dst_y - uy, dst_y);
            }
            self.px[..uy * sw].fill(TRANSPARENT);
        } else {
            let uy = (-dy) as usize;
            for dst_y in 0..sh - uy {
                shift_row(&mut self.px, dst_y + uy, dst_y);
            }
            self.px[(sh - uy) * sw..].fill(TRANSPARENT);
        }
    }

    /// Çizim katmanındaki piksel rengini döndürür; saydam veya ekran dışıysa -1.
    pub fn peek(&self, x: i64, y: i64) -> i64 {
        if (0..w() as i64).contains(&x) && (0..h() as i64).contains(&y) {
            let c = self.px[y as usize * w() + x as usize];
            if c != TRANSPARENT {
                return c as i64;
            }
        }
        -1
    }
}

impl Gfx {
    /// Ekranda duran kare: `w() * h()` renk numarası.
    pub fn kare(&self) -> &[u8] {
        &self.shown
    }

    /// Katmanları birleştirir, yalnız değişen hücre ve pikselleri ekrana yazar.
    pub fn present(&mut self, blink: bool, layers: &[Placed]) {
        let (w, h) = (w(), h());
        let (cols, rows) = (w / 8, h / 8);
        for cy in 0..rows {
            let base = cy * cols;
            for cx in 0..cols {
                let i = base + cx;
                let mut c = self.cells[i];
                if blink && self.cursor == Some((cx, cy)) {
                    (c.fg, c.bg) = (c.bg | (c.fg & UNDERLINE), c.fg & !UNDERLINE);
                }
                if self.prev_cells[i] != Some(c) {
                    self.prev_cells[i] = Some(c);
                    let ul = c.fg & UNDERLINE != 0;
                    let fg = readable(c.fg & !UNDERLINE, c.bg);
                    let g = &FONT[c.ch as usize * 8..][..8];
                    for r in 0..8 {
                        let bits = if r == 7 && ul { 0xFF } else { g[r] };
                        let at = (cy * 8 + r) * w + cx * 8;
                        for (b, px) in self.text_fb[at..at + 8].iter_mut().enumerate() {
                            *px = if bits >> b & 1 != 0 { fg } else { c.bg };
                        }
                    }
                }
            }
        }
        const ALL_TR: u64 = u64::from_ne_bytes([TRANSPARENT; 8]);
        const ONES: u64 = 0x0101_0101_0101_0101;
        const HIGHS: u64 = 0x8080_8080_8080_8080;

        let mouse = kbd::MOUSE_SEEN.load(Relaxed).then(|| {
            (kbd::MOUSE_X.load(Relaxed) as usize, kbd::MOUSE_Y.load(Relaxed) as usize)
        });
        // Alandaki noktanın ekrandaki yeri; yarım katlarda noktalar sırayla geniş ve dar düşer.
        let zoom = self.zoom;
        let phys = |i: usize| i * zoom / 2;
        let (ox, oy) = ((self.fb.w - phys(w)) / 2, (self.fb.h - phys(h)) / 2);
        let mut row = core::mem::take(&mut self.row);

        // Hücre satırındaki şeritler: (ilk hücre, son hücre + 1, katman).
        let mut spans: Vec<(usize, usize, Option<&Placed>)> = Vec::with_capacity(cols);

        for y in 0..h {
            if y % 8 == 0 {
                spans.clear();
                let line = &self.owner[y / 8 * cols..][..cols];
                let mut c = 0;
                for run in line.chunk_by(|a, b| a == b) {
                    spans.push((c, c + run.len(), layers.get(run[0] as usize)));
                    c += run.len();
                }
            }
            let row_off = y * w;
            let txt_row = &self.text_fb[row_off..row_off + w];
            let old = &mut self.shown[row_off..row_off + w];
            let on_mouse = mouse.is_some_and(|(_, my)| y >= my && y < my + POINTER.len());
            let mut diff = 0;
            for &(from, to, layer) in &spans {
                let txt = txt_row[from * 8..to * 8].as_chunks::<8>().0;
                let out = row[from * 8..to * 8].as_chunks_mut::<8>().0;
                let was = old[from * 8..to * 8].as_chunks::<8>().0;
                let Some(l) = layer else {
                    for ((out, t), o) in out.iter_mut().zip(txt).zip(was) {
                        *out = *t;
                        diff |= u64::from_ne_bytes(*t) ^ u64::from_ne_bytes(*o);
                    }
                    continue;
                };
                let at = (y - l.row * 8) * w + (from - l.col) * 8;
                let px = l.px[at..at + (to - from) * 8].as_chunks::<8>().0;
                for (((out, d), t), o) in out.iter_mut().zip(px).zip(txt).zip(was) {
                    let v = u64::from_ne_bytes(*d);
                    let inv = !v;
                    *out = if v == ALL_TR {
                        *t
                    } else if inv.wrapping_sub(ONES) & !inv & HIGHS == 0 {
                        *d
                    } else {
                        core::array::from_fn(|k| if d[k] != TRANSPARENT { d[k] } else { t[k] })
                    };
                    diff |= u64::from_ne_bytes(*out) ^ u64::from_ne_bytes(*o);
                }
            }
            let dirty = on_mouse || diff != 0;
            if !dirty {
                continue;
            }
            if let Some((mx, my)) = mouse
                && y >= my
                && y < my + POINTER.len()
            {
                for (dx, &p) in POINTER[y - my].iter().enumerate() {
                    if p != b' ' && mx + dx < w {
                        row[mx + dx] = POINTER_AT as u8 + (p - b'a');
                    }
                }
            }
            let mut x = 0;
            while x < w {
                while x + 8 <= w && row[x..x + 8] == old[x..x + 8] {
                    x += 8;
                }
                while x < w && row[x] == old[x] {
                    x += 1;
                }
                if x >= w {
                    break;
                }
                let a = x;
                let mut b = x + 1;
                let mut same = 0;
                x += 1;
                while x < w && same < 16 {
                    if row[x] != old[x] {
                        b = x + 1;
                        same = 0;
                    } else {
                        same += 1;
                    }
                    x += 1;
                }
                old[a..b].copy_from_slice(&row[a..b]);
                let n = b - a;
                let len = phys(b) - phys(a);
                match zoom {
                    2 => {
                        for (dst, &px) in self.line[..n].iter_mut().zip(&row[a..b]) {
                            *dst = self.pal[px as usize];
                        }
                    }
                    4 => {
                        for (pair, &px) in self.line[..n * 2].chunks_exact_mut(2).zip(&row[a..b]) {
                            let c = self.pal[px as usize];
                            pair[0] = c;
                            pair[1] = c;
                        }
                    }
                    _ => {
                        for (i, &px) in (a..b).zip(&row[a..b]) {
                            self.line[phys(i) - phys(a)..phys(i + 1) - phys(a)].fill(self.pal[px as usize]);
                        }
                    }
                }
                for k in phys(y)..phys(y + 1) {
                    unsafe {
                        let dst = self.fb.base.add((oy + k) * self.fb.stride + ox + phys(a));
                        core::ptr::copy_nonoverlapping(self.line.as_ptr(), dst, len);
                    }
                }
            }
        }
        self.row = row;
        // Birleştirilen yazmalar işlemcide beklemesin.
        unsafe { core::arch::x86_64::_mm_sfence() };
    }
}
