//! Pencere yöneticisi ve zamanlayıcı döngüsü.
//!
//! Her pencerenin bir görevi vardır. Odak hep en üstteki penceredir; tuşlar ve fare düğmeleri
//! yalnız ona gider, odağı yitiren pencere basılı her tuş için bir bırakma olayı alır.
//!
//! Tam pencere tek pencereli günlerdeki gibi görünür: metni çerçevenin içindedir, `Gr*` ise bütün
//! ekrana (640x480, sol üst 0,0) çizer. Küçük pencerede hem metin hem çizim çerçevenin içinden
//! başlar. Çizim katmanı hep 640x480'dir, küçük pencere sol üstünden sığanı gösterir.
//!
//! `Gr*` katmana, ekran ise `front`tan çizilir: `GrFlip` kullanan programın yarım karesi görünmez.
use crate::belge::{self, Belge};
use crate::ed::{self, Ed};
use crate::gfx::{self, BAR, BAR_TEXT, COLS, Cell, GROUND, Layer, NO_LAYER, Placed, ROWS, TEXT, glyph};
use crate::global::Global;
use crate::gorev::{self, Task};
use crate::kbd::{self, Input};
use crate::{arch, con, heap, net, ses};
use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

pub const MAX: usize = 8;
const MIN_W: usize = 16;
const MIN_H: usize = 6;
/// Durum çubuğundaki düğmeler ve sütunları.
const SETTINGS: &str = " Ayarlar ";
const SETTINGS_AT: usize = NAME_AT - 10;
const HELP: &str = " Yardım ";
const HELP_AT: usize = KEYS_AT - 9;
const KEYS: &str = " Kısayollar ";
const KEYS_AT: usize = SETTINGS_AT - 13;
const NAME: &str = " AthenaOs ";
const NAME_AT: usize = COLS - NAME.len();
/// Yeni pencereden sonra boş kalması gereken bellek.
const SPARE: usize = 8 << 20;
/// Okunmamış tuş ve olay sınırı.
const QUEUE: usize = 256;
const EV_UP: u16 = 256;
const FRAME_MS: u64 = 16;
/// `GrFlip`ler arasında en az bu kadar beklenir; ekran zaten 60 Hz.
const FLIP_MS: u64 = 8;
/// Metin seçimi sürüklenirken kenar dışında ilk kaydırma gecikmesi ve adımı (ms).
const SEL_SCROLL_DELAY: u64 = 150;
const SEL_SCROLL_MS: u64 = 50;

/// Hücre cinsinden alan.
#[derive(Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

const FULL: Rect = Rect { x: 0, y: 1, w: COLS, h: ROWS - 1 };
const LEFT: Rect = Rect { w: COLS / 2, ..FULL };
const RIGHT: Rect = Rect { x: COLS / 2, ..LEFT };

impl Rect {
    fn has(&self, x: usize, y: usize) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }
    fn inside(&self) -> Rect {
        Rect { x: self.x + 1, y: self.y + 1, w: self.w - 2, h: self.h - 2 }
    }
}

/// Pencerenin ekrana çıkacak metni; satırlar `COLS` aralıklıdır.
pub struct View {
    pub cells: Vec<Cell>,
    pub cursor: Option<(usize, usize)>,
}

/// F5 ile çalışan programın sonucu.
pub type Outcome = Result<(), holyp::Error>;

pub struct Win {
    pub id: u32,
    pub title: String,
    rect: Rect,
    full: bool,
    /// Yanına pencere açılsın diye yarıya çekildi; tek kalınca yeniden büyür.
    shrunk: bool,
    pub con: con::Con,
    pub view: View,
    pub layer: Layer,
    front: Layer,
    /// Kare zamanını `GrFlip` (ya da editör) belirler.
    pub manual: bool,
    pub keys: VecDeque<u32>,
    events: VecDeque<u16>,
    down: [bool; 256],
    /// Basması `events`e giren, bırakması beklenen tuşlar.
    told: [bool; 256],
    pub buttons: u8,
    /// Son basmanın metin hücresi; kısa tıklama da kaçmasın diye saklanır.
    pub click: Option<(usize, usize)>,
    /// Orta düğmeyle kabuk satırına yapıştırma isteği.
    pub paste_req: bool,
    brk: bool,
    closing: bool,
    /// İmlecin yanıp sönmesi bu andan sayılır.
    pub blink: u64,
    /// Editörde açık dosya. Editör kapanmadan önce sorar: `ask_close`.
    pub doc: Option<String>,
    /// Belge penceresinde açık dosya ve dışarıdan gelen (yeniden yükle, çapa) isteği.
    pub belge: Option<String>,
    pub belge_req: Option<(bool, Option<String>)>,
    pub ask_close: bool,
    pub resized: bool,
    pub unsaved: bool,
    /// Editöre: F5 ile çalışan programın sonucu.
    pub report: Option<Outcome>,
    /// F5 penceresinde: hangi editörün ve sıradaki iş.
    runner_of: Option<u32>,
    pub job: Option<String>,
    /// `cd` ile seçilen klasör; kök için boş. Yeni pencere açanınkini alır.
    pub cwd: String,
    task: Task,
}

struct Drag {
    id: u32,
    part: Part,
    /// Tutulan hücrenin pencereye göre yeri ve tutulduğu andaki fare hücresi.
    dx: usize,
    dy: usize,
    from: (usize, usize),
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Inside,
    Close,
    Title,
    Edge { left: bool, right: bool, bottom: bool },
}

struct SelDrag {
    id: u32,
    anchor: (usize, usize),
    size: (usize, usize),
    /// Fare basıldığı hücreden ayrıldı mı? (Düz tıklama seçimi temizler.)
    moved: bool,
    /// Fare pencere üstü/altına çıktığı an; içerideyken 0.
    edge_since: u64,
    /// En son otomatik kaydırma anı.
    scrolled: u64,
}

struct Mouse {
    buttons: u8,
    /// Düğme basılıyken olayların gittiği pencere.
    grab: Option<u32>,
    drag: Option<Drag>,
    sel: Option<SelDrag>,
}

/// Alttan üste; sonuncusu odaktadır. Pencereler kutuda durur, sıra değişince yerleri değişmez.
#[allow(clippy::vec_box)]
static WINS: Global<Vec<Box<Win>>> = Global::new(Vec::new());
/// Çalışan görevin penceresi, zamanlayıcıdayken odaktaki.
static CUR: Global<*mut Win> = Global::new(null_mut());
static MOUSE: Global<Mouse> = Global::new(Mouse { buttons: 0, grab: None, drag: None, sel: None });
/// Durum çubuğunda kısa süre görünen ileti.
static NOTICE: Global<(String, u64)> = Global::new((String::new(), 0));
static LAST_DRAW: AtomicU64 = AtomicU64::new(0);
static FLIP: AtomicBool = AtomicBool::new(false);

/// Çalışan görevin penceresi. Başvuru, sırayı bırakabilen çağrının öte yanına taşınmaz.
pub fn cur() -> &'static mut Win {
    unsafe { &mut **CUR.get() }
}

pub fn find(id: u32) -> Option<&'static mut Win> {
    WINS.get().iter_mut().find(|w| w.id == id).map(|w| &mut **w)
}

fn top() -> &'static mut Win {
    WINS.get().last_mut().expect("pencere yok")
}

impl Win {
    pub fn break_pending(&self) -> bool {
        self.brk || self.closing
    }
    /// Kapanan pencerede hep `true`: program kesmeyi yakalayıp sürdüremez.
    pub fn take_break(&mut self) -> bool {
        core::mem::take(&mut self.brk) || self.closing
    }
    pub fn closing(&self) -> bool {
        self.closing
    }
    /// Görev bekliyorsa uyandırır; bekleyen her döngü nedenini kendi denetler.
    fn wake(&mut self) {
        if self.task.wake != 0 {
            self.task.wake = 1;
        }
    }

    fn frame(&self) -> Rect {
        if self.full { FULL } else { self.rect }
    }
    /// Çizim katmanının sol üst hücresi.
    fn origin(&self) -> (usize, usize) {
        let r = self.rect.inside();
        if self.full { (0, 0) } else { (r.x, r.y) }
    }
    /// Programın çizebildiği görünür alan, piksel.
    pub fn size(&self) -> (usize, usize) {
        let r = self.rect.inside();
        if self.full { (gfx::W, gfx::H) } else { (r.w * 8, r.h * 8) }
    }
    /// Fare, `Gr*` koordinatlarında; pencere dışındaysa da 640x480 içinde kalır.
    pub fn mouse(&self) -> (i64, i64) {
        let (x, y) = self.origin();
        let at = |v: i32, o: usize, max: usize| (v as i64 - o as i64 * 8).clamp(0, max as i64 - 1);
        (
            at(kbd::MOUSE_X.load(Relaxed), x, gfx::W),
            at(kbd::MOUSE_Y.load(Relaxed), y, gfx::H),
        )
    }
    /// Farenin metin hücresi; üstte ve solda 0'da kalır.
    pub fn mouse_cell(&self) -> (usize, usize) {
        let (r, (x, y)) = (self.frame().inside(), mouse_cell());
        (x.saturating_sub(r.x), y.saturating_sub(r.y))
    }

    /// Uçbirim metin seçimi yalnız çizim katmanı boş olan uçbirim pencerelerinde geçerlidir;
    /// çizim yapan programlar fareyi kendileri kullanır. Çizimsiz programlara da `MsBtn`
    /// düğmeleri eskisi gibi iletilir.
    fn can_select(&self) -> bool {
        self.doc.is_none() && self.belge.is_none() && !self.layer.used && !self.front.used
    }

    /// Boyut değişince; metin çizerken yeniden sarılır.
    fn layout(&mut self) {
        let r = self.frame().inside();
        if (self.con.w, self.con.h) != (r.w, r.h) {
            self.con.sel = None;
        }
        (self.con.w, self.con.h) = (r.w, r.h);
        self.resized = true;
        self.wake();
    }

    /// Metnin ve çizimin şimdiki halini ekrana çıkacak kopyaya alır.
    pub fn snapshot(&mut self) {
        if self.doc.is_some() || self.belge.is_some() {
            return;
        }
        if self.layer.used {
            self.con.sel = None;
        }
        self.con.render(&mut self.view);
        self.front.used = self.layer.used;
        if self.layer.used {
            self.front.px.copy_from_slice(&self.layer.px);
        }
    }

    fn key(&mut self, ix: usize, press: bool, repeat: bool, key: u32) {
        if !press {
            self.release(ix);
        } else if repeat && !self.down[ix] {
            return; // başka penceredeyken basılmıştı
        } else {
            self.down[ix] = true;
            if !self.told[ix] && self.events.len() < QUEUE {
                self.told[ix] = true;
                self.events.push_back(ix as u16);
            }
            if key != 0 && self.keys.len() < QUEUE {
                self.keys.push_back(key);
            }
        }
        self.wake();
    }
    fn release(&mut self, ix: usize) {
        self.down[ix] = false;
        if core::mem::take(&mut self.told[ix]) {
            self.events.push_back(ix as u16 | EV_UP);
        }
    }
    /// Odak gidince hiçbir şey basılı kalmaz.
    fn blur(&mut self) {
        (0..256).for_each(|ix| self.release(ix));
        self.buttons = 0;
        self.wake();
    }
    pub fn next_event(&mut self) -> u16 {
        self.events.pop_front().unwrap_or(0)
    }
    pub fn is_down(&self, ix: i64) -> bool {
        usize::try_from(ix).ok().and_then(|i| self.down.get(i)).is_some_and(|d| *d)
    }

    /// `alone`: başka pencere yok. Tek ve tam pencerenin çerçevesinde [X] yoktur.
    fn hit(&self, x: usize, y: usize, alone: bool) -> Part {
        // Tam pencerede çizim çerçeveyi de örter.
        if self.full && self.front.used {
            return Part::Inside;
        }
        let r = self.frame();
        let (left, right) = (x == r.x, x == r.x + r.w - 1);
        let bottom = y == r.y + r.h - 1;
        if y == r.y {
            let close = !(alone && self.full) && (r.x + r.w - 4..r.x + r.w - 1).contains(&x);
            if close { Part::Close } else { Part::Title }
        } else if (left || right || bottom) && !self.full {
            Part::Edge { left, right, bottom }
        } else {
            Part::Inside
        }
    }

    fn paint(&self, g: &mut gfx::Gfx, index: u8, focus: bool, alone: bool) {
        let r = self.frame();
        let (fg, bg) = self.con.theme;
        let line = if focus { ['╔', '╗', '╚', '╝', '═', '║'] } else { ['┌', '┐', '└', '┘', '─', '│'] };
        let [tl, tr, bl, br, hor, ver] = line.map(|c| Cell { ch: glyph(c), fg, bg });
        let inner = r.inside();
        for y in 0..r.h {
            let at = (r.y + y) * COLS + r.x;
            let (a, m, b) = match y {
                0 => (tl, hor, tr),
                _ if y == r.h - 1 => (bl, hor, br),
                _ => (ver, hor, ver),
            };
            let row = &mut g.cells[at..at + r.w];
            row[0] = a;
            row[r.w - 1] = b;
            if y == 0 || y == r.h - 1 {
                row[1..r.w - 1].fill(m);
            } else {
                row[1..r.w - 1].copy_from_slice(&self.view.cells[(y - 1) * COLS..][..inner.w]);
            }
            let owner = &mut g.owner[at..at + r.w];
            owner.fill(NO_LAYER);
            if self.front.used && !self.full && y > 0 && y < r.h - 1 {
                owner[1..r.w - 1].fill(index);
            }
        }
        if self.full && self.front.used {
            g.owner.fill(index);
        }
        let mut title = format!(" {} ", self.title);
        if self.con.scroll > 0 {
            title = format!(" {} (-{}) ", self.title, self.con.scroll);
        }
        let title: String = title.chars().take(r.w - 8).collect();
        let (f, b) = if focus { (bg, fg) } else { (fg, bg) };
        g.text(r.x + 3, r.y, &title, f, b);
        if !(alone && self.full) {
            g.text(r.x + r.w - 4, r.y, "[X]", fg, bg);
        }
    }
}

// ------------------------------------------------------------ Açma, kapama

/// Yeni pencerenin yeri: `Full` açanın yerini alır, `Beside` onu yarıya çekip yanına oturur.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Full,
    Beside,
}

/// Açanın karşı yarısı; orası tam o boyda doluysa birer kademe aşağısı.
fn beside(r: Rect) -> Rect {
    let mut to = if r.x + r.w / 2 < COLS / 2 { RIGHT } else { LEFT };
    while to.h > MIN_H + 2 && WINS.get().iter().any(|w| !w.full && w.rect == to) {
        (to.y, to.h) = (to.y + 2, to.h - 2);
    }
    to
}

/// Pencereyi, içinde `body` çalışan bir görevle açar. `draws`: çizim katmanı da olsun.
fn open(title: &str, place: Place, draws: bool, body: Box<dyn FnOnce()>) -> Result<&'static mut Win, String> {
    static NEXT_ID: AtomicU64 = AtomicU64::new(1);
    let full = || String::from("Pencere için bellek yetmiyor");
    if WINS.get().len() >= MAX {
        return Err(format!("En çok {MAX} pencere açılabilir"));
    }
    if heap::HEAP.free() < SPARE + gorev::STACK {
        return Err(full());
    }
    let layer = || if draws { Layer::new() } else { Some(Layer::empty()) };
    let (layer, front) = layer().zip(layer()).ok_or_else(full)?;
    let task = Task::new(body).ok_or_else(full)?;
    let mut w = Win {
        id: NEXT_ID.fetch_add(1, Relaxed) as u32,
        title: title.into(),
        rect: LEFT,
        full: true,
        shrunk: false,
        con: con::Con::new((TEXT, GROUND)),
        view: View { cells: vec![Cell { ch: b' ', fg: TEXT, bg: GROUND }; COLS * ROWS], cursor: None },
        layer,
        front,
        manual: false,
        keys: VecDeque::new(),
        events: VecDeque::new(),
        down: [false; 256],
        told: [false; 256],
        buttons: 0,
        click: None,
        paste_req: false,
        brk: false,
        closing: false,
        blink: 0,
        doc: None,
        belge: None,
        belge_req: None,
        ask_close: false,
        resized: false,
        unsaved: false,
        report: None,
        runner_of: None,
        job: None,
        cwd: String::new(),
        task,
    };
    let mut at = 0;
    if !WINS.get().is_empty() {
        let me = cur();
        if me.full && place == Place::Beside {
            (me.full, me.rect, me.shrunk) = (false, LEFT, true);
            me.layout();
        }
        w.con = con::Con::new(me.con.theme);
        w.cwd = me.cwd.clone();
        w.full = me.full;
        w.rect = beside(me.rect);
        // Arkadaki programın açtığı pencere odağı kapmaz.
        let front = me.id == top().id;
        at = WINS.get().len() - !front as usize;
        if front {
            top().blur();
        }
    }
    w.layout();
    let wins = WINS.get();
    wins.insert(at, Box::new(w));
    if CUR.get().is_null() {
        *CUR.get() = &raw mut *wins[at];
    }
    Ok(&mut *wins[at])
}

/// Uçbirim açar; `first` boş değilse ilk komut odur.
pub fn terminal(first: String, title: &str) -> Result<u32, String> {
    let title = if title.is_empty() { "Uçbirim" } else { title };
    let body = Box::new(move || crate::shell(first));
    open(title, Place::Beside, true, body).map(|w| w.id)
}

/// Dosyayı editörde açar; zaten açıksa o pencereyi öne alır.
pub fn editor(path: &str) -> Result<(), String> {
    let path = ed::full_path(path);
    if let Some(w) = WINS.get().iter().find(|w| w.doc.as_ref() == Some(&path)) {
        raise(w.id);
        return Ok(());
    }
    let ed = Ed::open(&path)?;
    let w = open("Editör", Place::Full, false, Box::new(move || ed::run(ed)))?;
    w.doc = Some(path);
    w.manual = true;
    Ok(())
}

/// Belgeyi kendi penceresinde açar; bu yol zaten bir belge penceresinde açıksa öne alır.
pub fn document(path: &str, anchor: Option<&str>) -> Result<(), String> {
    let path = belge::full_path(path);
    if let Some(w) = WINS.get().iter_mut().find(|w| w.belge.as_ref() == Some(&path) && !w.closing) {
        let id = w.id;
        if let Some(a) = anchor {
            let reload = w.belge_req.as_ref().is_some_and(|r| r.0);
            w.belge_req = Some((reload, Some(a.into())));
            w.wake();
        }
        arch::serial(&format!("[Belge] öne alındı: {path}\n"));
        raise(id);
        return Ok(());
    }
    let b = Belge::open(&path, anchor)?;
    let w = open(&path, Place::Full, false, Box::new(move || belge::run(b)))?;
    w.belge = Some(path);
    w.manual = true;
    Ok(())
}

/// Ayarlar penceresini açar; zaten açıksa öne alır.
pub fn settings() {
    const TITLE: &str = "Ayarlar";
    if let Some(w) = WINS.get().iter().find(|w| w.title == TITLE && !w.closing) {
        raise(w.id);
    } else if let Err(e) = open(TITLE, Place::Beside, true, Box::new(crate::settings)) {
        notice(&e);
    }
}

fn shortcuts() {
    if let Err(e) = document("/Doc/Kisayol.DD", None) {
        notice(&e);
    }
}

/// Editörün F5'i: `.DD` dosyası açıksa o belge penceresini yeniden yükleyip öne alır, değilse açar.
pub fn document_reload(path: &str) -> Result<(), String> {
    let path = belge::full_path(path);
    if let Some(w) = WINS.get().iter_mut().find(|w| w.belge.as_ref() == Some(&path) && !w.closing) {
        let id = w.id;
        w.belge_req = Some((true, None));
        w.wake();
        arch::serial(&format!("[Belge] öne alındı: {path}\n"));
        raise(id);
        return Ok(());
    }
    document(&path, None)
}

/// F5: editörün çalıştırma penceresinde `path`i çalıştırır; pencere duruyorsa onu yeniden kullanır,
/// içindeki program sürüyorsa keser.
pub fn run_program(path: &str) -> Result<(), String> {
    let me = cur().id;
    let w = match WINS.get().iter_mut().find(|w| w.runner_of == Some(me) && !w.closing) {
        Some(w) => {
            w.brk = true;
            w.wake();
            w
        }
        None => open("Program", Place::Full, true, Box::new(crate::runner))?,
    };
    w.runner_of = Some(me);
    w.job = Some(path.into());
    raise(w.id);
    Ok(())
}

/// Çalıştırma penceresinden: sonucu editöre iletir.
pub fn report(r: Outcome) {
    if let Some(e) = cur().runner_of.and_then(find) {
        e.report = Some(r);
        e.wake();
    }
}

/// Çalıştırma penceresi kapanırken odak bizdeyse editöre döner.
pub fn back_to_editor() {
    if cur().id == top().id
        && let Some(id) = cur().runner_of
    {
        raise(id);
    }
}

/// Öne alır ve odaklar.
pub fn raise(id: u32) {
    let wins = WINS.get();
    if let Some(i) = wins.iter().position(|w| w.id == id)
        && i + 1 < wins.len()
    {
        wins.last_mut().unwrap().blur();
        wins[i..].rotate_left(1);
        let m = MOUSE.get();
        m.grab = None;
        m.sel = None;
    }
}

/// Programı Ctrl+Alt+C yolundan durdurur, sonra pencere kapanır. Editör önce kendisi sorar.
pub fn close(id: u32) -> bool {
    let Some(w) = find(id) else { return false };
    if w.doc.is_some() {
        w.ask_close = true;
        w.wake();
        raise(id);
    } else {
        w.closing = true;
        w.wake();
    }
    true
}

/// Tam pencere ile küçük hali arasında geçer.
pub fn set_full(w: &mut Win, on: bool) {
    if w.full != on {
        w.full = on;
        w.layout();
    }
}

/// Kaydedilmemiş metni olan editör var mı?
pub fn unsaved() -> bool {
    WINS.get().iter().any(|w| w.unsaved)
}

/// Görev listesi, `TaskRep` için.
pub fn list() -> String {
    let mut out = String::from("  No      ms  Yığın  Durum     Pencere\n");
    let (me, focus) = (cur().id, top().id);
    let mut wins: Vec<_> = WINS.get().iter().collect();
    wins.sort_by_key(|w| w.id);
    for w in wins {
        let state = if w.id == me || w.task.wake == 0 { "çalışıyor" } else { "bekliyor " };
        out += &format!(
            "{} {:<2} {:>7} {:>4}KB  {state} {}{}\n",
            if w.id == focus { '*' } else { ' ' },
            w.id,
            arch::tsc_us(w.task.cpu) / 1000,
            w.task.stack_used().div_ceil(1024),
            w.title,
            w.doc.as_ref().map_or(String::new(), |d| format!(" {d}")),
        );
    }
    out
}

pub fn notice(s: &str) {
    arch::serial(&format!("[Pencere] {s}\n"));
    *NOTICE.get() = (s.to_string(), arch::ticks() + 4000);
}

// ------------------------------------------------------------------- Girdi

/// Pencere kısayolu ise işler. Yeri klavye düzenine bağlı olmayan tarama kodlarıdır.
fn shortcut(ix: usize, key: u32, repeat: bool) -> bool {
    let (shift, ctrl, alt) =
        (key & kbd::SHIFT != 0, key & kbd::CTRL != 0, key & kbd::ALT != 0);
    let id = top().id;
    match ix {
        0x0F if alt && !repeat => {
            // En alttaki öne gelir; böylece yinelendikçe hepsi dolaşılır.
            let first = WINS.get()[0].id;
            raise(first);
        }
        0x2E if ctrl && alt && !repeat => {
            top().brk = true;
            top().wake();
        }
        0x14 if ctrl && alt && !repeat => {
            if let Err(e) = terminal(String::new(), "") {
                notice(&e);
            }
        }
        0x2D if ctrl && alt && !repeat => _ = close(id),
        0x21 if ctrl && alt && !repeat => {
            let w = top();
            set_full(w, !w.full);
        }
        0x25 if ctrl && alt && !repeat => shortcuts(),
        0x0F if alt => {}
        0x2E | 0x14 | 0x2D | 0x21 | 0x25 if ctrl && alt => {}
        0x2E if ctrl && !alt && top().can_select() && (shift || top().con.has_selection()) => {
            if !repeat
                && let Some(part) = top().con.copy_selection()
                && !ed::set_clip(part)
            {
                notice("Bellek yetmiyor");
            }
        }
        _ => return false,
    }
    true
}

fn mouse_cell() -> (usize, usize) {
    let v = |a: &core::sync::atomic::AtomicI32| a.load(Relaxed).max(0) as usize / 8;
    (v(&kbd::MOUSE_X), v(&kbd::MOUSE_Y))
}

fn mouse_buttons(px: usize, py: usize, b: u8) {
    // `raise`, `drag_to` ve `sel_drag` da MOUSE'a bakar; başvuru her seferinde yeniden alınır.
    let was = core::mem::replace(&mut MOUSE.get().buttons, b);
    if b & 1 == 0 {
        sel_drag(px / 8, py / 8, arch::ticks());
        MOUSE.get().sel = None;
    }
    if b == 0 {
        drag_to(px / 8, py / 8);
        MOUSE.get().drag = None;
    }
    if was == 0 && b != 0 {
        let (x, y) = (px / 8, py / 8);
        // Tam ekran çizen programın altında çubuk görünmez.
        let bar = y == 0 && !(top().full && top().front.used);
        if bar && (SETTINGS_AT..NAME_AT - 1).contains(&x) {
            settings();
            return;
        }
        if bar && (KEYS_AT..SETTINGS_AT - 1).contains(&x) {
            shortcuts();
            return;
        }
        if bar && (HELP_AT..KEYS_AT - 1).contains(&x) {
            if let Err(e) = document("/Doc/Baslangic.DD", None) {
                notice(&e);
            }
            return;
        }
        let hit = |w: &&Box<Win>| w.frame().has(x, y) || w.full && w.front.used;
        let Some(id) = WINS.get().iter().rev().find(hit).map(|w| w.id) else { return };
        raise(id);
        let alone = WINS.get().len() == 1;
        let w = top();
        match w.hit(x, y, alone) {
            Part::Inside => {
                let r = w.frame().inside();
                let (vx, vy) = (x.saturating_sub(r.x), y.saturating_sub(r.y));
                w.click = Some((vx, vy));
                let can_sel = w.can_select();
                if can_sel && b & 1 != 0 {
                    let anchor = w.con.pos_at(vx, vy);
                    let size = (w.con.w, w.con.h);
                    w.con.sel = None;
                    MOUSE.get().sel = Some(SelDrag {
                        id,
                        anchor,
                        size,
                        moved: false,
                        edge_since: 0,
                        scrolled: 0,
                    });
                } else if can_sel && b & 4 != 0 && w.con.reading {
                    w.paste_req = true;
                }
                MOUSE.get().grab = Some(id);
            }
            Part::Close if b & 1 != 0 => _ = close(id),
            part if b & 1 != 0 => {
                let r = w.frame();
                MOUSE.get().drag = Some(Drag { id, part, dx: x - r.x, dy: y - r.y, from: (x, y) });
            }
            _ => {}
        }
    }
    if let Some(w) = MOUSE.get().grab.and_then(find) {
        w.buttons = b;
        w.wake();
    }
    if b == 0 {
        MOUSE.get().grab = None;
    }
}

/// Süren uçbirim metin seçimini fare hücresine uydurur; pencere üstü/altı kaydırır.
fn sel_drag(sx: usize, sy: usize, now: u64) {
    let sel = &mut MOUSE.get().sel;
    let Some(d) = sel.as_mut() else { return };
    let Some(w) = find(d.id) else {
        *sel = None;
        return;
    };
    if !w.can_select() || (w.con.w, w.con.h) != d.size {
        *sel = None;
        return;
    }
    let r = w.frame().inside();
    let above = sy < r.y;
    let below = sy >= r.y + r.h;
    if above || below {
        if d.edge_since == 0 {
            d.edge_since = now;
        } else if now.saturating_sub(d.edge_since) >= SEL_SCROLL_DELAY
            && (d.scrolled == 0 || now.saturating_sub(d.scrolled) >= SEL_SCROLL_MS)
        {
            if above {
                let max = w.con.max_scroll();
                if w.con.scroll < max {
                    w.con.scroll += 1;
                }
            } else if w.con.scroll > 0 {
                w.con.scroll -= 1;
            }
            d.scrolled = now;
            d.moved = true;
        }
    } else {
        d.edge_since = 0;
    }
    let vx = sx.saturating_sub(r.x).min(r.w.saturating_sub(1));
    let vy = sy.saturating_sub(r.y).min(r.h.saturating_sub(1));
    let cur = w.con.pos_at(vx, vy);
    if cur != d.anchor {
        d.moved = true;
    }
    if d.moved {
        w.con.sel = Some((d.anchor, cur));
    }
}

/// Süren taşıma ya da boyutlandırmayı fare hücresine uydurur.
fn drag_to(x: usize, y: usize) {
    let Some(d) = &mut MOUSE.get().drag else { return };
    let Some(w) = find(d.id) else { return };
    if w.full {
        if (x, y) == d.from {
            return;
        }
        // Tam pencere başlığından çekilince küçülür, fare başlıkta kalır.
        w.full = false;
        d.dx = d.dx.min(w.rect.w / 2);
        w.layout();
    }
    let mut r = w.rect;
    match d.part {
        Part::Title => {
            r.x = x.saturating_sub(d.dx).min(COLS - r.w);
            r.y = y.saturating_sub(d.dy).clamp(1, ROWS - r.h);
        }
        Part::Edge { left, right, bottom } => {
            let end = r.x + r.w;
            if left {
                r.x = x.min(end - MIN_W);
                r.w = end - r.x;
            }
            if right {
                r.w = (x + 1).saturating_sub(r.x).max(MIN_W).min(COLS - r.x);
            }
            if bottom {
                r.h = (y + 1).saturating_sub(r.y).max(MIN_H).min(ROWS - r.y);
            }
        }
        _ => {}
    }
    if r != w.rect {
        w.rect = r;
        w.layout();
    }
}

fn input() {
    while let Some(i) = kbd::next() {
        match i {
            Input::Key { ix, press, repeat, key } => {
                if !(press && shortcut(ix, key, repeat)) {
                    top().key(ix, press, repeat, key);
                }
            }
            Input::Mouse { x, y, buttons } => mouse_buttons(x, y, buttons),
        }
    }
    let (x, y) = mouse_cell();
    drag_to(x, y);
    sel_drag(x, y, arch::ticks());
}

// ------------------------------------------------------------------- Ekran

fn status(now: u64) -> String {
    let (s, until) = NOTICE.get();
    if now < *until {
        return format!(" {s}");
    }
    let clock = con::clock();
    format!(
        " {}  {} MB  {}{}",
        &clock[..clock.len() - 3], // saniyesiz
        heap::HEAP.used() >> 20,
        if kbd::LAYOUT_US.load(Relaxed) { "US" } else { "TR" },
        if ses::playing() { "  ♪" } else { "" },
    )
}

/// Pencereleri alttan üste birleştirip ekrana basar.
pub fn draw() {
    let now = arch::ticks();
    LAST_DRAW.store(now, Relaxed);
    FLIP.store(false, Relaxed);
    let (wins, g) = (WINS.get(), gfx::get());
    let last = wins.len() - 1;
    g.owner.fill(NO_LAYER);
    g.cells.fill(Cell { ch: glyph('░'), fg: TEXT, bg: GROUND });
    g.text(0, 0, &format!("{:<COLS$}", status(now)), BAR_TEXT, BAR);
    let quiet = now >= NOTICE.get().1; // bildirim bütün çubuğu kullanır
    if quiet {
        g.text(HELP_AT, 0, HELP, BAR, BAR_TEXT);
        g.text(KEYS_AT, 0, KEYS, BAR, BAR_TEXT);
        g.text(SETTINGS_AT, 0, SETTINGS, BAR, BAR_TEXT);
        g.text(NAME_AT, 0, NAME, BAR_TEXT, BAR);
    }
    // En üstteki tam pencerenin altındakiler görünmez.
    let base = wins.iter().rposition(|w| w.full).unwrap_or(0);
    for (i, w) in wins.iter_mut().enumerate().skip(base) {
        if !w.manual {
            w.snapshot();
        }
        w.paint(g, i as u8, i == last, last == 0);
    }
    let w = &wins[last];
    let r = w.frame().inside();
    g.cursor = w.view.cursor.filter(|(x, y)| *x < r.w && *y < r.h).map(|(x, y)| (r.x + x, r.y + y));
    let layers: Vec<_> = wins
        .iter()
        .map(|w| {
            let (col, row) = w.origin();
            Placed { px: &w.front.px, col, row }
        })
        .collect();
    g.present(now.saturating_sub(w.blink) / 400 % 2 == 0, &layers);
}

/// `GrFlip`: bu andan sonra kare zamanını program belirler.
pub fn flip() {
    let w = cur();
    w.manual = true;
    w.snapshot();
    FLIP.store(true, Relaxed);
    gorev::sleep_until(0);
}

// ------------------------------------------------------------- Zamanlayıcı

/// Çekirdeğin ilk yığınında, zamanlayıcı döngüsünden önce ilk uçbirimi kurar.
pub fn init() {
    first_terminal();
}

fn first_terminal() {
    if let Err(e) = terminal(String::new(), "") {
        panic!("{e}");
    }
}

/// Sıradaki görev: önce zamanı gelen uyuyanlar, sonra hesap yapanlar sırayla. Hesap yapan odaktaki
/// pencere iki sıradan birini alır; arkadakiler çoğaldıkça oyun yavaşlamasın.
fn pick(now: u64, last: u32) -> Option<&'static mut Win> {
    let due = WINS.get().iter().filter(|w| (1..=now).contains(&w.task.wake));
    if let Some(id) = due.min_by_key(|w| w.task.wake).map(|w| w.id) {
        return find(id);
    }
    let focus = top().id;
    let turn = |id: u32| match id == focus {
        true if last != focus => 0,
        true => 2,
        false => 1,
    };
    static ROUND: AtomicU64 = AtomicU64::new(0);
    let round = ROUND.load(Relaxed) as u32;
    let ready = WINS.get().iter_mut().filter(|w| w.task.wake == 0);
    let w = ready.min_by_key(|w| (turn(w.id), w.id <= round, w.id))?;
    if w.id != focus {
        ROUND.store(w.id as u64, Relaxed);
    }
    Some(w)
}

/// Zamanlayıcının sırayı geri istediği en yakın an: uyanacak pencere ya da ekran karesi.
fn next(now: u64) -> u64 {
    let wait = if FLIP.load(Relaxed) { FLIP_MS } else { FRAME_MS };
    let sleeping = WINS.get().iter().map(|w| w.task.wake).filter(|t| *t > now);
    sleeping.min().unwrap_or(u64::MAX).min(LAST_DRAW.load(Relaxed) + wait)
}

/// Çekirdeğin ana döngüsü; görevler sırayı hep buraya bırakır.
pub fn run() -> ! {
    let mut last = 0;
    loop {
        let now = arch::ticks();
        hstd::kalici::tick(now);
        crate::xhci::tick();
        input();
        let since = now - LAST_DRAW.load(Relaxed);
        let flip = FLIP.load(Relaxed);
        if since >= FRAME_MS || flip && since >= FLIP_MS {
            draw();
        }
        // Ağ görevleri bir vuruşluk dilim alır: arkada inen dosya oyunu yavaşlatmasın.
        let now = arch::ticks();
        let busy = net::istemci::tur(now, next(now).min(now + 1));
        let now = arch::ticks();
        let Some(w) = pick(now, last) else {
            net::yigin::baslat();
            if !busy {
                arch::idle();
            }
            continue;
        };
        let next = next(now);
        last = w.id;
        *CUR.get() = w;
        gorev::resume(&raw mut w.task, next);
        if find(last).is_some_and(|w| w.task.done) {
            remove(last);
        }
        *CUR.get() = top();
    }
}

fn remove(id: u32) {
    ses::stop_of(id);
    net::istemci::kapat_pencerenin(id, 0);
    let wins = WINS.get();
    wins.retain(|w| w.id != id);
    if let [w] = &mut wins[..]
        && w.shrunk
        && w.rect == LEFT
    {
        set_full(w, true);
    }
    if wins.is_empty() {
        *CUR.get() = null_mut();
        first_terminal();
    }
}
