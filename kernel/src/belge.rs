//! Belge penceresi (`.DD` ve düz metin). `Belge` verilen hücre dikdörtgenine çizer, tuşları ve
//! fare tıklamalarını işler; `run` onun penceresinin görevidir.
use crate::gfx::{BAR_TEXT, Cell, GROUND, HEAD, LINK, TEXT, UNDERLINE, cols, glyph};
use crate::pencere::{self, Rect};
use crate::{arch, gorev, heap, kbd};
use alloc::collections::VecDeque;
use alloc::format;
use alloc::string::String;
use doldoc::{Action, Colors, Doc, Layout};
use hstd::fs;

const F3: u32 = kbd::SPECIAL + 0x3D;
/// Okunabilecek en büyük belge, 4 MB.
const MAX_BYTES: usize = 4 << 20;
/// Geri geçmişinin üst sınırı.
const MAX_HIST: usize = 32;
const KEYS: &str = "Tab Öğe  Enter Aç  Bksp Geri  / Ara  F3 Sonraki  Esc Çık";

#[derive(PartialEq)]
enum Act {
    None,
    Exit,
    Edit(String),
    Run(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Ask {
    None,
    Find,
}

struct HistEntry {
    path: String,
    top: usize,
    selected: Option<usize>,
}

pub struct Belge {
    path: String,
    doc: Doc,
    layout: Layout,
    width: usize,
    rows: usize,
    top: usize,
    theme: (u8, u8),
    colors: Colors,
    selected: Option<usize>,
    pending_anchor: Option<String>,
    hist: VecDeque<HistEntry>,
    msg: String,
    bad: bool,
    ask: Ask,
    input: String,
    needle: String,
    /// Son aramanın bulunduğu yer: (satır, sütun, karakter uzunluğu).
    found: Option<(usize, usize, usize)>,
}

/// Rengin parlaklığı, 0-255.
pub fn light(c: u8) -> i32 {
    // Koyu temaya uyarlamayı ekran yapar (`gfx::readable`); burada zemin hep açık sayılır.
    match c {
        GROUND | BAR_TEXT => return 255,
        16.. => return 60,
        _ => {}
    }
    let on = |bit: u8| (c >> bit & 1) as i32 * 170 + (c >> 3 & 1) as i32 * 85;
    (on(2) * 3 + on(1) * 6 + on(0)) / 10
}

/// Pencere temasına uyumlu belge renkleri.
fn theme_colors((fg, bg): (u8, u8)) -> Colors {
    let dark = light(bg) < 128;
    let adapt = |c: u8| {
        let c = match (dark, c) {
            (true, 8) => 7,
            (true, c) if c < 16 => c | 8,
            (true, c) => c,
            (false, c) => c,
        };
        if (light(c) - light(bg)).abs() < 60 { fg } else { c }
    };
    Colors {
        fg,
        bg,
        link_fg: if bg == GROUND { LINK } else { adapt(doldoc::LINK_FG) },
        button_fg: bg,
        button_bg: fg,
        tree_fg: if bg == GROUND { HEAD } else { adapt(doldoc::TREE_FG) },
        hl_keyword: adapt(doldoc::HL_KEYWORD),
        hl_type: adapt(doldoc::HL_TYPE),
        hl_number: adapt(doldoc::HL_NUMBER),
        hl_text: adapt(doldoc::HL_TEXT),
        hl_comment: adapt(doldoc::HL_COMMENT),
        hl_directive: adapt(doldoc::HL_DIRECTIVE),
    }
}

/// `s`yi yazar, satırın kalanını boşlukla doldurur.
fn bar(row: &mut [Cell], s: &str, fg: u8, bg: u8) {
    let mut cs = s.chars();
    for c in row {
        *c = Cell { ch: glyph(cs.next().unwrap_or(' ')), fg, bg };
    }
}

/// Mutlak belge yolu; boş yol boş kalır.
pub fn full_path(path: &str) -> String {
    if path.is_empty() { String::new() } else { fs::canonical(path) }
}

/// Göreli yolu belgenin bulunduğu klasöre göre çözer.
fn resolve_rel(base_file: &str, target: &str) -> String {
    if target.starts_with('/') || target.starts_with("::") {
        fs::canonical(target)
    } else {
        let dir = base_file.rsplit_once('/').map_or("", |(d, _)| d);
        fs::canonical(&format!("{dir}/{target}"))
    }
}

fn load_doc(path: &str) -> Result<Doc, String> {
    if path.is_empty() {
        return Err(String::from("Dosya adı verilmedi"));
    }
    if fs::is_dir(path) {
        return Err(format!("Bu bir klasör: {path}"));
    }
    if !fs::is_file(path) {
        return Err(format!("Dosya yok: {path}"));
    }
    let size = fs::file_size(path).map_err(|e| format!("{path}: {e}"))? as usize;
    if size > MAX_BYTES {
        return Err(format!("Dosya çok büyük (en çok 4 MB): {path}"));
    }
    let free = heap::HEAP.free();
    if size.saturating_mul(36) > free.saturating_sub(4 << 20) {
        return Err(format!("Dosya için bellek yetmiyor: {path}"));
    }
    let data = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let Ok(src) = core::str::from_utf8(&data) else {
        return Err(format!("Metin dosyası değil: {path}"));
    };
    if src.contains('\0') {
        return Err(format!("Metin dosyası değil: {path}"));
    }
    Ok(Doc::parse(src))
}

fn oneline(s: &str) -> String {
    s.chars().map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).take(60).collect()
}

impl Belge {
    /// `full_path`ten geçmiş belgeyi okur; yerleşim ilk çizimde gerçek pencere enine göre kurulur.
    pub fn open(path: &str, anchor: Option<&str>) -> Result<Self, String> {
        let doc = load_doc(path)?;
        let theme = (TEXT, GROUND);
        let colors = theme_colors(theme);
        let layout = doc.layout_with(0, &colors);
        Ok(Self {
            path: String::from(path),
            doc,
            layout,
            width: 0,
            rows: 1,
            top: 0,
            theme,
            colors,
            selected: None,
            pending_anchor: anchor.map(String::from),
            hist: VecDeque::new(),
            msg: String::new(),
            bad: false,
            ask: Ask::None,
            input: String::new(),
            needle: String::new(),
            found: None,
        })
    }

    fn say(&mut self, s: &str) {
        arch::serial(&format!("[Belge] {s}\n"));
        (self.msg, self.bad) = (String::from(s), false);
    }

    fn warn(&mut self, s: &str) {
        self.say(s);
        self.bad = true;
    }

    fn max_top(&self) -> usize {
        self.layout.len().saturating_sub(self.rows)
    }

    fn clamp_top(&mut self) {
        self.top = self.top.min(self.max_top());
    }

    fn ensure_visible(&mut self, row: usize) {
        if row < self.top {
            self.top = row;
        } else if self.rows > 0 && row >= self.top + self.rows {
            self.top = row + 1 - self.rows;
        }
        self.clamp_top();
    }

    /// Pencere boyutu ya da tema değişince okuma konumunu koruyarak yeniden yerleştirir.
    fn sync_layout(&mut self, r: Rect, theme: (u8, u8)) {
        let new_rows = r.h.saturating_sub(1);
        let need = self.width != r.w || self.theme != theme;
        if need {
            let old_len = self.layout.len();
            let sel_off = self
                .selected
                .and_then(|id| self.layout.item_row(id))
                .filter(|&row| row >= self.top && row < self.top + self.rows)
                .map(|row| row - self.top);
            self.width = r.w;
            self.rows = new_rows;
            self.theme = theme;
            self.colors = theme_colors(theme);
            self.layout = self.doc.layout_with(r.w, &self.colors);
            self.found = None;
            let new_len = self.layout.len();
            if let Some(off) = sel_off
                && let Some(id) = self.selected
                && let Some(row) = self.layout.item_row(id)
            {
                self.top = row.saturating_sub(off);
            } else if old_len > 0 && new_len > 0 {
                self.top = ((self.top as u64) * (new_len as u64) / (old_len as u64)) as usize;
            } else {
                self.top = 0;
            }
            self.clamp_top();
            if let Some(anc) = self.pending_anchor.take() {
                self.jump_anchor(&anc);
            }
        } else if self.rows != new_rows {
            self.rows = new_rows;
            self.clamp_top();
        }
    }

    fn jump_anchor(&mut self, name: &str) {
        match self.doc.reveal_anchor(name) {
            None => {
                self.warn(&format!("Çapa yok: {name}"));
                return;
            }
            Some(true) => {
                self.layout = self.doc.layout_with(self.width, &self.colors);
                self.found = None;
            }
            Some(false) => {}
        }
        if let Some(row) = self.layout.anchor_row(name) {
            self.top = row;
            self.clamp_top();
            self.selected = None;
            arch::serial(&format!("[Belge] çapa: {name}\n"));
        }
    }

    fn reload(&mut self) {
        match load_doc(&self.path) {
            Ok(doc) => {
                self.doc = doc;
                self.selected = None;
                self.found = None;
                self.layout = self.doc.layout_with(self.width, &self.colors);
                self.clamp_top();
                arch::serial(&format!("[Belge] yeniden yüklendi: {}\n", self.path));
            }
            Err(e) => self.warn(&e),
        }
    }

    fn push_hist(&mut self) {
        if self.hist.len() >= MAX_HIST {
            self.hist.pop_front();
        }
        self.hist.push_back(HistEntry {
            path: self.path.clone(),
            top: self.top,
            selected: self.selected,
        });
    }

    fn open_doc(&mut self, path: &str, anchor: Option<&str>) {
        let target = if path.is_empty() {
            self.path.clone()
        } else {
            resolve_rel(&self.path, path)
        };
        if target == self.path {
            self.push_hist();
            if let Some(a) = anchor {
                self.jump_anchor(a);
            } else {
                self.top = 0;
                self.selected = None;
                arch::serial(&format!("[Belge] açıldı: {}\n", self.path));
            }
            return;
        }
        match load_doc(&target) {
            Ok(doc) => {
                self.push_hist();
                self.path = target;
                self.doc = doc;
                self.top = 0;
                self.selected = None;
                self.found = None;
                self.layout = self.doc.layout_with(self.width, &self.colors);
                arch::serial(&format!("[Belge] açıldı: {}\n", self.path));
                if let Some(a) = anchor {
                    self.jump_anchor(a);
                }
            }
            Err(e) => self.warn(&e),
        }
    }

    fn back(&mut self) {
        let Some(entry) = self.hist.pop_back() else {
            self.say("Geçmiş boş");
            return;
        };
        if entry.path == self.path {
            self.top = entry.top;
            self.selected = entry.selected.filter(|&id| self.layout.item_row(id).is_some());
            self.clamp_top();
            arch::serial(&format!("[Belge] geri: {}\n", self.path));
            return;
        }
        match load_doc(&entry.path) {
            Ok(doc) => {
                self.path = entry.path;
                self.doc = doc;
                self.found = None;
                self.layout = self.doc.layout_with(self.width, &self.colors);
                self.top = entry.top;
                self.selected = entry.selected.filter(|&id| self.layout.item_row(id).is_some());
                self.clamp_top();
                arch::serial(&format!("[Belge] geri: {}\n", self.path));
            }
            Err(e) => self.warn(&e),
        }
    }

    fn activate_item(&mut self, id: usize, clicked_row: Option<usize>) -> Act {
        let anchor_row = clicked_row.or_else(|| self.layout.item_row(id));
        let screen_y = anchor_row
            .filter(|&row| row >= self.top && row < self.top + self.rows)
            .map(|row| row - self.top);
        match self.doc.activate(id) {
            None => Act::None,
            Some(Action::OpenDoc { path, anchor }) => {
                self.open_doc(&path, anchor.as_deref());
                Act::None
            }
            Some(Action::EditFile(path)) => Act::Edit(resolve_rel(&self.path, &path)),
            Some(Action::Run(src)) => Act::Run(src),
            Some(Action::Toggled(open)) => {
                self.layout = self.doc.layout_with(self.width, &self.colors);
                self.found = None;
                if let Some(new_row) = self.layout.item_row(id) {
                    if let Some(sy) = screen_y {
                        self.top = new_row.saturating_sub(sy);
                        self.clamp_top();
                    } else {
                        self.ensure_visible(new_row);
                    }
                } else {
                    self.clamp_top();
                }
                if self.selected.is_some_and(|s| self.layout.item_row(s).is_none()) {
                    self.selected = Some(id);
                }
                arch::serial(&format!(
                    "[Belge] ağaç: {}\n",
                    if open { "açıldı" } else { "kapandı" }
                ));
                Act::None
            }
        }
    }

    fn step_item(&mut self, back: bool) {
        let n = self.doc.item_count();
        if n == 0 {
            self.selected = None;
            return;
        }
        let next = if back {
            match self.selected {
                Some(cur) => (0..cur.min(n))
                    .rev()
                    .find(|&i| self.layout.item_row(i).is_some())
                    .or_else(|| (0..n).rev().find(|&i| self.layout.item_row(i).is_some())),
                None => (0..n)
                    .rev()
                    .find(|&i| self.layout.item_row(i).is_some_and(|r| r < self.top + self.rows))
                    .or_else(|| (0..n).rev().find(|&i| self.layout.item_row(i).is_some())),
            }
        } else {
            match self.selected {
                Some(cur) => (cur.saturating_add(1)..n)
                    .find(|&i| self.layout.item_row(i).is_some())
                    .or_else(|| (0..n).find(|&i| self.layout.item_row(i).is_some())),
                None => (0..n)
                    .find(|&i| self.layout.item_row(i).is_some_and(|r| r >= self.top))
                    .or_else(|| (0..n).find(|&i| self.layout.item_row(i).is_some())),
            }
        };
        self.selected = next;
        if let Some(id) = next
            && let Some(row) = self.layout.item_row(id)
        {
            self.ensure_visible(row);
        }
    }

    fn find_next(&mut self, next: bool) {
        if self.needle.is_empty() {
            self.warn("Bulunamadı");
            return;
        }
        let start = if next {
            self.found.map_or(self.top, |(r, _, _)| r + 1)
        } else {
            self.top
        };
        let nlen = self.needle.chars().count();
        if let Some((row, col)) = self.layout.find(&self.needle, start) {
            self.found = Some((row, col, nlen));
            self.ensure_visible(row);
            self.say(&format!("Bulundu: satır {}", row + 1));
        } else if let Some((row, col)) = self.layout.find(&self.needle, 0) {
            self.found = Some((row, col, nlen));
            self.ensure_visible(row);
            self.say(&format!("Baştan sürdü: satır {}", row + 1));
        } else {
            self.found = None;
            self.warn("Bulunamadı");
        }
    }

    fn answer(&mut self, k: u32) -> Act {
        let code = k & 0x1F_FFFF;
        let ch = char::from_u32(code).filter(|c| {
            *c >= ' ' && code < kbd::SPECIAL && k & (kbd::CTRL | kbd::ALT) == 0
        });
        match code {
            0x1B => self.ask = Ask::None,
            0x08 => {
                self.input.pop();
            }
            0x0A => {
                self.ask = Ask::None;
                let input = core::mem::take(&mut self.input);
                if !input.is_empty() {
                    self.needle = input;
                }
                self.find_next(false);
            }
            _ => self.input.extend(ch),
        }
        Act::None
    }

    fn key(&mut self, k: u32) -> Act {
        (self.msg, self.bad) = (String::new(), false);
        if self.ask != Ask::None {
            return self.answer(k);
        }
        let (shift, ctrl, alt) =
            (k & kbd::SHIFT != 0, k & kbd::CTRL != 0, k & kbd::ALT != 0);
        let code = k & 0x1F_FFFF;
        let page = self.rows.saturating_sub(1).max(1);
        match code {
            kbd::UP => self.top = self.top.saturating_sub(1),
            kbd::DOWN => self.top = (self.top + 1).min(self.max_top()),
            kbd::PGUP => self.top = self.top.saturating_sub(page),
            kbd::PGDN => self.top = (self.top + page).min(self.max_top()),
            kbd::HOME => self.top = 0,
            kbd::END => self.top = self.max_top(),
            kbd::LEFT if alt && !ctrl => self.back(),
            0x08 if !ctrl && !alt => self.back(),
            0x09 if !ctrl && !alt => self.step_item(shift),
            0x0A | 0x20 if !ctrl && !alt => {
                if let Some(id) = self.selected {
                    return self.activate_item(id, None);
                }
            }
            F3 => self.find_next(true),
            0x1B => return Act::Exit,
            c if c == '/' as u32 && !ctrl && !alt => {
                (self.ask, self.input) = (Ask::Find, String::new());
            }
            c if ctrl && !alt && c < 128 && (c as u8 | 0x20) == b'f' => {
                (self.ask, self.input) = (Ask::Find, String::new());
            }
            _ => {}
        }
        Act::None
    }

    /// Tıklanan yerde öğe varsa etkinleştirir; başka yerdeki tıklama bir şey yapmaz.
    fn click(&mut self, x: usize, y: usize) -> (Act, bool) {
        if self.ask != Ask::None || y >= self.rows {
            return (Act::None, false);
        }
        let doc_row = self.top + y;
        let Some(id) = self.layout.item_at(doc_row, x) else {
            return (Act::None, false);
        };
        (self.msg, self.bad) = (String::new(), false);
        self.selected = Some(id);
        (self.activate_item(id, Some(doc_row)), true)
    }

    fn selected_hint(&self) -> Option<String> {
        let id = self.selected?;
        match self.doc.peek(id)? {
            Action::OpenDoc { path, anchor } => {
                if path.is_empty() {
                    Some(format!(" #{}", anchor.as_deref().unwrap_or("")))
                } else {
                    let target = resolve_rel(&self.path, &path);
                    match anchor {
                        Some(a) => Some(format!(" {target}#{a}")),
                        None => Some(format!(" {target}")),
                    }
                }
            }
            Action::EditFile(path) => Some(format!(" Editör: {}", resolve_rel(&self.path, &path))),
            Action::Run(src) => Some(format!(" Çalıştır: {}", oneline(&src))),
            Action::Toggled(open) => Some(String::from(if open {
                " Ağaç (kapatmak için Enter)"
            } else {
                " Ağaç (açmak için Enter)"
            })),
        }
    }

    fn draw(&mut self, cells: &mut [Cell], r: Rect, theme: (u8, u8)) -> Option<(usize, usize)> {
        if r.w == 0 || r.h == 0 {
            return None;
        }
        let (fg, bg) = theme;
        let blank = Cell { ch: b' ', fg, bg };
        let row = |y: usize| (r.y + y) * cols() + r.x..(r.y + y) * cols() + r.x + r.w;

        for y in 0..self.rows {
            let out = &mut cells[row(y)];
            out.fill(blank);
            let doc_row = self.top + y;
            let Some(line) = self.layout.row(doc_row) else { continue };
            for (x, dc) in line.iter().enumerate().take(r.w) {
                let mut f = dc.fg & !UNDERLINE;
                let mut b = dc.bg;
                if self.selected.is_some() && dc.item == self.selected {
                    if b == bg {
                        (f, b) = (b, f);
                    } else if b != 14 {
                        (f, b) = (0, 14);
                    } else {
                        (f, b) = (15, 1);
                    }
                } else if self
                    .found
                    .is_some_and(|(fr, fc, flen)| doc_row == fr && x >= fc && x < fc + flen)
                {
                    (f, b) = if bg == 14 { (15, 4) } else { (0, 14) };
                }
                if dc.underline {
                    f |= UNDERLINE;
                }
                out[x] = Cell { ch: glyph(dc.ch), fg: f, bg: b };
            }
        }

        let foot = match self.ask {
            Ask::Find if self.needle.is_empty() => format!(" Ara: {}", self.input),
            Ask::Find => format!(" Ara [{}]: {}", self.needle, self.input),
            Ask::None if !self.msg.is_empty() => format!(" {}", self.msg),
            Ask::None => self.selected_hint().unwrap_or_else(|| format!(" {KEYS}")),
        };
        let (f, b) = if self.bad { (15, 4) } else { (bg, fg) };
        bar(&mut cells[row(r.h - 1)], &foot, f, b);
        if self.ask == Ask::None && self.msg.is_empty() && !self.layout.is_empty() {
            let pos = format!(" {}/{} ", self.top + 1, self.layout.len());
            let plen = pos.chars().count();
            if r.w > plen + 8 {
                let from = r.w - plen;
                bar(&mut cells[row(r.h - 1)][from..], &pos, f, b);
            }
        }
        (self.ask == Ask::Find).then(|| (r.x + foot.chars().count().min(r.w - 1), r.y + r.h - 1))
    }
}

/// Belge penceresinin görevi; dönünce pencere kapanır.
pub fn run(mut b: Belge) {
    arch::serial(&format!("[Belge] açıldı: {}\n", b.path));
    let mut dirty = true;
    loop {
        let (closing, req, resized, r, theme) = {
            let w = pencere::cur();
            w.take_break();
            (
                w.closing(),
                w.belge_req.take(),
                core::mem::take(&mut w.resized),
                Rect { x: 0, y: 0, w: w.con.w, h: w.con.h },
                w.con.theme,
            )
        };
        if closing {
            return;
        }
        if resized || b.width != r.w || b.theme != theme || b.rows != r.h.saturating_sub(1) {
            b.sync_layout(r, theme);
            dirty = true;
        }
        if let Some((reload, anchor)) = req {
            if reload {
                b.reload();
            }
            if let Some(a) = anchor {
                b.jump_anchor(&a);
            }
            dirty = true;
        }

        loop {
            let key = {
                let w = pencere::cur();
                let k = w.keys.pop_front();
                if k.is_some() {
                    w.blink = arch::ticks();
                }
                k
            };
            let Some(k) = key else { break };
            dirty = true;
            match b.key(k) {
                Act::None => {}
                Act::Exit => return,
                Act::Edit(path) => match pencere::editor(&path) {
                    Ok(()) => b.say(&format!("Editörde açıldı: {path}")),
                    Err(e) => b.warn(&e),
                },
                Act::Run(src) => match pencere::terminal(src, "Çalıştır") {
                    Ok(_) => b.say("Çalıştırıldı"),
                    Err(e) => b.warn(&e),
                },
            }
        }

        let by = pencere::cur().take_wheel();
        if by != 0 {
            let n = by.unsigned_abs() as usize * pencere::WHEEL_LINES;
            b.top = if by > 0 { (b.top + n).min(b.max_top()) } else { b.top.saturating_sub(n) };
            dirty = true;
        }

        if let Some((x, y)) = pencere::cur().click.take() {
            let (r, theme) = {
                let w = pencere::cur();
                (Rect { x: 0, y: 0, w: w.con.w, h: w.con.h }, w.con.theme)
            };
            if b.width != r.w || b.theme != theme || b.rows != r.h.saturating_sub(1) {
                b.sync_layout(r, theme);
            }
            let (act, changed) = b.click(x, y);
            if changed {
                dirty = true;
            }
            match act {
                Act::None => {}
                Act::Exit => return,
                Act::Edit(path) => match pencere::editor(&path) {
                    Ok(()) => b.say(&format!("Editörde açıldı: {path}")),
                    Err(e) => b.warn(&e),
                },
                Act::Run(src) => match pencere::terminal(src, "Çalıştır") {
                    Ok(_) => b.say("Çalıştırıldı"),
                    Err(e) => b.warn(&e),
                },
            }
        }

        let (resized2, r, theme) = {
            let w = pencere::cur();
            (
                core::mem::take(&mut w.resized),
                Rect { x: 0, y: 0, w: w.con.w, h: w.con.h },
                w.con.theme,
            )
        };
        if resized2 || b.width != r.w || b.theme != theme || b.rows != r.h.saturating_sub(1) {
            b.sync_layout(r, theme);
            dirty = true;
        }
        if core::mem::take(&mut dirty) {
            let w = pencere::cur();
            if w.belge.as_deref() != Some(&b.path) {
                w.belge = Some(b.path.clone());
                w.title = b.path.clone();
            }
            w.view.cursor = b.draw(&mut w.view.cells, r, theme);
        }
        gorev::sleep_until(u64::MAX);
    }
}
