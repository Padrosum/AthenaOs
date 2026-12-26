//! pvim.HC için konak test ortamı: sahte çekirdek işlevleri, kaydedilen ekran ve betiklenebilir
//! klavye/fare/zaman/boyut olayları.
use holyp::host::HostFn;
use holyp::{Value, Vm};
use hstd::hal::{Hal, Mem};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::{Mutex, Once};

pub const SHIFT: i64 = 1 << 24;
pub const CTRL: i64 = 1 << 25;
pub const ALT: i64 = 1 << 26;
pub const SPECIAL: i64 = 0x1F_0000;
pub const UP: i64 = SPECIAL + 0x48;
pub const DOWN: i64 = SPECIAL + 0x50;
pub const LEFT: i64 = SPECIAL + 0x4B;
pub const RIGHT: i64 = SPECIAL + 0x4D;
pub const HOME: i64 = SPECIAL + 0x47;
pub const END: i64 = SPECIAL + 0x4F;
pub const PGUP: i64 = SPECIAL + 0x49;
pub const PGDN: i64 = SPECIAL + 0x51;
pub const DEL: i64 = SPECIAL + 0x53;
pub const ESC: i64 = 27;
pub const BS: i64 = 8;
pub const TAB: i64 = 9;
pub const ENTER: i64 = 10;

pub fn ctrl(c: char) -> i64 {
    (c as i64) | CTRL
}

#[derive(Clone, Debug)]
pub enum Event {
    Key(i64),
    Mouse { x: i64, y: i64, btn: i64 },
    Resize { w: i64, h: i64 },
    AdvanceMs(i64),
    SetMem(usize),
    /// Bir sonraki boş döngüde programı kes (çökme / beklenmedik kapanma benzetimi)
    Abort,
}

#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub ch: char,
    pub fg: u8,
    pub bg: u8,
}

impl Default for Cell {
    fn default() -> Self {
        Self { ch: ' ', fg: 16, bg: 17 }
    }
}

pub struct Screen {
    pub w: usize,
    pub h: usize,
    pub cells: Vec<Cell>,
    pub rects: Vec<(i64, i64, i64, i64, u8)>,
    pub flips: usize,
}

impl Screen {
    pub fn new() -> Self {
        Self {
            w: 80,
            h: 60,
            cells: vec![Cell::default(); 80 * 60],
            rects: Vec::new(),
            flips: 0,
        }
    }

    pub fn clear(&mut self) {
        self.cells.fill(Cell::default());
        self.rects.clear();
    }

    pub fn rect(&mut self, x: i64, y: i64, w: i64, h: i64, c: u8) {
        self.rects.push((x, y, w, h, c));
        // Tam hücreleri boya (ince 2px ekleme imleci hücre zeminini silmez)
        if w >= 8 && h >= 8 {
            let x0 = (x.max(0) / 8) as usize;
            let y0 = (y.max(0) / 8) as usize;
            let x1 = (((x + w).max(0) + 7) / 8).min(80) as usize;
            let y1 = (((y + h).max(0) + 7) / 8).min(60) as usize;
            for r in y0..y1 {
                for col in x0..x1 {
                    self.cells[r * 80 + col] = Cell { ch: ' ', fg: c, bg: c };
                }
            }
        }
    }

    pub fn print(&mut self, x: i64, y: i64, s: &str, c: u8) {
        if x < 0 || y < 0 {
            return;
        }
        let row = (y / 8) as usize;
        let col0 = (x / 8) as usize;
        if row >= 60 {
            return;
        }
        for (i, ch) in s.chars().enumerate() {
            let col = col0 + i;
            if col >= 80 {
                break;
            }
            let cell = &mut self.cells[row * 80 + col];
            cell.ch = ch;
            cell.fg = c;
        }
    }

    pub fn row_text(&self, row: usize) -> String {
        let mut s = String::new();
        if row < 60 {
            for col in 0..self.w.min(80) {
                s.push(self.cells[row * 80 + col].ch);
            }
        }
        s.trim_end().to_string()
    }

    pub fn all_text(&self) -> String {
        (0..self.h.min(60)).map(|r| self.row_text(r)).collect::<Vec<_>>().join("\n")
    }
}

pub struct MockState {
    pub events: VecDeque<Event>,
    pub screen: Screen,
    pub last_flipped: Screen,
    pub ms_x: i64,
    pub ms_y: i64,
    pub ms_btn: i64,
    pub ms_wheel: i64,
    pub ticks: i64,
    pub win_w: i64,
    pub win_h: i64,
    pub win_max: bool,
    pub title: String,
    pub cwd: String,
    pub theme: i64,
    pub docs_opened: Vec<String>,
    pub wins_opened: Vec<(String, String)>,
    pub killed: Vec<i64>,
    pub idle_sleeps: usize,
    pub abort_now: bool,
    pub mem_free: usize,
}

impl MockState {
    pub fn new() -> Self {
        Self {
            events: VecDeque::new(),
            screen: Screen::new(),
            last_flipped: Screen::new(),
            ms_x: 0,
            ms_y: 0,
            ms_btn: 0,
            ms_wheel: 0,
            ticks: 1000,
            win_w: 640,
            win_h: 480,
            win_max: false,
            title: String::new(),
            cwd: String::new(),
            theme: 0,
            docs_opened: Vec::new(),
            wins_opened: Vec::new(),
            killed: Vec::new(),
            idle_sleeps: 0,
            abort_now: false,
            mem_free: 512 << 20,
        }
    }

    fn pump_non_key(&mut self) {
        while let Some(ev) = self.events.front() {
            match ev {
                Event::Key(_) => break,
                Event::Mouse { x, y, btn } => {
                    self.ms_x = *x;
                    self.ms_y = *y;
                    self.ms_btn = *btn;
                    self.events.pop_front();
                    // Bir döngü turu fare olayını görsün diye dur
                    break;
                }
                Event::Resize { w, h } => {
                    self.win_w = *w;
                    self.win_h = *h;
                    self.screen.w = (*w as usize / 8).max(1);
                    self.screen.h = (*h as usize / 8).max(1);
                    self.events.pop_front();
                    break;
                }
                Event::AdvanceMs(ms) => {
                    self.ticks += *ms;
                    self.events.pop_front();
                    break;
                }
                Event::SetMem(n) => {
                    self.mem_free = *n;
                    self.events.pop_front();
                    break;
                }
                Event::Abort => {
                    self.abort_now = true;
                    self.events.pop_front();
                    break;
                }
            }
        }
    }
}

static STATE: Mutex<Option<MockState>> = Mutex::new(None);
pub static TEST_LOCK: Mutex<()> = Mutex::new(());
static INIT: Once = Once::new();

fn with_state<R>(f: impl FnOnce(&mut MockState) -> R) -> R {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.as_mut().expect("mock state not initialized"))
}

fn int(a: &[Value], i: usize) -> i64 {
    a.get(i).map_or(0, Value::as_i64)
}

fn text(vm: &Vm, a: &[Value], i: usize) -> String {
    match a.get(i) {
        Some(v @ (Value::Str(_) | Value::Ptr(_))) => vm.stringify(v),
        _ => String::new(),
    }
}

static MOCK_HAL: Hal = Hal {
    write: |_| {},
    read_line: || None,
    sleep_ms: |ms| {
        with_state(|st| {
            st.ticks += ms as i64;
            if st.events.is_empty() {
                st.idle_sleeps += 1;
                if st.idle_sleeps > 200 {
                    st.abort_now = true;
                }
            } else {
                st.idle_sleeps = 0;
                st.pump_non_key();
            }
        });
    },
    now_ms: || with_state(|st| st.ticks),
    interrupted: || with_state(|st| st.abort_now),
    mem: || {
        with_state(|st| Mem {
            free: st.mem_free,
            largest: st.mem_free,
            total: 512 << 20,
        })
    },
    cwd: || with_state(|st| st.cwd.clone()),
    yigin: || usize::MAX,
};

macro_rules! host {
    ($($name:literal, $n:literal, $f:expr;)*) => {
        static FNS: &[HostFn] = &[$(HostFn { name: $name, arity: $n, run: $f }),*];
    };
}

host! {
    "Cls", 0, |_, _| Ok(Value::Nil);
    "GrCls", 0, |_, _| { with_state(|s| s.screen.clear()); Ok(Value::Nil) };
    "GrPlot", 3, |_, _| Ok(Value::Nil);
    "GrLine", 5, |_, _| Ok(Value::Nil);
    "GrRect", 5, |_, a| {
        with_state(|s| s.screen.rect(int(a, 0), int(a, 1), int(a, 2), int(a, 3), int(a, 4) as u8));
        Ok(Value::Nil)
    };
    "GrCircle", 4, |_, _| Ok(Value::Nil);
    "GrPrint", 4, |vm, a| {
        let s = text(vm, a, 2);
        with_state(|st| st.screen.print(int(a, 0), int(a, 1), &s, int(a, 3) as u8));
        Ok(Value::Nil)
    };
    "GrScroll", 2, |_, _| Ok(Value::Nil);
    "GrPeek", 2, |_, _| Ok(Value::I64(-1));
    "GrFlip", 0, |_, _| {
        with_state(|st| {
            st.screen.flips += 1;
            st.last_flipped.w = st.screen.w;
            st.last_flipped.h = st.screen.h;
            st.last_flipped.cells.clone_from(&st.screen.cells);
            st.last_flipped.rects.clone_from(&st.screen.rects);
            st.last_flipped.flips = st.screen.flips;
        });
        Ok(Value::Nil)
    };
    "KeyScan", 0, |_, _| {
        let k = with_state(|st| {
            match st.events.front() {
                Some(Event::Key(k)) => {
                    let k = *k;
                    st.events.pop_front();
                    st.idle_sleeps = 0;
                    k
                }
                _ => 0,
            }
        });
        Ok(Value::I64(k))
    };
    "KeyGet", 0, |_, _| Ok(Value::I64(0));
    "KeyEvent", 0, |_, _| Ok(Value::I64(0));
    "KeyDown", 1, |_, _| Ok(Value::Bool(false));
    "MsX", 0, |_, _| Ok(Value::I64(with_state(|s| s.ms_x)));
    "MsY", 0, |_, _| Ok(Value::I64(with_state(|s| s.ms_y)));
    "MsWheel", 0, |_, _| Ok(Value::I64(with_state(|s| core::mem::take(&mut s.ms_wheel))));
    "MsBtn", 0, |_, _| Ok(Value::I64(with_state(|s| s.ms_btn)));
    "Ticks", 0, |_, _| Ok(Value::I64(with_state(|s| s.ticks)));
    "WinW", 0, |_, _| Ok(Value::I64(with_state(|s| s.win_w)));
    "WinH", 0, |_, _| Ok(Value::I64(with_state(|s| s.win_h)));
    "WinMax", 1, |_, a| { with_state(|s| s.win_max = int(a, 0) != 0); Ok(Value::Nil) };
    "WinTitle", 1, |vm, a| {
        let t = text(vm, a, 0);
        with_state(|s| s.title = t);
        Ok(Value::Nil)
    };
    "WinOpen", 2, |vm, a| {
        let src = text(vm, a, 0);
        let title = text(vm, a, 1);
        let id = with_state(|s| {
            s.wins_opened.push((src, title));
            (s.wins_opened.len() as i64) + 1
        });
        Ok(Value::I64(id))
    };
    "WinClose", 0, |_, _| {
        with_state(|s| s.killed.push(0));
        Ok(Value::Nil)
    };
    "DocOpen", 1, |vm, a| {
        let p = text(vm, a, 0);
        with_state(|s| s.docs_opened.push(p));
        Ok(Value::Nil)
    };
    "DirGet", 0, |vm, _| {
        let c = with_state(|s| if s.cwd.is_empty() { "/".to_string() } else { s.cwd.clone() });
        vm.alloc_bytes(c.as_bytes())
    };
    "DirSet", 1, |vm, a| {
        let to = hstd::fs::canonical(&text(vm, a, 0));
        let ok = hstd::fs::is_dir(&to);
        if ok {
            with_state(|s| s.cwd = to);
        }
        Ok(Value::Bool(ok))
    };
    "CfgGet", 1, |vm, a| {
        let k = text(vm, a, 0);
        Ok(Value::I64(if k == "tema" { with_state(|s| s.theme) } else { 0 }))
    };
    "CfgSet", 2, |_, _| Ok(Value::Nil);
    "CfgOpen", 0, |_, _| Ok(Value::Nil);
    "HomeDsk", 0, |_, _| Ok(Value::Bool(false));
    "MemUsed", 0, |_, _| Ok(Value::I64(1 << 20));
    "MemTotal", 0, |_, _| Ok(Value::I64(512 << 20));
    "ScrW", 0, |_, _| Ok(Value::I64(640));
    "ScrH", 0, |_, _| Ok(Value::I64(480));
    "ScrScale", 0, |_, _| Ok(Value::I64(1));
    "DskUsed", 0, |_, _| Ok(Value::I64(hstd::fs::used() as i64));
    "DskInfo", 0, |_, _| Ok(Value::Nil);
    "Sync", 0, |_, _| Ok(Value::Nil);
    "EdOpen", 1, |_, _| Ok(Value::Nil);
    "TaskRep", 0, |_, _| Ok(Value::Nil);
    "RsCopy", 1, |_, _| Ok(Value::I64(0));
    "Reboot", 0, |_, _| Ok(Value::Nil);
    "ShutDown", 0, |_, _| Ok(Value::Nil);
    "Snd", 1, |_, _| Ok(Value::Nil);
    "Sweep", 3, |_, _| Ok(Value::Nil);
    "Play", 1, |_, _| Ok(Value::Nil);
    "PlayWait", 0, |_, _| Ok(Value::Nil);
    "PlayStop", 0, |_, _| Ok(Value::Nil);
    "Playing", 0, |_, _| Ok(Value::Bool(false));
    "Tempo", 1, |_, _| Ok(Value::Nil);
    "Mute", 1, |_, _| Ok(Value::Nil);
    "Date", 0, |_, _| Ok(Value::Nil);
    "History", 0, |_, _| Ok(Value::Nil);
    "Color", 2, |_, _| Ok(Value::Nil);
    "KbdUS", 1, |_, _| Ok(Value::Nil);
}

pub fn reset_state() {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = Some(MockState::new());
    INIT.call_once(|| {
        hstd::hal::set(&MOCK_HAL);
        holyp::host::register(FNS);
        let _ = hstd::fs::create_dir("/Home");
        let _ = hstd::fs::create_dir("/Lib");
        let _ = hstd::fs::create_dir("/Doc");
        let disk_root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../disk");
        let pvim = std::fs::read(format!("{disk_root}/Pvim.HC")).expect("disk/Pvim.HC okunamadı");
        hstd::fs::write("/Pvim.HC", pvim).unwrap();
        let adam = std::fs::read(format!("{disk_root}/Adam.HC")).expect("disk/Adam.HC okunamadı");
        hstd::fs::write("/Adam.HC", adam).unwrap();
        let ses = std::fs::read(format!("{disk_root}/Lib/Ses.HC")).unwrap_or_default();
        hstd::fs::write("/Lib/Ses.HC", ses).unwrap();
    });
}

pub fn init_env() {
    reset_state();
    let _ = hstd::fs::remove_file("/Home/.pvim-kurtarma");
}

pub fn push_str(ev: &mut Vec<Event>, s: &str) {
    for c in s.chars() {
        let code = match c {
            '\n' => ENTER,
            '\x1b' => ESC,
            '\t' => TAB,
            '\x08' => BS,
            other => other as i64,
        };
        ev.push(Event::Key(code));
    }
}

pub struct RunResult {
    pub res: holyp::Result<Value>,
    pub screen: Screen,
    pub title: String,
    pub docs_opened: Vec<String>,
    pub killed: Vec<i64>,
    pub win_max: bool,
    pub live_blocks: usize,
    pub live_bytes: usize,
}

/// Gerçek `/Pvim.HC` kodunu derler ve verilen olaylarla çalıştırır.
pub fn run_pvim(file: &str, events: Vec<Event>) -> RunResult {
    run_pvim_with(file, events, |_| {})
}

pub fn run_pvim_with(
    file: &str,
    events: Vec<Event>,
    setup: impl FnOnce(&mut MockState),
) -> RunResult {
    reset_state();
    with_state(|st| {
        st.events = events.into();
        setup(st);
    });
    let esc_f = file.replace('\\', "\\\\").replace('"', "\\\"").replace('$', "$$");
    let src = format!("#include \"/Pvim.HC\"; PvBaslat(\"{esc_f}\");");
    let prog = holyp::parse_source(&src, "<test>").expect("Pvim.HC ayrıştırma hatası");
    let compiled = holyp::compile_program(&prog).expect("Pvim.HC derleme hatası");
    let mut vm = Vm::new_capture();
    vm.load_compiled(&compiled).unwrap();
    let _ = vm.set_script_args(&[]);
    let res = vm.run_function(Rc::clone(&compiled.script));
    let (screen, title, docs_opened, killed, win_max) = with_state(|st| {
        let mut sc = Screen::new();
        sc.w = st.last_flipped.w;
        sc.h = st.last_flipped.h;
        sc.cells = st.last_flipped.cells.clone();
        sc.rects = st.last_flipped.rects.clone();
        sc.flips = st.last_flipped.flips;
        (sc, st.title.clone(), st.docs_opened.clone(), st.killed.clone(), st.win_max)
    });
    RunResult {
        res,
        screen,
        title,
        docs_opened,
        killed,
        win_max,
        live_blocks: vm.heap_live_blocks(),
        live_bytes: vm.heap_live_bytes(),
    }
}

pub fn compile_pvim() -> holyp::Compiled {
    init_env();
    let src = "#include \"/Pvim.HC\";";
    let prog = holyp::parse_source(src, "<pvim>").expect("Pvim.HC ayrıştırma hatası");
    holyp::compile_program(&prog).expect("Pvim.HC derleme hatası")
}

pub fn read_file(path: &str) -> Vec<u8> {
    hstd::fs::read(path).unwrap_or_else(|e| panic!("okunamadı {path}: {e}"))
}

pub fn read_str(path: &str) -> String {
    String::from_utf8(read_file(path)).unwrap()
}

pub fn write_file(path: &str, data: &[u8]) {
    hstd::fs::write(path, data.to_vec()).unwrap();
}

pub fn set_mem_free(n: usize) {
    with_state(|st| st.mem_free = n);
}

pub fn with_mock_state<R>(f: impl FnOnce(&mut MockState) -> R) -> R {
    with_state(f)
}
