//! Ses modülü: arka planda çalan müzik ve efekt katmanları.
//!
//! Hoparlöre yalnız saat kesmesi ([`on_tick`]) dokunur; geri kalan her şey atomik
//! değerlere istek yazar. PC hoparlörü tek ses verir, öncelik sırası:
//! `Snd` > efekt > müzik. Alttaki katman susarken de ilerler, geri gelince yerindedir. İstenen ton
//! hem PC hoparlörüne hem ses kartına ([`crate::hda`]) gider.
//!
//! Ses bütün pencerelerin ortak malıdır. Her katmanın sahibi, onu son kullanan penceredir;
//! Ctrl+Alt+C ve pencere kapatma yalnız sahibi oldukları katmanı susturur ([`stop_of`]).
//! `PlayStop` hepsini durdurur.
use crate::arch::{inb, outb};
use crate::{hda, wav};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::*};
use hstd::F64Ext;

const LEN: usize = 4096;

/// Nota kuyruğu: her giriş `hz << 16 | ms`. Ana görev yazar, kesme okur.
struct Track {
    notes: [AtomicU32; LEN],
    head: AtomicUsize,
    tail: AtomicUsize,
    hz: AtomicU32,
    left: AtomicU32,
}

impl Track {
    const fn new() -> Self {
        Self {
            notes: [const { AtomicU32::new(0) }; LEN],
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            hz: AtomicU32::new(0),
            left: AtomicU32::new(0),
        }
    }
    fn free(&self) -> usize {
        LEN - self.head.load(Relaxed).wrapping_sub(self.tail.load(Acquire))
    }
    fn push(&self, hz: u32, ms: u32) {
        let h = self.head.load(Relaxed);
        if ms > 0 && self.free() > 0 {
            self.notes[h % LEN].store(hz.min(20_000) << 16 | ms.min(0xFFFF), Relaxed);
            self.head.store(h.wrapping_add(1), Release);
        }
    }
    fn clear(&self) {
        self.tail.store(self.head.load(Relaxed), Release);
        self.left.store(0, Relaxed);
    }
    fn busy(&self) -> bool {
        self.left.load(Relaxed) > 0 || self.free() < LEN
    }
    /// Bir milisaniye ilerler. `None` katman boş, `Some(0)` es demektir.
    fn step(&self) -> Option<u32> {
        let left = self.left.load(Relaxed);
        if left > 1 {
            self.left.store(left - 1, Relaxed);
            return Some(self.hz.load(Relaxed));
        }
        let t = self.tail.load(Relaxed);
        if t == self.head.load(Acquire) {
            self.left.store(0, Relaxed);
            return None;
        }
        let n = self.notes[t % LEN].load(Relaxed);
        self.tail.store(t.wrapping_add(1), Release);
        self.hz.store(n >> 16, Relaxed);
        self.left.store(n & 0xFFFF, Relaxed);
        Some(n >> 16)
    }
}

static MUSIC: Track = Track::new();
static FX: Track = Track::new();
static TONE: AtomicU32 = AtomicU32::new(0);
/// Sahip pencereler: ton, efekt, müzik.
static OWNER: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];

fn own(layer: usize) {
    OWNER[layer].store(crate::pencere::cur().id, Relaxed);
}
static MUTED: AtomicBool = AtomicBool::new(false);
/// Ses kartının düzeyi, yüzde. PC hoparlörünün düzeyi yoktur.
static DUZEY: AtomicU32 = AtomicU32::new(100);
static TEMPO: AtomicU32 = AtomicU32::new(150);

/// Saat kesmesinden saniyede 1000 kez çağrılır.
pub fn on_tick() {
    static NOW: AtomicU32 = AtomicU32::new(0);
    let (music, fx) = (MUSIC.step(), FX.step());
    let want = match TONE.load(Relaxed) {
        _ if MUTED.load(Relaxed) => 0,
        0 => fx.or(music).unwrap_or(0),
        hz => hz,
    };
    if NOW.swap(want, Relaxed) != want {
        speaker(want);
        hda::tone(want);
    }
    hda::on_tick();
}

/// PC hoparlörü. 20 Hz'in altı susturur.
pub fn speaker(hz: u32) {
    if hz < 20 {
        outb(0x61, inb(0x61) & !3);
        return;
    }
    let d = 1_193_182 / hz;
    outb(0x43, 0xB6);
    outb(0x42, d as u8);
    outb(0x42, (d >> 8) as u8);
    outb(0x61, inb(0x61) | 3);
}

/// Sürekli ton; 0 kapatır.
pub fn tone(hz: i64) {
    own(0);
    TONE.store(hz.clamp(0, 20_000) as u32, Relaxed);
}
pub fn stop() {
    TONE.store(0, Relaxed);
    MUSIC.clear();
    FX.clear();
    wav::dur(-1);
}
fn owns(win: u32, layer: usize) -> bool {
    OWNER[layer].load(Relaxed) == win
}
/// Pencerenin bıraktığı sürekli tonu kapatır.
pub fn tone_off_of(win: u32) {
    if owns(win, 0) {
        TONE.store(0, Relaxed);
    }
}
/// Yalnız bu pencerenin seslerini keser.
pub fn stop_of(win: u32) {
    tone_off_of(win);
    wav::dur_pencerenin(win);
    if owns(win, 1) {
        FX.clear();
    }
    if owns(win, 2) {
        MUSIC.clear();
    }
}
pub fn playing() -> bool {
    MUSIC.busy()
}
pub fn mute(on: bool) {
    MUTED.store(on, Relaxed);
}

pub fn duzey() -> i64 {
    DUZEY.load(Relaxed).into()
}
pub fn duzey_yap(n: i64) {
    DUZEY.store(n.clamp(0, 100) as u32, Relaxed);
}
/// Örneklerin çarpanı, 65536 tam. Kulak farkı oranla duyduğu için karesi alınır.
pub fn carpan() -> i32 {
    let d = DUZEY.load(Relaxed);
    (d * d * 65536 / 10_000) as i32
}

pub fn muted() -> bool {
    MUTED.load(Relaxed)
}
/// Dakikadaki dörtlük nota sayısı.
pub fn tempo(bpm: i64) {
    TEMPO.store(bpm.clamp(20, 600) as u32, Relaxed);
}

/// Efekt: `ms` boyunca `from`dan `to`ya kayan ses.
pub fn sweep(from: i64, to: i64, ms: i64) {
    let (from, to, ms) = (from.clamp(0, 20_000), to.clamp(0, 20_000), ms.clamp(0, 10_000));
    own(1);
    let steps = (ms / 5).max(1);
    for i in 0..steps {
        let hz = from + (to - from) * i / (steps - 1).max(1);
        FX.push(hz as u32, (ms * (i + 1) / steps - ms * i / steps) as u32);
    }
}

/// TempleOS nota yazımı; müzik kuyruğunun sonuna ekler.
///
/// `A`-`G` nota, `#` diyez, `b` bemol, `R` es, `0`-`9` oktav (`A4` = 440 Hz),
/// `w h q e s` birlik/ikilik/dörtlük/sekizlik/onaltılık, `t` üçleme, `.` noktalı,
/// `(` sonraki notaya bağlı, `M3/4` ölçü (yok sayılır). Oktav 4 ve dörtlük ile başlar.
pub fn play(s: &str) -> Result<(), String> {
    let beat = 60_000.0 / TEMPO.load(Relaxed) as f64;
    let (mut octave, mut len) = (4i32, 1.0f64);
    let mut tie = false;
    let mut out: Vec<(u32, u32)> = Vec::new();
    // Yuvarlama hatası birikmesin diye toplam süre üzerinden gidilir.
    let mut at = 0.0f64;
    let mut it = s.chars().enumerate().peekable();
    while let Some((i, c)) = it.next() {
        match c {
            ' ' | '\n' | '\t' => {}
            '0'..='9' => octave = c as i32 - '0' as i32,
            'w' => len = 4.0,
            'h' => len = 2.0,
            'q' => len = 1.0,
            'e' => len = 0.5,
            's' => len = 0.25,
            't' => len = len * 2.0 / 3.0,
            '.' => len *= 1.5,
            '(' => tie = true,
            'M' => while it.next_if(|(_, c)| c.is_ascii_digit() || *c == '/').is_some() {},
            'A'..='G' | 'R' => {
                let start = at;
                at += len * beat;
                let ms = (at.round() - start.round()) as u32;
                let hz = if c == 'R' {
                    0
                } else {
                    // Do'dan yarım ses uzaklığı, A B C D E F G sırasıyla
                    let mut semi = [9, 11, 0, 2, 4, 5, 7][c as usize - 'A' as usize];
                    while let Some((_, m)) = it.next_if(|(_, c)| matches!(c, '#' | 'b')) {
                        semi += if m == '#' { 1 } else { -1 };
                    }
                    let steps = (octave - 4) * 12 + semi - 9;
                    (440.0 * 2.0f64.powf(steps as f64 / 12.0)).round() as u32
                };
                // Bağlı değilse notanın son onda biri sessiz; aynı notalar ayrı duyulur.
                let gap = if tie || hz == 0 { 0 } else { ms / 10 };
                out.push((hz, ms - gap));
                out.push((0, gap));
                tie = false;
            }
            _ => return Err(format!("Play: {}. karakter anlaşılmadı: '{c}'", i + 1)),
        }
    }
    if out.len() > MUSIC.free() {
        return Err("Play: müzik kuyruğu dolu, PlayWait ile bekleyin".into());
    }
    own(2);
    out.iter().for_each(|&(hz, ms)| MUSIC.push(hz, ms));
    Ok(())
}
