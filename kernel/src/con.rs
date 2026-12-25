//! Pencerenin metni: kaydırma, satır düzenleyici, renk kodları.
//!
//! Satırlar sarılmadan saklanır, pencerenin enine çizerken sarılır; boyut değişince metin
//! kaybolmaz. Buradaki işlevler çalışan görevin penceresine ([`pencere::cur`]) yazar.
use crate::gfx::{COLS, Cell, glyph};
use crate::pencere::{self, View};
use crate::{arch, gorev, kbd};
use alloc::collections::VecDeque;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

const KEEP: usize = 1000;
/// Saklanan toplam hücre ve tek satırın sınırı: satır sonu yazmayan program belleği doldurmasın.
const KEEP_CELLS: usize = KEEP * 78;
const LONG: usize = 4096;

pub struct Con {
    /// Hiç boş kalmaz; imleç hep içinde bir yerdedir.
    lines: VecDeque<Vec<Cell>>,
    cells: usize,
    /// Baştan atılan satır sayısı; satır numaraları mutlaktır.
    dropped: usize,
    row: usize,
    col: usize,
    fg: u8,
    bg: u8,
    /// Tema: varsayılan yazı ve zemin rengi.
    pub theme: (u8, u8),
    /// Geçmişe bakarken alttan kaç satır yukarıdayız.
    pub scroll: usize,
    history: Vec<String>,
    /// Pencerenin içi, hücre.
    pub w: usize,
    pub h: usize,
    /// `print` susar; `Adam.HC` yeniden yüklenirken karşılama yazısı çıkmasın diye.
    pub muted: bool,
}

fn blank((fg, bg): (u8, u8)) -> Cell {
    Cell { ch: b' ', fg, bg }
}

fn con() -> &'static mut Con {
    &mut pencere::cur().con
}

impl Con {
    pub fn new(theme: (u8, u8)) -> Self {
        Self {
            lines: VecDeque::from([Vec::new()]),
            cells: 0,
            dropped: 0,
            row: 0,
            col: 0,
            fg: theme.0,
            bg: theme.1,
            theme,
            scroll: 0,
            history: Vec::new(),
            w: 78,
            h: 57,
            muted: false,
        }
    }

    fn newline(&mut self) {
        self.col = 0;
        self.row += 1;
        if self.row - self.dropped == self.lines.len() {
            self.lines.push_back(Vec::new());
            while self.lines.len() > KEEP || self.lines.len() > 1 && self.cells > KEEP_CELLS {
                self.cells -= self.lines.pop_front().map_or(0, |l| l.len());
                self.dropped += 1;
            }
        }
    }

    fn put(&mut self, c: char) {
        match c {
            '\n' => self.newline(),
            '\r' => self.col -= self.col % self.w,
            '\t' => {
                for _ in 0..8 - self.col % self.w % 8 {
                    self.put(' ');
                }
            }
            '\x08' => self.col = self.col.saturating_sub(1),
            c if c < ' ' => {}
            c => {
                if self.col >= LONG && self.col % self.w == 0 {
                    self.newline();
                }
                let cell = Cell { ch: glyph(c), fg: self.fg, bg: self.bg };
                let line = &mut self.lines[self.row - self.dropped];
                match line.get_mut(self.col) {
                    Some(old) => *old = cell,
                    None => {
                        line.push(cell);
                        self.cells += 1;
                    }
                }
                self.col += 1;
            }
        }
    }

    /// `at`ten sonrasını siler ve imleci oraya alır.
    fn rewind(&mut self, at: (usize, usize)) {
        let (r, c) = if at.0 < self.dropped { (self.dropped, 0) } else { at };
        self.lines.truncate(r - self.dropped + 1);
        self.lines[r - self.dropped].truncate(c);
        self.cells = self.lines.iter().map(Vec::len).sum();
        (self.row, self.col) = (r, c);
    }

    /// Satırın ekranda kapladığı satır sayısı.
    fn height(&self, line: &[Cell]) -> usize {
        line.len().div_ceil(self.w).max(1)
    }

    /// Görünen metni `v`nin sol üstüne çizer.
    pub fn render(&self, v: &mut View) {
        // Alttan yukarı: ekranı dolduran ilk satır ve onun atlanan sarımları.
        let (mut i, mut rows) = (self.lines.len(), 0);
        while i > 0 && rows < self.h + self.scroll {
            i -= 1;
            rows += self.height(&self.lines[i]);
        }
        let mut skip = rows.saturating_sub(self.h + self.scroll);
        let cy = self.row - self.dropped;
        v.cursor = None;
        let mut y = 0;
        while y < self.h {
            let line = self.lines.get(i).map_or(&[][..], |l| l);
            if i == cy && self.scroll == 0 {
                // Dolu satırın sonundaki imleç son hücrede görünür.
                let edge = self.col > 0 && self.col == line.len() && self.col % self.w == 0;
                let c = self.col - edge as usize;
                if c / self.w >= skip && y + c / self.w - skip < self.h {
                    v.cursor = Some((c % self.w, y + c / self.w - skip));
                }
            }
            for part in skip..self.height(line) {
                if y == self.h {
                    break;
                }
                let part = &line[part * self.w..line.len().min((part + 1) * self.w)];
                let out = &mut v.cells[y * COLS..][..self.w];
                out[..part.len()].copy_from_slice(part);
                out[part.len()..].fill(blank(self.theme));
                y += 1;
            }
            (i, skip) = (i + 1, 0);
        }
    }
}

pub fn clear() {
    let w = pencere::cur();
    let c = &mut w.con;
    c.lines.clear();
    c.lines.push_back(Vec::new());
    (c.cells, c.dropped, c.row, c.col, c.scroll) = (0, 0, 0, 0, 0);
    w.layer.clear();
}

/// Koyu temada koyu renkler okunmaz, parlak eşleri kullanılır.
pub fn set_fg(fg: u8) {
    let c = con();
    let dark = c.bg < 7 || c.bg == 8;
    c.fg = if dark { fg | 8 } else { fg };
}
pub fn reset_color() {
    let c = con();
    (c.fg, c.bg) = c.theme;
}

/// Varsayılan renkleri değiştirir; ekrandaki varsayılan renkli yazılar da döner.
pub fn set_theme(fg: u8, bg: u8) {
    let c = con();
    let old = core::mem::replace(&mut c.theme, (fg, bg));
    for cell in c.lines.iter_mut().flatten() {
        if cell.fg == old.0 {
            cell.fg = fg;
        }
        if cell.bg == old.1 {
            cell.bg = bg;
        }
    }
    reset_color();
}

pub fn print_history() {
    for (i, l) in con().history.iter().enumerate() {
        print_raw(&format!("{:4}  {l}\n", i + 1));
    }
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
    if con().muted {
        return;
    }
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
            "FG" if arg.is_empty() => c.fg = c.theme.0,
            "FG" if n.is_some() => set_fg(n.unwrap_or(0)),
            "BG" if n.is_some() || arg.is_empty() => c.bg = n.unwrap_or(c.theme.1),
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

/// "Cum 25.12.2026 19:05:12"
pub fn clock() -> String {
    const DAYS: [&str; 7] = ["Per", "Cum", "Cmt", "Paz", "Pzt", "Sal", "Çar"];
    let s = arch::unix_ms() / 1000;
    let (y, m, d) = arch::civil(s / 86400);
    let t = s % 86400;
    format!(
        "{} {d:02}.{m:02}.{y} {:02}:{:02}:{:02}",
        DAYS[(s / 86400 % 7) as usize],
        t / 3600,
        t / 60 % 60,
        t % 60,
    )
}

/// Tuş bekler; Ctrl+Alt+C gelirse ya da pencere kapanıyorsa `None`.
pub fn wait_key() -> Option<u32> {
    pencere::cur().snapshot();
    loop {
        let w = pencere::cur();
        if w.break_pending() {
            return None;
        }
        if let Some(k) = w.keys.pop_front() {
            return Some(k);
        }
        gorev::sleep_until(u64::MAX);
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
        let c = con();
        (c.row, c.col) = end;
        let k = match k {
            Some(k) => k,
            None => {
                pencere::cur().take_break();
                print_raw("^C\n");
                return None;
            }
        };
        let code = k & 0x1F_FFFF;
        let page = c.h.saturating_sub(2).max(1);
        match code {
            kbd::PGUP => {
                let rows: usize = c.lines.iter().map(|l| c.height(l)).sum();
                c.scroll = (c.scroll + page).min(rows.saturating_sub(c.h));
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
                let hist = &mut con().history;
                if use_history && !s.trim().is_empty() && hist.last() != Some(&s) {
                    hist.push(s.clone());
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
