//! Metin editörü. `Ed` verilen hücre dikdörtgenine çizer, tuşları tek tek alır ve genel durum
//! tutmaz; `run` onun penceresinin görevidir. F5, programı ayrı bir pencerede çalıştırır.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};
use crate::belge::light;
use crate::gfx::{Cell, cols, glyph};
use crate::global::Global;
use crate::pencere::{self, Outcome, Rect};
use crate::{arch, gorev, heap, kbd};
use alloc::collections::VecDeque;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use hstd::{fs, kalici};
use metin::{Buf, Move, Part, Pos};
use renk::Kind;

const F3: u32 = kbd::SPECIAL + 0x3D;
const F5: u32 = kbd::SPECIAL + 0x3F;
/// Dosyadaki sekme karakterinin genişliği.
const TAB: usize = 8;
const KEYS: &str =
    "F5 Çalıştır  ^S Kaydet  ^F Ara  F3 Sonraki  ^G Satır  ^Z/^Y Geri/İleri  Esc Çık";

/// Pano; editör ve uçbirim pencereleri paylaşır.
static CLIP: Global<Option<Part>> = Global::new(None);

/// Panoya yazar; bellek yetmiyorsa `false`.
pub fn set_clip(part: Part) -> bool {
    if part.is_empty() {
        return true;
    }
    if metin::weight(&part).saturating_mul(8) > free() {
        return false;
    }
    *CLIP.get() = Some(part);
    CLIP_SON.store(u64::MAX, Relaxed);
    true
}

/// Panodaki değerin silineceği an; süresizse `u64::MAX`.
static CLIP_SON: AtomicU64 = AtomicU64::new(u64::MAX);

/// Panoya `son` anına kadar yazar.
pub fn set_clip_sureli(part: Part, son: u64) -> bool {
    let tamam = set_clip(part);
    if tamam {
        CLIP_SON.store(son, Relaxed);
    }
    tamam
}

/// Süresi dolan panoyu siler. Zamanlayıcıdan.
pub fn pano_tur(now: u64) {
    if now >= CLIP_SON.load(Relaxed) {
        CLIP_SON.store(u64::MAX, Relaxed);
        for l in CLIP.get().iter_mut().flatten() {
            l.text.fill('\0');
            core::hint::black_box(&l.text);
        }
        *CLIP.get() = None;
    }
}

/// Panodaki metni kabuğa yapıştırılmak üzere `out`a ekler.
pub fn paste_into(out: &mut VecDeque<char>, cap: usize) {
    if let Some(p) = CLIP.get().as_deref() {
        crate::con::sanitize_paste(p, out, cap);
    }
}

#[derive(PartialEq)]
pub enum Act {
    None,
    Run,
    Exit,
}

/// Alt satırda sorulan şey; yazılan yanıt `Ed::input`'tadır.
#[derive(Clone, Copy, PartialEq)]
enum Ask {
    None,
    Find,
    Line,
    Quit,
}

pub struct Ed {
    path: String,
    buf: Buf,
    /// Görünen ilk satır, ilk sütun ve görünen satır sayısı.
    top: usize,
    left: usize,
    rows: usize,
    /// Tekerlekle kaydırıldı: imleç görünmese de görünüm, tuşa ya da tıklamaya dek yerinde kalır.
    loose: bool,
    /// `states[i]`: i. satırın başındaki renklendirme durumu. Değişen satırdan sonrası atılır.
    states: Vec<renk::State>,
    kinds: Vec<Kind>,
    msg: String,
    bad: bool,
    ask: Ask,
    input: String,
    needle: Vec<char>,
}

/// Zemine göre koyu ya da parlak eş; zeminden seçilmeyen renk yerine temanın yazı rengi.
fn paint(k: Kind, (fg, bg): (u8, u8)) -> u8 {
    let c = match k {
        Kind::Plain => return fg,
        Kind::Keyword => 4,
        Kind::Type => 5,
        Kind::Number => 6,
        Kind::Text => 2,
        Kind::Comment => 8,
        Kind::Directive => 3,
    };
    let c = match (light(bg) < 128, c) {
        (true, 8) => 7,
        (true, c) => c | 8,
        (false, c) => c,
    };
    if (light(c) - light(bg)).abs() < 60 { fg } else { c }
}

fn boya(betik: bool, st: &mut renk::State, text: &[char], out: &mut Vec<Kind>) {
    if betik { renk::betik(text, &arkheos::ANAHTAR, out) } else { renk::line(st, text, out) }
}

fn width(c: char, x: usize) -> usize {
    if c == '\t' { TAB - x % TAB } else { 1 }
}
/// Karakter sırasından ekran sütunu.
fn x_of(text: &[char], col: usize) -> usize {
    text[..col].iter().fold(0, |x, c| x + width(*c, x))
}
fn col_of(text: &[char], want: usize) -> usize {
    let mut x = 0;
    let past = |c: &char| {
        x += width(*c, x);
        x > want
    };
    text.iter().position(past).unwrap_or(text.len())
}

/// `s`yi yazar, satırın kalanını boşlukla doldurur.
fn bar(row: &mut [Cell], s: &str, fg: u8, bg: u8) {
    let mut cs = s.chars();
    for c in row {
        *c = Cell { ch: glyph(cs.next().unwrap_or(' ')), fg, bg };
    }
}

/// Adsız çağrı `/Home/Adsiz.HC` demektir. Göreli ad pencerenin klasöründe, orası kökse ve
/// kökte öyle bir dosya yoksa `/Home`'dadır.
pub fn full_path(path: &str) -> String {
    match path {
        "" => "/Home/Adsiz.HC".into(),
        p if p.starts_with('/') || p.starts_with("::") || !pencere::cur().cwd.is_empty() || fs::is_file(p) => fs::canonical(p),
        p => fs::canonical(&format!("/Home/{p}")),
    }
}

impl Ed {
    /// `full_path`ten geçmiş yolu açar; dosya yoksa boş başlar ve ilk kayıtta oluşur.
    pub fn open(path: &str) -> Result<Self, String> {
        let path = String::from(path);
        if fs::is_dir(&path) {
            return Err(format!("Bu bir klasör: {path}"));
        }
        let (dir, name) = path.rsplit_once('/').unwrap_or_default();
        let fresh = !fs::is_file(&path);
        let data = if !fresh {
            // Karakterler ve satırlar bellekte dosyadakinden çok yer tutar.
            let size = fs::file_size(&path).unwrap_or(0) as usize;
            if size.saturating_mul(128) > free() {
                return Err(format!("Dosya editör için çok büyük: {path}"));
            }
            fs::read(&path).map_err(|e| format!("{path}: {e}"))?
        } else if !fs::is_dir(dir) {
            return Err(format!("Klasör yok: {dir}"));
        } else if kalici::mounted() && !fat::valid_name(name) {
            return Err(format!("Diske bu adla kaydedilemez: {name}"));
        } else {
            Vec::new()
        };
        let Some(buf) = Buf::new(&data) else {
            return Err(format!("Metin dosyası değil (ikili ya da UTF-8 dışı): {path}"));
        };
        let mut e = Self {
            path,
            buf,
            top: 0,
            left: 0,
            rows: 1,
            loose: false,
            states: Vec::new(),
            kinds: Vec::new(),
            msg: String::new(),
            bad: false,
            ask: Ask::None,
            input: String::new(),
            needle: Vec::new(),
        };
        if fresh {
            e.say("Yeni dosya");
        }
        Ok(e)
    }

    /// Alt satırda ileti; sonraki tuşta kaybolur. Sınama için seri hatta da yazılır.
    fn say(&mut self, s: &str) {
        arch::serial(&format!("[Ed] {s}\n"));
        (self.msg, self.bad) = (s.into(), false);
    }
    fn warn(&mut self, s: &str) {
        self.say(s);
        self.bad = true;
    }

    /// Diske inmeyen kayıt başarısız sayılır, metin değişmiş kalır.
    fn save(&mut self) -> bool {
        if let Err(e) = fs::write(&self.path, self.buf.text().into_bytes()) {
            self.warn(&format!("Kaydedilemedi: {e}"));
            return false;
        }
        if kalici::sync(false) > 0 {
            self.warn("Diske yazılamadı! Metin yalnız bellekte duruyor.");
            return false;
        }
        self.buf.mark_saved();
        self.say(&format!("Kaydedildi: {} satır", self.buf.lines().len()));
        true
    }

    /// F5 ile çalışan programın sonucu; hata bu dosyadaysa imleç oraya gider.
    fn result(&mut self, r: Outcome) {
        match r {
            Ok(()) => self.say("Program bitti"),
            Err(e) => match &e.span {
                Some(s) if s.file == fs::canonical(&self.path) => {
                    self.buf.place_byte(s.line as usize, s.col as usize);
                    let p = self.buf.cur();
                    self.warn(&format!("{}:{} {}", p.line + 1, p.col + 1, e.message));
                }
                Some(s) if !s.file.starts_with('<') => {
                    self.warn(&format!("{}:{} {}", s.file, s.line, e.message));
                }
                _ => self.warn(&e.message),
            },
        }
    }

    fn find(&mut self) {
        match self.buf.find(&self.needle) {
            Some(false) => {}
            Some(true) => self.say("Dosyanın başından sürdü"),
            None => self.warn("Bulunamadı"),
        }
    }

    /// Görünümü kaydırır, imleç yerinde kalır; `by` aşağı artı.
    pub fn wheel(&mut self, by: i32) {
        let n = by.unsigned_abs() as usize * pencere::WHEEL_LINES;
        let max = self.buf.lines().len().saturating_sub(self.rows).max(self.top);
        self.top = if by > 0 { (self.top + n).min(max) } else { self.top.saturating_sub(n) };
        self.loose = true;
    }

    pub fn key(&mut self, k: u32, clip: &mut Option<Part>) -> Act {
        self.loose = false;
        (self.msg, self.bad) = (String::new(), false);
        if self.ask != Ask::None {
            return self.answer(k);
        }
        let (shift, ctrl) = (k & kbd::SHIFT != 0, k & kbd::CTRL != 0);
        let code = k & 0x1F_FFFF;
        let page = self.rows.saturating_sub(1).max(1);
        let mut go = |m| self.buf.go(m, shift);
        match code {
            kbd::UP => go(Move::Up(1)),
            kbd::DOWN => go(Move::Down(1)),
            kbd::LEFT => go(Move::Left),
            kbd::RIGHT => go(Move::Right),
            kbd::PGUP => go(Move::Up(page)),
            kbd::PGDN => go(Move::Down(page)),
            kbd::HOME => go(if ctrl { Move::Start } else { Move::Home }),
            kbd::END => go(if ctrl { Move::Finish } else { Move::End }),
            kbd::DEL => self.buf.delete(),
            F3 => self.find(),
            F5 => return Act::Run,
            0x08 => self.buf.backspace(),
            0x09 => [' '; 2].into_iter().for_each(|c| self.buf.type_char(c)),
            0x0A => self.buf.enter(),
            0x1B if self.buf.modified() => self.ask = Ask::Quit,
            0x1B => return Act::Exit,
            _ if code >= kbd::SPECIAL || k & kbd::ALT != 0 => {}
            _ if ctrl => self.command(code as u8 | 0x20, clip),
            _ => {
                if let Some(c) = char::from_u32(code).filter(|c| *c >= ' ') {
                    self.buf.type_char(c);
                }
            }
        }
        Act::None
    }

    fn command(&mut self, c: u8, clip: &mut Option<Part>) {
        match c {
            b's' => {
                self.save();
            }
            b'a' => self.buf.select_all(),
            b'c' | b'x' => {
                if let Some((a, b)) = self.buf.selection() {
                    let lines = &self.buf.lines()[a.line..=b.line];
                    if metin::weight(lines).saturating_mul(8) > free() {
                        self.warn("Bellek yetmiyor");
                        return;
                    }
                    *clip = self.buf.copy();
                    if c == b'x' {
                        self.buf.delete_selection();
                    }
                }
            }
            b'v' => match clip {
                Some(p) if metin::weight(p).saturating_mul(8) > free() => {
                    self.warn("Bellek yetmiyor");
                }
                Some(p) => self.buf.insert(p.clone()),
                None => {}
            },
            b'z' if !self.buf.undo() => self.say("Geri alınacak bir şey yok"),
            b'y' if !self.buf.redo() => self.say("Yinelenecek bir şey yok"),
            b'f' => (self.ask, self.input) = (Ask::Find, String::new()),
            b'g' => (self.ask, self.input) = (Ask::Line, String::new()),
            _ => {}
        }
    }

    fn answer(&mut self, k: u32) -> Act {
        let code = k & 0x1F_FFFF;
        let ch = char::from_u32(code).filter(|c| {
            *c >= ' ' && code < kbd::SPECIAL && k & (kbd::CTRL | kbd::ALT) == 0
        });
        if code == 0x1B {
            self.ask = Ask::None;
            return Act::None;
        }
        if self.ask == Ask::Quit {
            match ch {
                Some('k' | 'K') => {
                    self.ask = Ask::None;
                    if self.save() {
                        return Act::Exit;
                    }
                }
                Some('a' | 'A') => return Act::Exit,
                Some('v' | 'V') => self.ask = Ask::None,
                _ => {}
            }
            return Act::None;
        }
        match code {
            0x08 => {
                self.input.pop();
            }
            0x0A => {
                let ask = core::mem::replace(&mut self.ask, Ask::None);
                let input = core::mem::take(&mut self.input);
                if ask == Ask::Line {
                    match input.trim().parse::<usize>() {
                        Ok(n) => self.buf.place_byte(n, 1),
                        Err(_) => self.warn("Satır numarası bekleniyordu"),
                    }
                    return Act::None;
                }
                if !input.is_empty() {
                    self.needle = input.chars().collect();
                }
                self.find();
            }
            _ => self.input.extend(ch),
        }
        Act::None
    }

    /// Sol düğme basılıyken çağrılır; `x`, `y` ekran hücresi, `first` yeni basıldı demek.
    /// Üst ve alt kenarda sürüklemek metni kaydırır.
    pub fn mouse(&mut self, x: usize, y: usize, first: bool, r: Rect) {
        let inside = (r.y + 1..=r.y + self.rows).contains(&y);
        if self.ask != Ask::None || first && !inside {
            return;
        }
        let line = (self.top + y.saturating_sub(r.y)).saturating_sub(1);
        let line = line.min(self.buf.lines().len() - 1);
        let col = col_of(&self.buf.lines()[line].text, self.left + x.saturating_sub(r.x));
        self.buf.place(Pos { line, col }, !first);
    }

    /// Üstte bilgi, altta ileti satırı, arada metin. Yanıp sönecek imlecin hücresini döndürür.
    pub fn draw(&mut self, cells: &mut [Cell], r: Rect, theme: (u8, u8)) -> (usize, usize) {
        let (fg, bg) = theme;
        let (lines, cur) = (self.buf.lines().len(), self.buf.cur());
        self.rows = r.h.saturating_sub(2).max(1);
        if !self.loose {
            self.top = self.top.clamp((cur.line + 1).saturating_sub(self.rows), cur.line);
        }
        self.top = self.top.min(lines - 1);
        let cx = x_of(&self.buf.lines()[cur.line].text, cur.col);
        if cx < self.left {
            // Sığıyorsa satır başı da görünsün.
            self.left = if cx < r.w { 0 } else { cx - 8 };
        } else if cx >= self.left + r.w {
            self.left = cx + 8 - r.w.min(8 + cx);
        }
        let betik = crate::arkheos::betik_mi(&self.path);
        let changed = self.buf.take_changed();
        self.states.truncate(changed.saturating_add(1));
        if self.states.is_empty() {
            self.states.push(renk::State::default());
        }
        for i in self.states.len() - 1..(self.top).min(lines) {
            let mut st = self.states[i];
            boya(betik, &mut st, &self.buf.lines()[i].text, &mut self.kinds);
            self.states.push(st);
        }

        let row = |y: usize| (r.y + y) * cols() + r.x..(r.y + y) * cols() + r.x + r.w;
        let mark = if self.buf.modified() { '*' } else { ' ' };
        bar(&mut cells[row(0)], &format!(" {mark} {}", self.path), bg, fg);
        let at = format!(" {}:{} / {lines} satır ", cur.line + 1, cur.col + 1);
        let from = r.w.saturating_sub(at.chars().count());
        bar(&mut cells[row(0)][from..], &at, bg, fg);

        let sel = self.buf.selection();
        let inside = |p: Pos| sel.is_some_and(|(a, b)| a <= p && p < b);
        for y in 0..self.rows {
            let out = &mut cells[row(y + 1)];
            out.fill(Cell { ch: b' ', fg, bg });
            let line = self.top + y;
            let Some(l) = self.buf.lines().get(line) else { continue };
            let mut st = self.states[line];
            boya(betik, &mut st, &l.text, &mut self.kinds);
            if self.states.len() == line + 1 {
                self.states.push(st);
            }
            let mut x = 0;
            // Seçilen satır sonu bir hücre olarak görünür.
            for (col, c) in l.text.iter().chain([&' ']).enumerate() {
                let w = width(*c, x);
                let ink = paint(self.kinds.get(col).copied().unwrap_or(Kind::Plain), theme);
                let ch = if *c == '\t' { b' ' } else { glyph(*c) };
                let cell = match inside(Pos { line, col }) {
                    true => Cell { ch, fg: bg, bg: fg },
                    false => Cell { ch, fg: ink, bg },
                };
                for x in (x..x + w).filter(|x| (self.left..self.left + r.w).contains(x)) {
                    out[x - self.left] = cell;
                }
                x += w;
                if x >= self.left + r.w {
                    break;
                }
            }
        }

        let last: String = self.needle.iter().collect();
        let foot = match self.ask {
            Ask::Find if last.is_empty() => format!(" Ara: {}", self.input),
            Ask::Find => format!(" Ara [{last}]: {}", self.input),
            Ask::Line => format!(" Satır: {}", self.input),
            Ask::Quit => " Değişiklikler kaydedilmedi.  K Kaydet  A At ve çık  V Vazgeç".into(),
            Ask::None if self.msg.is_empty() => format!(" {KEYS}"),
            Ask::None => format!(" {}", self.msg),
        };
        let (f, b) = if self.bad { (15, 4) } else { (bg, fg) };
        bar(&mut cells[row(r.h - 1)], &foot, f, b);
        if self.ask == Ask::None {
            // Görünmeyen imleç pencerenin dışına düşer, çizilmez.
            let y = cur.line.checked_sub(self.top).filter(|y| *y < self.rows);
            (r.x + cx - self.left, y.map_or(usize::MAX, |y| r.y + 1 + y))
        } else {
            (r.x + foot.chars().count().min(r.w - 1), r.y + r.h - 1)
        }
    }
}

fn free() -> usize {
    heap::HEAP.total() - heap::HEAP.used()
}

/// Editör penceresinin görevi; dönünce pencere kapanır.
pub fn run(mut ed: Ed) {
    let (mut dirty, mut dragged) = (true, 0);
    loop {
        let now = arch::ticks();
        let w = pencere::cur();
        w.take_break(); // editörde kesilecek program yok
        if let Some(r) = w.report.take() {
            ed.loose = false;
            ed.result(r);
            dirty = true;
        }
        if core::mem::take(&mut w.ask_close) {
            if !ed.buf.modified() {
                return;
            }
            (ed.ask, dirty) = (Ask::Quit, true);
        }
        while let Some(k) = w.keys.pop_front() {
            // Tuştan hemen sonra imleç görünür.
            (dirty, w.blink) = (true, now);
            match ed.key(k, CLIP.get()) {
                Act::None => {}
                Act::Exit => return,
                Act::Run if ed.save() => {
                    let r = if ed
                        .path
                        .rsplit_once('.')
                        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("dd"))
                    {
                        pencere::document_reload(&ed.path)
                    } else {
                        pencere::run_program(&ed.path)
                    };
                    if let Err(e) = r {
                        ed.warn(&e);
                    }
                }
                Act::Run => {}
            }
        }
        let by = w.take_wheel();
        if by != 0 {
            ed.wheel(by);
            dirty = true;
        }
        let r = Rect { x: 0, y: 0, w: w.con.w, h: w.con.h };
        let held = w.buttons & 1 != 0;
        let click = w.click.take();
        if click.is_some() || held && now - dragged >= 40 {
            let (x, y) = click.unwrap_or_else(|| w.mouse_cell());
            ed.mouse(x, y, click.is_some(), r);
            ed.loose = false;
            (dirty, w.blink, dragged) = (true, now, now);
        }
        if core::mem::take(&mut w.resized) | core::mem::take(&mut dirty) {
            w.view.cursor = Some(ed.draw(&mut w.view.cells, r, w.con.theme));
            w.unsaved = ed.buf.modified();
        }
        gorev::sleep_until(if held { now + 40 } else { u64::MAX });
    }
}
