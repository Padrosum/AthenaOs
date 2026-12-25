//! 640x480, 16 renk. Metin katmanı ile çizim katmanı birleştirilip ekrana basılır.
use crate::global::Global;
use crate::kbd;
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::Ordering::Relaxed;

pub const W: usize = 640;
pub const H: usize = 480;
pub const COLS: usize = W / 8;
pub const ROWS: usize = H / 8;
pub const TRANSPARENT: u8 = 0xFF;

static FONT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/font.bin"));

// TempleOS'un 16 rengi (0xRRGGBB).
const PALETTE: [u32; 16] = [
    0x000000, 0x0000AA, 0x00AA00, 0x00AAAA, 0xAA0000, 0xAA00AA, 0xAA5500, 0xAAAAAA,
    0x555555, 0x5555FF, 0x55FF55, 0x55FFFF, 0xFF5555, 0xFF55FF, 0xFFFF55, 0xFFFFFF,
];

/// UEFI'nin verdiği doğrusal çerçeve arabelleği.
#[derive(Clone, Copy)]
pub struct Fb {
    pub base: *mut u32,
    pub w: usize,
    pub h: usize,
    pub stride: usize,
    /// Kırmızı düşük baytta mı?
    pub rgb: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Cell {
    pub ch: u8,
    pub fg: u8,
    pub bg: u8,
}

pub struct Gfx {
    fb: Fb,
    pal: [u32; 16],
    scale: usize,
    pub cells: Vec<Cell>,
    /// Programların çizdiği katman; metnin üstünde durur.
    pub dc: Vec<u8>,
    frame: Vec<u8>,
    shown: Vec<u8>,
    line: Vec<u32>,
    /// İmleç hücresi.
    pub cursor: Option<(usize, usize)>,
}

static GFX: Global<Option<Gfx>> = Global::new(None);

pub fn init(fb: Fb) {
    let pal = PALETTE.map(|c| if fb.rgb { c.swap_bytes() >> 8 } else { c });
    let scale = (fb.w / W).min(fb.h / H).max(1);
    for y in 0..fb.h {
        for x in 0..fb.w {
            unsafe { fb.base.add(y * fb.stride + x).write_volatile(0) };
        }
    }
    *GFX.get() = Some(Gfx {
        fb,
        pal,
        scale,
        cells: vec![Cell { ch: b' ', fg: 1, bg: 15 }; COLS * ROWS],
        dc: vec![TRANSPARENT; W * H],
        frame: vec![0; W * H],
        shown: vec![TRANSPARENT; W * H],
        line: vec![0; W * scale],
        cursor: None,
    });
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

// Fare imleci: 1 kenar, 2 dolgu.
const ARROW: [&[u8]; 11] = [
    b"1", b"11", b"121", b"1221", b"12221", b"122221", b"1222221", b"12221111", b"121221",
    b"11 1221", b"    11",
];

impl Gfx {
    pub fn text(&mut self, col: usize, row: usize, s: &str, fg: u8, bg: u8) {
        for (i, c) in s.chars().enumerate().take(COLS.saturating_sub(col)) {
            self.cells[row * COLS + col + i] = Cell { ch: glyph(c), fg, bg };
        }
    }

    pub fn plot(&mut self, x: i64, y: i64, c: u8) {
        if (0..W as i64).contains(&x) && (0..H as i64).contains(&y) {
            self.dc[y as usize * W + x as usize] = c;
        }
    }

    pub fn rect(&mut self, x: i64, y: i64, w: i64, h: i64, c: u8) {
        let cl = |v: i64, m: usize| v.clamp(0, m as i64) as usize;
        let (x0, x1) = (cl(x, W), cl(x.saturating_add(w), W));
        if x0 < x1 {
            for r in cl(y, H)..cl(y.saturating_add(h), H) {
                self.dc[r * W + x0..r * W + x1].fill(c);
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

    pub fn print(&mut self, x: i64, y: i64, s: &str, c: u8) {
        for (i, ch) in s.chars().enumerate().take(W / 8 + 1) {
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

    /// Katmanları birleştirir, yalnız değişen satır parçalarını ekrana yazar.
    pub fn present(&mut self, blink: bool) {
        for (i, cell) in self.cells.iter().enumerate() {
            let (cx, cy) = (i % COLS, i / COLS);
            let mut c = *cell;
            if blink && self.cursor == Some((cx, cy)) {
                (c.fg, c.bg) = (c.bg, c.fg);
            }
            for r in 0..8 {
                let bits = FONT[c.ch as usize * 8 + r];
                let at = (cy * 8 + r) * W + cx * 8;
                for (b, px) in self.frame[at..at + 8].iter_mut().enumerate() {
                    *px = if bits >> b & 1 != 0 { c.fg } else { c.bg };
                }
            }
        }
        for (f, d) in self.frame.iter_mut().zip(&self.dc) {
            if *d != TRANSPARENT {
                *f = *d;
            }
        }
        if kbd::MOUSE_SEEN.load(Relaxed) {
            let mx = kbd::MOUSE_X.load(Relaxed) as usize;
            let my = kbd::MOUSE_Y.load(Relaxed) as usize;
            for (y, row) in ARROW.iter().enumerate() {
                for (x, p) in row.iter().enumerate() {
                    if *p != b' ' && mx + x < W && my + y < H {
                        self.frame[(my + y) * W + mx + x] = if *p == b'1' { 0 } else { 15 };
                    }
                }
            }
        }
        let s = self.scale;
        let (ox, oy) = (self.fb.w.saturating_sub(W * s) / 2, self.fb.h.saturating_sub(H * s) / 2);
        for y in 0..H.min(self.fb.h) {
            let (new, old) = (&self.frame[y * W..][..W], &mut self.shown[y * W..][..W]);
            let Some(a) = new.iter().zip(old.iter()).position(|(n, o)| n != o) else { continue };
            let b = W - new.iter().rev().zip(old.iter().rev()).position(|(n, o)| n != o).unwrap();
            old[a..b].copy_from_slice(&new[a..b]);
            let b = b.min(self.fb.w / s);
            if a >= b {
                continue;
            }
            for x in a..b {
                self.line[(x - a) * s..][..s].fill(self.pal[new[x] as usize & 15]);
            }
            for k in 0..s {
                unsafe {
                    let dst = self.fb.base.add((oy + y * s + k) * self.fb.stride + ox + a * s);
                    core::ptr::copy_nonoverlapping(self.line.as_ptr(), dst, (b - a) * s);
                }
            }
        }
    }
}
