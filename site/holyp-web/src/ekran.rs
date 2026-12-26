//! 640x480 çizim alanı. Çizgi, kutu, çember ve yazı `kernel/src/gfx.rs` ile aynı pikselleri boyar.
use std::cell::RefCell;

pub const EN: usize = 640;
pub const BOY: usize = 480;
pub const SAYDAM: u8 = 0xFF;

static FONT: &[u8; 2048] = include_bytes!(concat!(env!("OUT_DIR"), "/font.bin"));

pub struct Ekran {
    pub px: Vec<u8>,
}

thread_local! {
    pub static EKRAN: RefCell<Ekran> = RefCell::new(Ekran { px: vec![SAYDAM; EN * BOY] });
}

/// `gfx::glyph` ile aynı sıra (CP437, Türkçe harflerle).
fn harf(c: char) -> usize {
    const UST: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒıİşŞğĞªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■";
    match c {
        ' '..='~' => c as usize,
        _ => UST.chars().position(|h| h == c).map_or(b'?' as usize, |i| 0x80 + i),
    }
}

impl Ekran {
    pub fn sil(&mut self) {
        self.px.fill(SAYDAM);
    }

    pub fn nokta(&mut self, x: i64, y: i64, c: u8) {
        if (0..EN as i64).contains(&x) && (0..BOY as i64).contains(&y) {
            self.px[y as usize * EN + x as usize] = c;
        }
    }

    pub fn kutu(&mut self, x: i64, y: i64, w: i64, h: i64, c: u8) {
        let sinir = |v: i64, m: usize| v.clamp(0, m as i64) as usize;
        let (x0, x1) = (sinir(x, EN), sinir(x.saturating_add(w), EN));
        if x0 < x1 {
            for r in sinir(y, BOY)..sinir(y.saturating_add(h), BOY) {
                self.px[r * EN + x0..r * EN + x1].fill(c);
            }
        }
    }

    pub fn cizgi(&mut self, x0: i64, y0: i64, x1: i64, y1: i64, c: u8) {
        let s = |v: i64| v.clamp(-10_000, 10_000);
        let (mut x, mut y, x1, y1) = (s(x0), s(y0), s(x1), s(y1));
        let (dx, dy) = ((x1 - x).abs(), -(y1 - y).abs());
        let (sx, sy) = ((x1 - x).signum(), (y1 - y).signum());
        let mut e = dx + dy;
        loop {
            self.nokta(x, y, c);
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

    pub fn cember(&mut self, cx: i64, cy: i64, r: i64, c: u8) {
        let (cx, cy) = (cx.clamp(-10_000, 10_000), cy.clamp(-10_000, 10_000));
        let (mut x, mut y) = (r.clamp(0, 10_000), 0);
        let mut e = 1 - x;
        while x >= y {
            for (a, b) in [(x, y), (y, x)] {
                for (sx, sy) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    self.nokta(cx + a * sx, cy + b * sy, c);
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

    pub fn yazi(&mut self, x: i64, y: i64, s: &str, c: u8) {
        for (i, ch) in s.chars().enumerate().take(EN / 8 + 1) {
            let g = harf(ch) * 8;
            for r in 0..8 {
                for b in 0..8 {
                    if FONT[g + r] >> b & 1 != 0 {
                        self.nokta(x.saturating_add(i as i64 * 8 + b), y.saturating_add(r as i64), c);
                    }
                }
            }
        }
    }
}
