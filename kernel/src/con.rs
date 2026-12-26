//! Pencerenin metni: kaydırma, satır düzenleyici, renk kodları.
//!
//! Satırlar sarılmadan saklanır, pencerenin enine çizerken sarılır; boyut değişince metin
//! kaybolmaz. Buradaki işlevler çalışan görevin penceresine ([`pencere::cur`]) yazar.
use crate::gfx::{COLORS, Cell, UNDERLINE, cols, glyph};
use crate::pencere::{self, View};
use crate::{arch, ed, gorev, kbd};
use alloc::collections::VecDeque;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use metin::{Line, Part};

const KEEP: usize = 1000;
/// Saklanan toplam hücre ve tek satırın sınırı: satır sonu yazmayan program belleği doldurmasın.
const KEEP_CELLS: usize = KEEP * 78;
const LONG: usize = 4096;
/// Tek seferde kabuğa yapıştırılabilecek en çok karakter.
const PASTE_CAP: usize = 65_536;

pub struct Con {
    /// Doluysa yazılanlar ekrana değil buraya gider (Arkheos'un `$(komut)`u).
    pub yakala: Option<String>,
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
    /// Metin seçimi: (çapa, uç), mutlak satır ve mantıksal sütun (ikisi de dahil).
    pub sel: Option<((usize, usize), (usize, usize))>,
    /// Satır düzenleyici şu an girdi bekliyor mu?
    pub reading: bool,
    /// Yapıştırılıp satır düzenleyiciye sırayla verilecek karakterler.
    pub paste: VecDeque<char>,
}

fn blank((fg, bg): (u8, u8)) -> Cell {
    Cell { ch: b' ', fg, bg }
}

/// `gfx::glyph`in tersi: ekrandaki hücre kodundan Unicode karakter.
fn unglyph(b: u8) -> char {
    const HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒıİşŞğĞªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■";
    match b {
        b' '..=b'~' => b as char,
        0x0E => '♪',
        0x80..=0xFF => HIGH.chars().nth((b - 0x80) as usize).unwrap_or(' '),
        _ => ' ',
    }
}

/// Pano parçasını kabuğa yapıştırılacak karakter dizisine çevirir: sekme iki boşluk olur,
/// satır sonu korunur, öteki denetim karakterleri düşer.
pub fn sanitize_paste(part: &[Line], out: &mut VecDeque<char>, cap: usize) {
    for (i, line) in part.iter().enumerate() {
        for &c in &line.text {
            if out.len() >= cap {
                return;
            }
            match c {
                '\t' => {
                    out.push_back(' ');
                    if out.len() < cap {
                        out.push_back(' ');
                    }
                }
                '\n' => out.push_back('\n'),
                c if c.is_control() => {}
                c => out.push_back(c),
            }
        }
        if i + 1 < part.len() && out.len() < cap {
            out.push_back('\n');
        }
    }
}

fn con() -> &'static mut Con {
    &mut pencere::cur().con
}

impl Con {
    pub fn new(theme: (u8, u8)) -> Self {
        Self {
            yakala: None,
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
            sel: None,
            reading: false,
            paste: VecDeque::new(),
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
            if self.sel.is_some_and(|(a, b)| a.0.min(b.0) < self.dropped) {
                self.sel = None;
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
        line.len().div_ceil(self.w.max(1)).max(1)
    }

    /// Geçmişte en çok kaç ekran satırı yukarı kaydırılabilir.
    pub fn max_scroll(&self) -> usize {
        let rows: usize = self.lines.iter().map(|l| self.height(l)).sum();
        rows.saturating_sub(self.h)
    }

    /// Görünümün başı: `(lines dizini, o satırda atlanan sarım)`.
    fn view_start(&self) -> (usize, usize) {
        let (mut i, mut rows) = (self.lines.len(), 0);
        while i > 0 && rows < self.h + self.scroll {
            i -= 1;
            rows += self.height(&self.lines[i]);
        }
        (i, rows.saturating_sub(self.h + self.scroll))
    }

    /// Görünür pencere hücresinden mutlak `(satır, sütun)` konumu.
    pub fn pos_at(&self, vx: usize, vy: usize) -> (usize, usize) {
        let w = self.w.max(1);
        let vx = vx.min(w - 1);
        let (mut i, mut skip) = self.view_start();
        let mut y = 0;
        while i < self.lines.len() {
            let shown = self.height(&self.lines[i]).saturating_sub(skip);
            if vy < y + shown {
                let part = skip + (vy - y);
                return (self.dropped + i, part * w + vx);
            }
            y += shown;
            i += 1;
            skip = 0;
        }
        let last = self.lines.len() - 1;
        (self.dropped + last, self.height(&self.lines[last]) * w)
    }

    /// Geçerli seçimi okuma sırasına göre `(baş, son)` (ikisi de dahil) olarak verir.
    pub fn sel_range(&self) -> Option<((usize, usize), (usize, usize))> {
        let (a, b) = self.sel?;
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        let last = self.dropped + self.lines.len() - 1;
        if a.0 < self.dropped || a.0 > last {
            return None;
        }
        Some((a, (b.0.min(last), b.1)))
    }

    pub fn has_selection(&self) -> bool {
        self.sel_range().is_some()
    }

    /// Seçili metni pano parçasına çevirir: yumuşak sarımlar birleşir, satır sonu boşlukları
    /// atılır, gerçek satır sonları korunur.
    pub fn copy_selection(&self) -> Option<Part> {
        let (a, b) = self.sel_range()?;
        let mut part = Part::new();
        for row in a.0..=b.0 {
            let line = &self.lines[row - self.dropped];
            let from = if row == a.0 { a.1.min(line.len()) } else { 0 };
            let to = if row == b.0 {
                b.1.saturating_add(1).min(line.len())
            } else {
                line.len()
            }
            .max(from);
            let mut text: Vec<char> = line[from..to].iter().map(|c| unglyph(c.ch)).collect();
            if row < b.0 || line[to..].iter().all(|c| c.ch == b' ') {
                while text.last() == Some(&' ') {
                    text.pop();
                }
            }
            part.push(Line { text, cr: false });
        }
        if part.is_empty() || part.len() == 1 && part[0].text.is_empty() {
            return None;
        }
        Some(part)
    }

    /// Görünen metni `v`nin sol üstüne çizer.
    pub fn render(&self, v: &mut View) {
        let (mut i, mut skip) = self.view_start();
        let cy = self.row - self.dropped;
        let sel = self.sel_range();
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
                let start = part * self.w;
                let slice = &line[start..line.len().min(start + self.w)];
                let out = &mut v.cells[y * cols()..][..self.w];
                out[..slice.len()].copy_from_slice(slice);
                out[slice.len()..].fill(blank(self.theme));
                if let Some((a, b)) = sel
                    && i < self.lines.len()
                {
                    let row = self.dropped + i;
                    if row >= a.0 && row <= b.0 {
                        let from =
                            if row == a.0 { a.1.saturating_sub(start) } else { 0 }.min(self.w);
                        let to = if row == b.0 {
                            b.1.saturating_add(1).saturating_sub(start).min(self.w)
                        } else {
                            self.w
                        };
                        if from < to {
                            for cell in &mut out[from..to] {
                                let (fg, bg) = (cell.fg & !UNDERLINE, cell.bg);
                                cell.fg = bg | (cell.fg & UNDERLINE);
                                cell.bg = fg;
                            }
                        }
                    }
                }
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
    (c.cells, c.dropped, c.row, c.col, c.scroll, c.sel) = (0, 0, 0, 0, 0, None);
    w.layer.clear();
}

/// Koyu temada koyu renkler okunmaz, parlak eşleri kullanılır.
pub fn set_fg(fg: u8) {
    let c = con();
    let dark = c.bg < 7 || c.bg == 8;
    c.fg = if dark && fg < 16 { fg | 8 } else { fg };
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
    let c = con();
    if let Some(y) = &mut c.yakala {
        // Bellek yetmezse kalanı atılır.
        let n = y.len() + s.len();
        if n <= y.capacity() || crate::heap::HEAP.mem().fits(2 * n) {
            y.push_str(s);
        }
        return;
    }
    arch::serial(s);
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
        let n = arg.trim().parse::<u8>().ok().filter(|n| *n < COLORS);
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
    let c = con();
    if c.yakala.as_ref().map_or(c.col != 0, |y| !y.is_empty() && !y.ends_with('\n')) {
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

enum LineInput {
    Break,
    Paste,
    Key(u32),
}

fn wait_line_input() -> LineInput {
    pencere::cur().snapshot();
    loop {
        let w = pencere::cur();
        if w.break_pending() {
            return LineInput::Break;
        }
        if core::mem::take(&mut w.paste_req) {
            return LineInput::Paste;
        }
        if let Some(k) = w.keys.pop_front() {
            return LineInput::Key(k);
        }
        gorev::sleep_until(u64::MAX);
    }
}

fn enqueue_clip() {
    ed::paste_into(&mut con().paste, PASTE_CAP);
}

fn finish_line(buf: Vec<char>, use_history: bool) -> Option<String> {
    let s: String = buf.into_iter().collect();
    arch::serial(&s);
    print_raw("\n");
    let hist = &mut con().history;
    if use_history && !s.trim().is_empty() && hist.last() != Some(&s) {
        hist.push(s.clone());
    }
    Some(s)
}

/// Satır düzenleyici. Sonuç satır sonu içermez; Ctrl+Alt+C `None` döndürür.
pub fn read_line(use_history: bool) -> Option<String> {
    struct Reading;
    impl Drop for Reading {
        fn drop(&mut self) {
            con().reading = false;
        }
    }
    con().reading = true;
    let _reading = Reading;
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
        if core::mem::take(&mut pencere::cur().paste_req) {
            enqueue_clip();
        }
        if !con().paste.is_empty() {
            gorev::check();
            if pencere::cur().break_pending() {
                let w = pencere::cur();
                (w.con.row, w.con.col) = end;
                w.con.paste.clear();
                w.paste_req = false;
                w.take_break();
                print_raw("^C\n");
                return None;
            }
            let c = con();
            c.scroll = 0;
            if c.paste.front() == Some(&'\n') {
                c.paste.pop_front();
                (c.row, c.col) = end;
                return finish_line(buf, use_history);
            }
            while let Some(&ch) = c.paste.front() {
                if ch == '\n' {
                    break;
                }
                c.paste.pop_front();
                if buf.len() < 2000 {
                    buf.insert(pos, ch);
                    pos += 1;
                }
            }
            continue;
        }
        let k = match wait_line_input() {
            LineInput::Break => {
                let w = pencere::cur();
                (w.con.row, w.con.col) = end;
                w.con.paste.clear();
                w.paste_req = false;
                w.take_break();
                print_raw("^C\n");
                return None;
            }
            LineInput::Paste => {
                enqueue_clip();
                continue;
            }
            LineInput::Key(k) => k,
        };
        let c = con();
        (c.row, c.col) = end;
        let code = k & 0x1F_FFFF;
        if k & kbd::CTRL != 0
            && k & kbd::ALT == 0
            && code < 128
            && (code as u8 | 0x20) == b'v'
        {
            enqueue_clip();
            continue;
        }
        let page = c.h.saturating_sub(2).max(1);
        match code {
            kbd::PGUP => {
                c.scroll = (c.scroll + page).min(c.max_scroll());
                continue;
            }
            kbd::PGDN => {
                c.scroll = c.scroll.saturating_sub(page);
                continue;
            }
            _ => c.scroll = 0,
        }
        match code {
            0x0A => return finish_line(buf, use_history),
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
