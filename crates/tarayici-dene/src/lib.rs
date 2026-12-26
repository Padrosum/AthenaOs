//! Tarayici.HC için sahte çekirdek ortamı (ağ, çizim, klavye, fare, pencere).
use holyp::host::HostFn;
use holyp::{Error, Result, Value, Vm};
use hstd::hal::{Hal, Mem};
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::rc::Rc;
use std::sync::{Mutex, Once};

pub const SHIFT: u32 = 1 << 24;
pub const CTRL: u32 = 1 << 25;
pub const ALT: u32 = 1 << 26;
pub const SPECIAL: u32 = 0x1F_0000;
pub const KEY_UP: u32 = SPECIAL + 0x48;
pub const KEY_DOWN: u32 = SPECIAL + 0x50;
pub const KEY_LEFT: u32 = SPECIAL + 0x4B;
pub const KEY_RIGHT: u32 = SPECIAL + 0x4D;
pub const KEY_HOME: u32 = SPECIAL + 0x47;
pub const KEY_END: u32 = SPECIAL + 0x4F;
pub const KEY_PGUP: u32 = SPECIAL + 0x49;
pub const KEY_PGDN: u32 = SPECIAL + 0x51;
pub const KEY_DEL: u32 = SPECIAL + 0x53;
pub const KEY_F3: u32 = SPECIAL + 0x3D;
pub const KEY_F5: u32 = SPECIAL + 0x3F;
pub const KEY_F6: u32 = SPECIAL + 0x40;
pub const KEY_ESC: u32 = 27;
pub const KEY_ENTER: u32 = 10;
pub const KEY_BS: u32 = 8;
pub const KEY_TAB: u32 = 9;

#[derive(Clone, Debug)]
pub struct PrintRec {
    pub x: i64,
    pub y: i64,
    pub text: String,
    pub color: i64,
}

#[derive(Clone, Debug)]
pub struct RectRec {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    pub color: i64,
}

#[derive(Clone, Debug)]
pub struct LineRec {
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
    pub color: i64,
}

#[derive(Clone, Debug, Default)]
pub struct FrameSnap {
    pub prints: Vec<PrintRec>,
    pub rects: Vec<RectRec>,
    pub lines: Vec<LineRec>,
    pub title: String,
    pub win_w: i64,
    pub win_h: i64,
}

impl FrameSnap {
    /// Ekrandaki tüm GrPrint yazılarını satır sırasıyla birleştirir.
    pub fn all_text(&self) -> String {
        let mut s = String::new();
        for p in &self.prints {
            s.push_str(&p.text);
            s.push('\n');
        }
        s
    }

    /// Belirli bir yazıyı içeren ilk GrPrint kaydını bulur.
    pub fn find_text(&self, needle: &str) -> Option<&PrintRec> {
        self.prints.iter().find(|p| p.text.contains(needle))
    }

    /// İçerik alanındaki (y >= 16 ve y < win_h - 14) yazıları döner.
    pub fn content_prints(&self) -> Vec<&PrintRec> {
        self.prints
            .iter()
            .filter(|p| p.y >= 16 && p.y < self.win_h - 14)
            .collect()
    }
}

#[derive(Clone, Debug)]
pub struct FakeResp {
    pub status: i64,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub final_url: Option<String>,
    pub err: Option<String>,
    /// Kaç HttpState yoklamasından sonra tamamlanacağı (0 = ilk yoklamada biter).
    pub delay_polls: usize,
    /// Eğer doluysa bu adrese yönlendirir (HttpOpen içinde en çok 10 kez).
    pub redirect_to: Option<String>,
}

impl FakeResp {
    pub fn html(body: impl Into<Vec<u8>>) -> Self {
        Self {
            status: 200,
            headers: vec![("content-type".into(), "text/html; charset=utf-8".into())],
            body: body.into(),
            final_url: None,
            err: None,
            delay_polls: 0,
            redirect_to: None,
        }
    }

    pub fn text(body: impl Into<Vec<u8>>) -> Self {
        Self {
            status: 200,
            headers: vec![("content-type".into(), "text/plain; charset=utf-8".into())],
            body: body.into(),
            final_url: None,
            err: None,
            delay_polls: 0,
            redirect_to: None,
        }
    }

    pub fn binary(ctype: &str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status: 200,
            headers: vec![("content-type".into(), ctype.into())],
            body: body.into(),
            final_url: None,
            err: None,
            delay_polls: 0,
            redirect_to: None,
        }
    }

    pub fn redirect(target: &str) -> Self {
        Self {
            status: 302,
            headers: vec![("location".into(), target.into())],
            body: Vec::new(),
            final_url: None,
            err: None,
            delay_polls: 0,
            redirect_to: Some(target.into()),
        }
    }

    pub fn status_html(status: i64, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            headers: vec![("content-type".into(), "text/html; charset=utf-8".into())],
            body: body.into(),
            final_url: None,
            err: None,
            delay_polls: 0,
            redirect_to: None,
        }
    }

    pub fn error(msg: &str) -> Self {
        Self {
            status: 0,
            headers: Vec::new(),
            body: Vec::new(),
            final_url: None,
            err: Some(msg.into()),
            delay_polls: 0,
            redirect_to: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ReqLog {
    pub url: String,
    pub body: String,
    pub content_type: String,
    pub cancelled: bool,
}

#[derive(Clone, Debug)]
struct HttpSlot {
    log_idx: usize,
    final_url: String,
    resp: FakeResp,
    polls: usize,
    done: bool,
    failed: bool,
}

#[derive(Clone, Debug)]
pub enum Action {
    Key(u32),
    Text(String),
    MouseMove(i64, i64),
    /// Tekerlek adımı, aşağı artı.
    Wheel(i64),
    MouseDown(i64, i64, i64),
    MouseUp(i64, i64),
    Click(i64, i64),
    Resize(i64, i64),
    WaitTicks(usize),
}

type DynHandler = Box<dyn Fn(&str, &str, &str) -> Option<FakeResp> + Send>;

pub struct MockEnv {
    pub win_w: i64,
    pub win_h: i64,
    pub title: String,
    pub ticks: i64,
    pub ms_x: i64,
    pub ms_y: i64,
    pub ms_btn: i64,
    pub ms_wheel: i64,
    pub keys: VecDeque<u32>,
    pub script: VecDeque<Action>,
    pub cur_frame: FrameSnap,
    pub flips: Vec<FrameSnap>,
    pub pages: HashMap<String, FakeResp>,
    pub handler: Option<DynHandler>,
    pub requests: Vec<ReqLog>,
    pub win_opens: Vec<(String, String)>,
    slots: [Option<HttpSlot>; 8],
    pub max_steps: usize,
    pub sleep_count: usize,
    pub interrupted: bool,
    pub net_up: bool,
    pub live_bytes_log: Vec<usize>,
}

impl Default for MockEnv {
    fn default() -> Self {
        Self {
            win_w: 640,
            win_h: 480,
            title: String::from("Uçbirim"),
            ticks: 1000,
            ms_x: 0,
            ms_y: 0,
            ms_btn: 0,
            ms_wheel: 0,
            keys: VecDeque::new(),
            script: VecDeque::new(),
            cur_frame: FrameSnap {
                win_w: 640,
                win_h: 480,
                ..Default::default()
            },
            flips: Vec::new(),
            pages: HashMap::new(),
            handler: None,
            requests: Vec::new(),
            win_opens: Vec::new(),
            slots: Default::default(),
            max_steps: 20_000,
            sleep_count: 0,
            interrupted: false,
            net_up: true,
            live_bytes_log: Vec::new(),
        }
    }
}

impl MockEnv {
    pub fn add_page(&mut self, url: &str, resp: FakeResp) {
        self.pages.insert(url.into(), resp);
    }

    pub fn push_key(&mut self, k: u32) {
        self.script.push_back(Action::Key(k));
    }

    pub fn push_text(&mut self, s: &str) {
        self.script.push_back(Action::Text(s.into()));
    }

    pub fn push_click(&mut self, x: i64, y: i64) {
        self.script.push_back(Action::Click(x, y));
    }

    pub fn push_resize(&mut self, w: i64, h: i64) {
        self.script.push_back(Action::Resize(w, h));
    }

    pub fn push_wait(&mut self, n: usize) {
        self.script.push_back(Action::WaitTicks(n));
    }

    pub fn open_http_count(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    pub fn last_frame(&self) -> Option<&FrameSnap> {
        self.flips.last()
    }

    fn advance_script(&mut self) {
        if !self.keys.is_empty() {
            return;
        }
        // Bir bekleme sayacı varsa azalt.
        if let Some(Action::WaitTicks(n)) = self.script.front_mut() {
            if *n > 0 {
                *n -= 1;
                return;
            }
            self.script.pop_front();
        }
        let Some(act) = self.script.pop_front() else {
            return;
        };
        match act {
            Action::Key(k) => self.keys.push_back(k),
            Action::Text(s) => {
                for ch in s.chars() {
                    self.keys.push_back(ch as u32);
                }
            }
            Action::Wheel(n) => self.ms_wheel += n,
            Action::MouseMove(x, y) => {
                self.ms_x = x;
                self.ms_y = y;
            }
            Action::MouseDown(x, y, b) => {
                self.ms_x = x;
                self.ms_y = y;
                self.ms_btn = b;
            }
            Action::MouseUp(x, y) => {
                self.ms_x = x;
                self.ms_y = y;
                self.ms_btn = 0;
            }
            Action::Click(x, y) => {
                self.ms_x = x;
                self.ms_y = y;
                self.ms_btn = 1;
                // Bir sonraki karede bırak.
                self.script.push_front(Action::MouseUp(x, y));
            }
            Action::Resize(w, h) => {
                self.win_w = w;
                self.win_h = h;
            }
            Action::WaitTicks(n) => {
                if n > 0 {
                    self.script.push_front(Action::WaitTicks(n - 1));
                }
            }
        }
    }

    fn resolve_http(&self, url: &str, body: &str, ctype: &str) -> (String, FakeResp) {
        let mut cur = strip_fragment(url).to_string();
        let mut cur_body = body.to_string();
        let mut cur_ct = ctype.to_string();
        for _ in 0..10 {
            let r = self
                .handler
                .as_ref()
                .and_then(|h| h(&cur, &cur_body, &cur_ct))
                .or_else(|| self.pages.get(&cur).cloned())
                .unwrap_or_else(|| FakeResp::status_html(404, b"<h1>404 Bulunamadi</h1>".to_vec()));
            if let Some(ref target) = r.redirect_to {
                let next = url_join(&cur, target);
                if next.is_empty() {
                    return (cur, FakeResp::error("Geçersiz yönlendirme adresi"));
                }
                cur = strip_fragment(&next).to_string();
                cur_body.clear();
                cur_ct.clear();
                continue;
            }
            let fin = r.final_url.clone().unwrap_or_else(|| cur.clone());
            return (fin, r);
        }
        (cur, FakeResp::error("Çok fazla yönlendirme"))
    }
}

static RUN_LOCK: Mutex<()> = Mutex::new(());
static ENV: Mutex<Option<MockEnv>> = Mutex::new(None);
static INIT: Once = Once::new();

fn with_env<R>(f: impl FnOnce(&mut MockEnv) -> R) -> R {
    let mut g = ENV.lock().unwrap();
    f(g.as_mut().expect("MockEnv kurulmadı"))
}

static TEST_HAL: Hal = Hal {
    write: |_| {},
    read_line: || None,
    sleep_ms: |ms| {
        with_env(|e| {
            e.ticks += ms as i64;
            e.sleep_count += 1;
            e.advance_script();
            if e.sleep_count > e.max_steps {
                e.interrupted = true;
            }
        });
    },
    now_ms: || with_env(|e| e.ticks),
    interrupted: || with_env(|e| e.interrupted),
    mem: || Mem { free: 1 << 30, largest: 1 << 30, total: 1 << 30 },
    cwd: String::new,
    yigin: || usize::MAX,
};

fn int_arg(a: &[Value], i: usize) -> i64 {
    a.get(i).map_or(0, Value::as_i64)
}

fn str_arg(vm: &Vm, a: &[Value], i: usize) -> String {
    match a.get(i) {
        Some(v @ (Value::Str(_) | Value::Ptr(_))) => vm.stringify(v),
        _ => String::new(),
    }
}

macro_rules! host {
    ($($name:literal, $n:literal, $f:expr;)*) => {
        static HOST_FNS: &[HostFn] = &[$(HostFn { name: $name, arity: $n, run: $f }),*];
    };
}

host! {
    "Cls", 0, |_, _| Ok(Value::Nil);
    "GrCls", 0, |_, _| {
        with_env(|e| {
            e.cur_frame.prints.clear();
            e.cur_frame.rects.clear();
            e.cur_frame.lines.clear();
        });
        Ok(Value::Nil)
    };
    "GrPlot", 3, |_, _| Ok(Value::Nil);
    "GrLine", 5, |_, a| {
        with_env(|e| {
            e.cur_frame.lines.push(LineRec {
                x0: int_arg(a, 0),
                y0: int_arg(a, 1),
                x1: int_arg(a, 2),
                y1: int_arg(a, 3),
                color: int_arg(a, 4),
            });
        });
        Ok(Value::Nil)
    };
    "GrRect", 5, |_, a| {
        with_env(|e| {
            let x = int_arg(a, 0);
            let y = int_arg(a, 1);
            let w = int_arg(a, 2);
            let h = int_arg(a, 3);
            let color = int_arg(a, 4);
            // Tam ekran temizleme dikdörtgeni mevcut çizimleri sıfırlar.
            if x <= 0 && y <= 0 && w >= e.win_w && h >= e.win_h {
                e.cur_frame.prints.clear();
                e.cur_frame.rects.clear();
                e.cur_frame.lines.clear();
            }
            e.cur_frame.rects.push(RectRec { x, y, w, h, color });
        });
        Ok(Value::Nil)
    };
    "GrCircle", 4, |_, _| Ok(Value::Nil);
    "GrPrint", 4, |vm, a| {
        let s = str_arg(vm, a, 2);
        with_env(|e| {
            e.cur_frame.prints.push(PrintRec {
                x: int_arg(a, 0),
                y: int_arg(a, 1),
                text: s,
                color: int_arg(a, 3),
            });
        });
        Ok(Value::Nil)
    };
    "GrScroll", 2, |_, _| Ok(Value::Nil);
    "GrPeek", 2, |_, _| Ok(Value::I64(-1));
    "GrFlip", 0, |vm, _| {
        let live = vm.heap_live_bytes();
        with_env(|e| {
            e.cur_frame.title = e.title.clone();
            e.cur_frame.win_w = e.win_w;
            e.cur_frame.win_h = e.win_h;
            e.flips.push(e.cur_frame.clone());
            e.live_bytes_log.push(live);
            e.advance_script();
            if e.flips.len() > e.max_steps {
                e.interrupted = true;
            }
        });
        Ok(Value::Nil)
    };
    "KeyGet", 0, |_, _| {
        let k = with_env(|e| {
            if e.keys.is_empty() {
                e.advance_script();
            }
            e.keys.pop_front().unwrap_or(KEY_ESC)
        });
        Ok(Value::I64(k as i64))
    };
    "KeyScan", 0, |_, _| {
        let k = with_env(|e| e.keys.pop_front().unwrap_or(0));
        Ok(Value::I64(k as i64))
    };
    "KeyEvent", 0, |_, _| Ok(Value::I64(0));
    "KeyDown", 1, |_, _| Ok(Value::Bool(false));
    "MsX", 0, |_, _| Ok(Value::I64(with_env(|e| e.ms_x)));
    "MsY", 0, |_, _| Ok(Value::I64(with_env(|e| e.ms_y)));
    "MsWheel", 0, |_, _| Ok(Value::I64(with_env(|e| core::mem::take(&mut e.ms_wheel))));
    "MsBtn", 0, |_, _| Ok(Value::I64(with_env(|e| e.ms_btn)));
    "CfgGet", 1, |_, _| Ok(Value::I64(0));
    "WinW", 0, |_, _| Ok(Value::I64(with_env(|e| e.win_w)));
    "WinH", 0, |_, _| Ok(Value::I64(with_env(|e| e.win_h)));
    "WinTitle", 1, |vm, a| {
        let t: String = str_arg(vm, a, 0).chars().filter(|c| *c >= ' ').take(80).collect();
        with_env(|e| e.title = t);
        Ok(Value::Nil)
    };
    "WinMax", 1, |_, _| Ok(Value::Nil);
    "WinOpen", 2, |vm, a| {
        let src = str_arg(vm, a, 0);
        let title = str_arg(vm, a, 1);
        let id = with_env(|e| {
            e.win_opens.push((src, title));
            e.win_opens.len() as i64
        });
        Ok(Value::I64(id))
    };
    "Ticks", 0, |_, _| Ok(Value::I64(with_env(|e| e.ticks)));
    "MemUsed", 0, |vm, _| Ok(Value::I64(vm.heap_live_bytes() as i64));
    "MemTotal", 0, |_, _| Ok(Value::I64(64 * 1024 * 1024));
    "DskUsed", 0, |_, _| Ok(Value::I64(hstd::fs::used() as i64));
    // Ses boşlukları (Adam.HC / Ses.HC uyumluluğu için)
    "Snd", 1, |_, _| Ok(Value::Nil);
    "Sweep", 3, |_, _| Ok(Value::Nil);
    "Play", 1, |_, _| Ok(Value::Nil);
    "PlayWait", 0, |_, _| Ok(Value::Nil);
    "PlayStop", 0, |_, _| Ok(Value::Nil);
    "Playing", 0, |_, _| Ok(Value::Bool(false));
    "Tempo", 1, |_, _| Ok(Value::Nil);
    "Mute", 1, |_, _| Ok(Value::Nil);
    // Ağ sözleşmesi
    "NetUp", 0, |_, _| Ok(Value::I64(with_env(|e| i64::from(e.net_up))));
    "NetInfo", 0, |vm, _| vm.intern_str("Kart: sahte\nAdres: 10.0.2.15\n");
    "HttpOpen", 3, |vm, a| {
        let url = str_arg(vm, a, 0);
        let body = str_arg(vm, a, 1);
        let ctype = str_arg(vm, a, 2);
        let ctype = if !body.is_empty() && ctype.is_empty() {
            "application/x-www-form-urlencoded".to_string()
        } else {
            ctype
        };
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Err(Error::msg("HttpOpen: yalnız http:// ve https:// desteklenir"));
        }
        let id = with_env(|e| {
            let Some(slot_i) = e.slots.iter().position(|s| s.is_none()) else {
                return -1;
            };
            let log_idx = e.requests.len();
            e.requests.push(ReqLog {
                url: url.clone(),
                body: body.clone(),
                content_type: ctype.clone(),
                cancelled: false,
            });
            let (final_url, resp) = e.resolve_http(&url, &body, &ctype);
            e.slots[slot_i] = Some(HttpSlot {
                log_idx,
                final_url,
                resp,
                polls: 0,
                done: false,
                failed: false,
            });
            slot_i as i64
        });
        Ok(Value::I64(id))
    };
    "HttpState", 1, |_, a| {
        let id = int_arg(a, 0);
        let st = with_env(|e| {
            let Some(Some(slot)) = e.slots.get_mut(id as usize) else {
                return -1;
            };
            if slot.done {
                return 1;
            }
            if slot.failed {
                return -1;
            }
            if slot.polls < slot.resp.delay_polls {
                slot.polls += 1;
                return 0;
            }
            if slot.resp.err.is_some() {
                slot.failed = true;
                -1
            } else {
                slot.done = true;
                1
            }
        });
        Ok(Value::I64(st))
    };
    "HttpGot", 1, |_, a| {
        let id = int_arg(a, 0);
        let got = with_env(|e| {
            let Some(Some(slot)) = e.slots.get(id as usize) else {
                return 0;
            };
            if slot.done {
                slot.resp.body.len() as i64
            } else if slot.resp.delay_polls == 0 {
                0
            } else {
                ((slot.resp.body.len() * slot.polls) / slot.resp.delay_polls) as i64
            }
        });
        Ok(Value::I64(got))
    };
    "HttpStatus", 1, |_, a| {
        let id = int_arg(a, 0);
        let st = with_env(|e| {
            let Some(Some(slot)) = e.slots.get(id as usize) else {
                return 0;
            };
            if slot.done || slot.polls > 0 { slot.resp.status } else { 0 }
        });
        Ok(Value::I64(st))
    };
    "HttpUrl", 1, |vm, a| {
        let id = int_arg(a, 0);
        let u = with_env(|e| {
            e.slots
                .get(id as usize)
                .and_then(|s| s.as_ref())
                .map(|s| s.final_url.clone())
                .unwrap_or_default()
        });
        vm.intern_str(&u)
    };
    "HttpHead", 2, |vm, a| {
        let id = int_arg(a, 0);
        let want = str_arg(vm, a, 1);
        let val = with_env(|e| {
            e.slots
                .get(id as usize)
                .and_then(|s| s.as_ref())
                .and_then(|s| {
                    s.resp
                        .headers
                        .iter()
                        .find(|(k, _)| k.eq_ignore_ascii_case(&want))
                        .map(|(_, v)| v.clone())
                })
                .unwrap_or_default()
        });
        vm.intern_str(&val)
    };
    "HttpBody", 1, |vm, a| {
        let id = int_arg(a, 0);
        let bytes = with_env(|e| {
            e.slots
                .get(id as usize)
                .and_then(|s| s.as_ref())
                .map(|s| {
                    let is_text = s
                        .resp
                        .headers
                        .iter()
                        .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
                        .map(|(_, v)| v.to_ascii_lowercase().starts_with("text/"))
                        .unwrap_or(false);
                    if is_text {
                        s.resp.body.iter().map(|&b| if b == 0 { b' ' } else { b }).collect()
                    } else {
                        s.resp.body.clone()
                    }
                })
                .unwrap_or_default()
        });
        vm.alloc_bytes(&bytes)
    };
    "HttpLen", 1, |_, a| {
        let id = int_arg(a, 0);
        let n = with_env(|e| {
            e.slots
                .get(id as usize)
                .and_then(|s| s.as_ref())
                .map(|s| s.resp.body.len() as i64)
                .unwrap_or(0)
        });
        Ok(Value::I64(n))
    };
    "HttpErr", 1, |vm, a| {
        let id = int_arg(a, 0);
        let msg = with_env(|e| {
            e.slots
                .get(id as usize)
                .and_then(|s| s.as_ref())
                .and_then(|s| s.resp.err.clone())
                .unwrap_or_default()
        });
        vm.intern_str(&msg)
    };
    "HttpClose", 1, |_, a| {
        let id = int_arg(a, 0);
        with_env(|e| {
            if let Some(slot_opt) = e.slots.get_mut(id as usize)
                && let Some(slot) = slot_opt.take()
            {
                if !slot.done && !slot.failed {
                    e.requests[slot.log_idx].cancelled = true;
                }
            }
        });
        Ok(Value::Nil)
    };
    "UrlJoin", 2, |vm, a| {
        let base = str_arg(vm, a, 0);
        let rel = str_arg(vm, a, 1);
        vm.intern_str(&url_join(&base, &rel))
    };
    "UrlEnc", 1, |vm, a| {
        let txt = str_arg(vm, a, 0);
        vm.intern_str(&url_enc(&txt))
    };
}

fn strip_fragment(u: &str) -> &str {
    u.split('#').next().unwrap_or(u)
}

/// RFC 3986 göreli adres birleştirme (yalnız http/https).
pub fn url_join(base: &str, rel: &str) -> String {
    let rel = rel.trim();
    if rel.is_empty() {
        return if base.starts_with("http://") || base.starts_with("https://") {
            base.to_string()
        } else {
            String::new()
        };
    }
    if let Some(colon) = rel.find(':') {
        let sch = &rel[..colon];
        if !sch.is_empty()
            && sch.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.')
            && !rel[..colon].contains('/')
            && !rel[..colon].contains('?')
            && !rel[..colon].contains('#')
        {
            let lo = sch.to_ascii_lowercase();
            if lo == "http" || lo == "https" {
                return format!("{lo}:{}", &rel[colon + 1..]);
            }
            return String::new();
        }
    }
    let Some((b_scheme, b_rest)) = base.split_once("://") else {
        return String::new();
    };
    let b_scheme_lo = b_scheme.to_ascii_lowercase();
    if b_scheme_lo != "http" && b_scheme_lo != "https" {
        return String::new();
    }
    if let Some(after) = rel.strip_prefix("//") {
        return format!("{b_scheme_lo}://{after}");
    }
    let (b_no_frag, _) = b_rest.split_once('#').unwrap_or((b_rest, ""));
    let (b_no_query, b_query) = b_no_frag.split_once('?').unwrap_or((b_no_frag, ""));
    let (b_auth, b_path) = match b_no_query.find('/') {
        Some(i) => (&b_no_query[..i], &b_no_query[i..]),
        None => (b_no_query, "/"),
    };
    if rel.starts_with('#') {
        return if b_query.is_empty() {
            format!("{b_scheme_lo}://{b_auth}{b_path}{rel}")
        } else {
            format!("{b_scheme_lo}://{b_auth}{b_path}?{b_query}{rel}")
        };
    }
    if rel.starts_with('?') {
        return format!("{b_scheme_lo}://{b_auth}{b_path}{rel}");
    }
    let (r_path_q, r_frag) = match rel.find('#') {
        Some(i) => (&rel[..i], Some(&rel[i..])),
        None => (rel, None),
    };
    let (r_path, r_query) = match r_path_q.find('?') {
        Some(i) => (&r_path_q[..i], Some(&r_path_q[i..])),
        None => (r_path_q, None),
    };
    let merged = if r_path.starts_with('/') {
        r_path.to_string()
    } else {
        let dir = match b_path.rfind('/') {
            Some(i) => &b_path[..=i],
            None => "/",
        };
        format!("{dir}{r_path}")
    };
    let norm = remove_dot_segments(&merged);
    let mut out = format!("{b_scheme_lo}://{b_auth}{norm}");
    if let Some(q) = r_query {
        out.push_str(q);
    }
    if let Some(f) = r_frag {
        out.push_str(f);
    }
    out
}

fn remove_dot_segments(path: &str) -> String {
    let mut segs: Vec<&str> = Vec::new();
    let trailing_slash = path.ends_with('/') || path.ends_with("/.") || path.ends_with("/..");
    for p in path.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                segs.pop();
            }
            other => segs.push(other),
        }
    }
    let mut out = String::from("/");
    out.push_str(&segs.join("/"));
    if trailing_slash && !out.ends_with('/') {
        out.push('/');
    }
    out
}

pub fn url_enc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for &b in text.as_bytes() {
        match b {
            b' ' => out.push('+'),
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                use std::fmt::Write;
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

fn init_once() {
    INIT.call_once(|| {
        hstd::hal::set(&TEST_HAL);
        holyp::host::register(HOST_FNS);
    });
}

fn load_dir_into_fs(real_dir: &Path, vfs_dir: &str) {
    if !vfs_dir.is_empty() && !hstd::fs::is_dir(vfs_dir) {
        let _ = hstd::fs::create_dir(vfs_dir);
    }
    let Ok(entries) = std::fs::read_dir(real_dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let target = if vfs_dir.is_empty() {
            format!("/{name}")
        } else {
            format!("{vfs_dir}/{name}")
        };
        if p.is_dir() {
            load_dir_into_fs(&p, &target);
        } else if let Ok(data) = std::fs::read(&p) {
            hstd::fs::write(&target, data).expect("RAM diske yazılamadı");
        }
    }
}

pub struct RunResult {
    pub env: MockEnv,
    pub stdout: String,
    pub live_blocks: usize,
    pub live_bytes: usize,
    pub elapsed: std::time::Duration,
}

/// Gerçek `disk/` dosyalarını RAM diske yükler, verilen HolyP kaynağını `MockEnv` ile çalıştırır.
pub fn run_browser(env: MockEnv, init_src: &str) -> Result<RunResult> {
    let _guard = RUN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    init_once();

    // disk/ içeriğini tazele ve /Home'u hazırla.
    let disk_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../disk");
    load_dir_into_fs(&disk_root, "");
    if !hstd::fs::is_dir("/Home") {
        let _ = hstd::fs::create_dir("/Home");
    }

    *ENV.lock().unwrap() = Some(env);

    let full_src = format!("{init_src}\n#include \"/Demo/Tarayici.HC\"\n");
    let prog = holyp::parse_source(&full_src, "<test>")?;
    let compiled = holyp::compile_program(&prog)?;
    let mut vm = Vm::new_capture();
    vm.load_compiled(&compiled);
    vm.set_script_args(&[])?;
    let t0 = std::time::Instant::now();
    let res = vm.run_function(Rc::clone(&compiled.script));
    let elapsed = t0.elapsed();

    let out_env = ENV.lock().unwrap().take().unwrap();
    let stdout = vm.captured.clone();
    let live_blocks = vm.heap_live_blocks();
    let live_bytes = vm.heap_live_bytes();

    match res {
        Ok(_) => Ok(RunResult {
            env: out_env,
            stdout,
            live_blocks,
            live_bytes,
            elapsed,
        }),
        Err(e) if e.message == holyp::EXIT_MSG => Ok(RunResult {
            env: out_env,
            stdout,
            live_blocks,
            live_bytes,
            elapsed,
        }),
        Err(e) => Err(e),
    }
}

/// `Adam.HC` oturumunda bir ifade çalıştırır (ör. `Web("...")` sınamak için).
pub fn run_adam(env: MockEnv, src: &str) -> Result<RunResult> {
    let _guard = RUN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    init_once();

    let disk_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../disk");
    load_dir_into_fs(&disk_root, "");
    if !hstd::fs::is_dir("/Home") {
        let _ = hstd::fs::create_dir("/Home");
    }

    *ENV.lock().unwrap() = Some(env);

    let mut repl = holyp::ReplSession::new_capture();
    repl.eval("#include \"/Adam.HC\"")?;
    let t0 = std::time::Instant::now();
    let eval_res = repl.eval(src);
    let elapsed = t0.elapsed();

    let out_env = ENV.lock().unwrap().take().unwrap();
    let live_blocks = repl.vm().heap_live_blocks();
    let live_bytes = repl.vm().heap_live_bytes();

    match eval_res {
        Ok(o) => Ok(RunResult {
            env: out_env,
            stdout: o.stdout,
            live_blocks,
            live_bytes,
            elapsed,
        }),
        Err(e) => Err(e),
    }
}
