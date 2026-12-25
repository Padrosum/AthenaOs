//! Uçbirim penceresi: kaydırmalı metin, satır düzenleyici, durum çubuğu.
use crate::gfx::{self, COLS, Cell, ROWS, glyph};
use crate::global::Global;
use crate::{arch, heap, kbd};
use alloc::collections::VecDeque;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

const CW: usize = COLS - 2;
const CH: usize = ROWS - 3;
const KEEP: usize = 1000;
const BLUE: u8 = 1;
const WHITE: u8 = 15;

pub struct Con {
    lines: VecDeque<[Cell; CW]>,
    /// Baştan atılan satır sayısı; satır numaraları mutlaktır.
    dropped: usize,
    row: usize,
    col: usize,
    fg: u8,
    bg: u8,
    /// Geçmişe bakarken alttan kaç satır yukarıdayız.
    scroll: usize,
    history: Vec<String>,
}

const BLANK: Cell = Cell { ch: b' ', fg: BLUE, bg: WHITE };

static CON: Global<Option<Con>> = Global::new(None);
/// Program `GrFlip` kullanıyorsa kare zamanını o belirler.
static MANUAL: AtomicBool = AtomicBool::new(false);
static LAST_DRAW: AtomicU64 = AtomicU64::new(0);

pub fn init() {
    *CON.get() = Some(Con {
        lines: VecDeque::from([[BLANK; CW]]),
        dropped: 0,
        row: 0,
        col: 0,
        fg: BLUE,
        bg: WHITE,
        scroll: 0,
        history: Vec::new(),
    });
}

fn con() -> &'static mut Con {
    CON.get().as_mut().expect("konsol hazır değil")
}

impl Con {
    fn newline(&mut self) {
        self.col = 0;
        self.row += 1;
        if self.row - self.dropped == self.lines.len() {
            self.lines.push_back([BLANK; CW]);
            if self.lines.len() > KEEP {
                self.lines.pop_front();
                self.dropped += 1;
            }
        }
    }

    fn put(&mut self, c: char) {
        match c {
            '\n' => self.newline(),
            '\r' => self.col = 0,
            '\t' => {
                for _ in 0..8 - self.col % 8 {
                    self.put(' ');
                }
            }
            '\x08' => self.col = self.col.saturating_sub(1),
            c if c < ' ' => {}
            c => {
                if self.col == CW {
                    self.newline();
                }
                let cell = Cell { ch: glyph(c), fg: self.fg, bg: self.bg };
                self.lines[self.row - self.dropped][self.col] = cell;
                self.col += 1;
            }
        }
    }

    /// `at`ten sonrasını siler ve imleci oraya alır.
    fn rewind(&mut self, at: (usize, usize)) {
        let (r, c) = if at.0 < self.dropped { (self.dropped, 0) } else { at };
        self.lines.truncate(r - self.dropped + 1);
        self.lines[r - self.dropped][c..].fill(BLANK);
        (self.row, self.col) = (r, c);
    }
}

pub fn clear() {
    let c = con();
    c.lines.clear();
    c.lines.push_back([BLANK; CW]);
    (c.dropped, c.row, c.col, c.scroll) = (0, 0, 0, 0);
    gfx::get().dc.fill(gfx::TRANSPARENT);
}

pub fn set_color(fg: u8, bg: u8) {
    (con().fg, con().bg) = (fg, bg);
}
pub fn reset_color() {
    set_color(BLUE, WHITE);
}

/// Olduğu gibi yazar.
pub fn print_raw(s: &str) {
    arch::serial(s);
    let c = con();
    c.scroll = 0;
    s.chars().for_each(|ch| c.put(ch));
}

/// DolDoc'un renk kodlarını tanır: `$FG,4$`, `$BG,14$`, sayısız hali varsayılana
/// döner, `$$` tek `$` yazar. Tanınmayan kod metin olarak kalır.
pub fn print(s: &str) {
    let mut rest = s;
    while let Some(i) = rest.find('$') {
        print_raw(&rest[..i]);
        rest = &rest[i + 1..];
        let code = rest.find('$').map(|e| (&rest[..e], &rest[e + 1..]));
        let Some((code, after)) = code else {
            print_raw("$");
            continue;
        };
        let (name, arg) = code.split_once(',').unwrap_or((code, ""));
        let n = arg.trim().parse::<u8>().ok().filter(|n| *n < 16);
        let c = con();
        match name {
            "" if arg.is_empty() => print_raw("$"),
            "FG" if n.is_some() || arg.is_empty() => c.fg = n.unwrap_or(BLUE),
            "BG" if n.is_some() || arg.is_empty() => c.bg = n.unwrap_or(WHITE),
            _ => {
                print_raw("$");
                continue;
            }
        }
        rest = after;
    }
    print_raw(rest);
}

pub fn fresh_line() {
    if con().col != 0 {
        print_raw("\n");
    }
}

fn status() -> String {
    const DAYS: [&str; 7] = ["Per", "Cum", "Cmt", "Paz", "Pzt", "Sal", "Çar"];
    let s = arch::unix_ms() / 1000;
    let (y, m, d) = arch::civil(s / 86400);
    let t = s % 86400;
    let kb = if kbd::LAYOUT_US.load(Relaxed) { "US" } else { "TR" };
    format!(
        " {} {d:02}.{m:02}.{y} {:02}:{:02}:{:02}  Bellek {}/{} MB  Klavye {kb}",
        DAYS[(s / 86400 % 7) as usize],
        t / 3600,
        t / 60 % 60,
        t % 60,
        heap::HEAP.used() >> 20,
        heap::HEAP.total() >> 20,
    )
}

pub fn draw() {
    LAST_DRAW.store(arch::ticks(), Relaxed);
    let (c, g) = (con(), gfx::get());
    g.text(0, 0, &format!("{:<COLS$}", status()), WHITE, BLUE);
    g.text(COLS - 11, 0, "RustTemple ", 14, BLUE);
    let bar: String = core::iter::repeat_n('═', CW).collect();
    g.text(0, 1, &format!("╔{bar}╗"), BLUE, WHITE);
    g.text(0, ROWS - 1, &format!("╚{bar}╝"), BLUE, WHITE);
    let title = if c.scroll > 0 { format!(" Uçbirim (-{}) ", c.scroll) } else { " Uçbirim ".into() };
    g.text(3, 1, &title, WHITE, BLUE);
    let first = (c.lines.len()).saturating_sub(CH + c.scroll);
    for y in 0..CH {
        let at = (y + 2) * COLS;
        let side = Cell { ch: glyph('║'), fg: BLUE, bg: WHITE };
        g.cells[at] = side;
        g.cells[at + COLS - 1] = side;
        let row = c.lines.get(first + y).unwrap_or(&[BLANK; CW]);
        g.cells[at + 1..][..CW].copy_from_slice(row);
    }
    let cy = c.row - c.dropped;
    g.cursor = (cy >= first && cy < first + CH && c.scroll == 0)
        .then(|| (c.col.min(CW - 1) + 1, cy - first + 2));
    g.present(arch::ticks() / 400 % 2 == 0);
}

/// Program çalışırken sık çağrılır; ekranı en çok ~60 Hz yeniler.
pub fn tick() {
    if !MANUAL.load(Relaxed) && arch::ticks() - LAST_DRAW.load(Relaxed) >= 16 {
        draw();
    }
}

pub fn flip() {
    MANUAL.store(true, Relaxed);
    draw();
}
pub fn auto_draw() {
    MANUAL.store(false, Relaxed);
}

/// Tuş bekler; Ctrl+Alt+C gelirse `None`.
pub fn wait_key() -> Option<u32> {
    draw();
    loop {
        if kbd::break_pending() {
            return None;
        }
        if let Some(k) = kbd::pop() {
            return Some(k);
        }
        arch::idle();
        tick();
    }
}

/// Satır düzenleyici. Sonuç satır sonu içermez; Ctrl+Alt+C `None` döndürür.
pub fn read_line(use_history: bool) -> Option<String> {
    let anchor = (con().row, con().col);
    let mut buf: Vec<char> = Vec::new();
    let mut pos = 0;
    let mut hist = con().history.len();
    let mut at = anchor;
    loop {
        let c = con();
        // Metni baştan yaz; imlecin düştüğü yeri yolda yakala.
        c.rewind(anchor);
        for (i, ch) in buf.iter().enumerate() {
            if i == pos {
                at = (c.row, c.col);
            }
            c.put(*ch);
        }
        let end = (c.row, c.col);
        if pos < buf.len() {
            (c.row, c.col) = at;
        }
        let k = wait_key();
        (c.row, c.col) = end;
        let k = match k {
            Some(k) => k,
            None => {
                kbd::take_break();
                print_raw("^C\n");
                return None;
            }
        };
        let code = k & 0x1F_FFFF;
        let page = CH - 2;
        match code {
            kbd::PGUP => {
                c.scroll = (c.scroll + page).min(c.lines.len().saturating_sub(CH));
                continue;
            }
            kbd::PGDN => {
                c.scroll = c.scroll.saturating_sub(page);
                continue;
            }
            _ => c.scroll = 0,
        }
        match code {
            0x0A => {
                let s: String = buf.into_iter().collect();
                arch::serial(&s);
                print_raw("\n");
                if use_history && !s.trim().is_empty() && c.history.last() != Some(&s) {
                    c.history.push(s.clone());
                }
                return Some(s);
            }
            0x08 if pos > 0 => {
                pos -= 1;
                buf.remove(pos);
            }
            0x1B => {
                buf.clear();
                pos = 0;
            }
            kbd::DEL if pos < buf.len() => {
                buf.remove(pos);
            }
            kbd::LEFT => pos = pos.saturating_sub(1),
            kbd::RIGHT => pos = (pos + 1).min(buf.len()),
            kbd::HOME => pos = 0,
            kbd::END => pos = buf.len(),
            kbd::UP | kbd::DOWN if use_history => {
                hist = if code == kbd::UP {
                    hist.saturating_sub(1)
                } else {
                    (hist + 1).min(c.history.len())
                };
                buf = c.history.get(hist).map(|s| s.chars().collect()).unwrap_or_default();
                pos = buf.len();
            }
            _ => {
                let ch = if code == 9 { Some(' ') } else { char::from_u32(code) };
                if let Some(ch) = ch.filter(|c| *c >= ' ' && k & (kbd::CTRL | kbd::ALT) == 0)
                    && code < kbd::SPECIAL
                    && buf.len() < 2000
                {
                    buf.insert(pos, ch);
                    pos += 1;
                }
            }
        }
    }
}
