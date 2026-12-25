//! HD Audio'nun donanımsız yarısı: codec'in parça çizgesinde çıkış yolu bulmak ve örnek üretmek.
//!
//! Codec'ten gelen hiçbir değere güvenilmez: her sayı sınırlanır, döngülü ve bozuk çizgede
//! panik ya da sonsuz döngü olmaz.
#![no_std]

#[cfg(test)]
mod tests;

/// Codec'e erişim.
pub trait Codec {
    /// `verb` 20 bittir (fiil ve verisi). Yanıt gelmezse `None`; kurulum orada bırakılır.
    fn cmd(&mut self, nid: u8, verb: u32) -> Option<u32>;
    fn wait_ms(&mut self, ms: u32);
}

/// Akış biçimi: 48 kHz, 16 bit, iki kanal.
pub const FORMAT: u16 = 0x0011;
pub const RATE: u32 = 48_000;
/// Tam ölçeğin dörtte biri.
pub const AMPLITUDE: i32 = 8192;
/// Açılış ve kapanış rampasının örnek başına adımı: yaklaşık 2 ms.
const RAMP: i32 = AMPLITUDE / 96;

// Parametreler
const SUB_NODES: u32 = 0x04;
const FUNCTION_TYPE: u32 = 0x05;
const WIDGET_CAPS: u32 = 0x09;
const PIN_CAPS: u32 = 0x0C;
const IN_AMP: u32 = 0x0D;
const CONN_LEN: u32 = 0x0E;
const OUT_AMP: u32 = 0x12;

// Parça türleri
const DAC: u32 = 0;
const MIXER: u32 = 2;
const SELECTOR: u32 = 3;
const PIN: u32 = 4;

// Parça yetenekleri
const HAS_IN_AMP: u32 = 1 << 1;
const HAS_OUT_AMP: u32 = 1 << 2;
const AMP_OVERRIDE: u32 = 1 << 3;
const HAS_CONNS: u32 = 1 << 8;
const DIGITAL: u32 = 1 << 9;

const MAX_DEPTH: u32 = 8;
const MAX_CONNS: usize = 32;
const MAX_PINS: usize = 16;

fn param(c: &mut impl Codec, nid: u8, id: u32) -> Option<u32> {
    c.cmd(nid, 0xF0000 | id)
}

/// Alt düğümlerin aralığı.
fn nodes(c: &mut impl Codec, nid: u8) -> Option<core::ops::Range<u32>> {
    let v = param(c, nid, SUB_NODES)?;
    let start = v >> 16 & 0xFF;
    Some(start..(start + (v & 0xFF)).min(256))
}

struct Graph {
    /// Parça yetenekleri; aralık dışındaki düğümler "üreticiye özel" sayılır.
    caps: [u32; 256],
    /// Yol üstündeki düğümün seçilen girişi. Sonraki yollar aynı girişi izler.
    chosen: [Option<u8>; 256],
    on_path: [bool; 256],
    visited: [bool; 256],
}

impl Graph {
    fn kind(&self, nid: u8) -> u32 {
        self.caps[nid as usize] >> 20 & 0xF
    }

    /// Bağlantı listesi; aralık girişleri açılır. Sıra, seçici ve yükselteç numarasıdır.
    fn conns(&self, c: &mut impl Codec, nid: u8) -> Option<([u8; MAX_CONNS], usize)> {
        let (mut list, mut n) = ([0u8; MAX_CONNS], 0);
        if self.caps[nid as usize] & HAS_CONNS == 0 {
            return Some((list, 0));
        }
        let len = param(c, nid, CONN_LEN)?;
        let (bits, per) = if len & 0x80 != 0 { (16, 2) } else { (8, 4) };
        let range = 1u32 << (bits - 1);
        let mut prev = None;
        let mut word = 0;
        for i in 0..(len & 0x7F).min(MAX_CONNS as u32) {
            if i % per == 0 {
                word = c.cmd(nid, 0xF0200 | i)?;
            }
            let e = word >> (i % per * bits) & ((1 << bits) - 1);
            let v = e & (range - 1);
            let from = match prev {
                Some(p) if e & range != 0 && p < v => p + 1,
                _ => v,
            };
            for x in from..=v.min(from + MAX_CONNS as u32) {
                if n < MAX_CONNS {
                    // 255'ten büyük düğüm olmaz; sıra bozulmasın diye yeri boş kalır.
                    list[n] = u8::try_from(x).unwrap_or(0);
                    n += 1;
                }
            }
            prev = Some(v);
        }
        Some((list, n))
    }

    /// `nid`den geriye bir DAC'a yol arar ve bulduğu yolu işaretler.
    fn route(&mut self, c: &mut impl Codec, nid: u8, depth: u32) -> Option<bool> {
        let i = nid as usize;
        let kind = self.kind(nid);
        if kind == DAC {
            let ok = self.caps[i] & DIGITAL == 0;
            self.on_path[i] |= ok;
            return Some(ok);
        }
        // Pin yalnız yolun başı olabilir.
        let through = matches!(kind, MIXER | SELECTOR) || (kind == PIN && depth == 0);
        if !through || depth >= MAX_DEPTH {
            return Some(false);
        }
        if self.chosen[i].is_some() {
            return Some(true);
        }
        if core::mem::replace(&mut self.visited[i], true) {
            return Some(false);
        }
        let (list, n) = self.conns(c, nid)?;
        // Önce doğrudan DAC, sonra karıştırıcıların arkası.
        for direct in [true, false] {
            for (k, &next) in list[..n].iter().enumerate() {
                if (self.kind(next) == DAC) == direct && self.route(c, next, depth + 1)? {
                    self.chosen[i] = Some(k as u8);
                    self.on_path[i] = true;
                    return Some(true);
                }
            }
        }
        Some(false)
    }
}

/// Codec'i gezer, hoparlör, kulaklık ve hat çıkışı pinlerini `stream` numaralı akışı çalan
/// DAC'lara bağlar. Açılan pin sayısını döner; kullanılabilir çıkış yoksa 0.
pub fn setup(c: &mut impl Codec, stream: u8) -> Option<u32> {
    let mut afg = None;
    for n in nodes(c, 0)? {
        if param(c, n as u8, FUNCTION_TYPE)? & 0xFF == 1 {
            afg = Some(n as u8);
            break;
        }
    }
    let Some(afg) = afg else { return Some(0) };
    c.cmd(afg, 0x70500)?; // D0
    c.wait_ms(10);

    let mut g = Graph {
        caps: [0xF << 20; 256],
        chosen: [None; 256],
        on_path: [false; 256],
        visited: [false; 256],
    };
    let range = nodes(c, afg)?;
    for n in range.clone() {
        g.caps[n as usize] = param(c, n as u8, WIDGET_CAPS)?;
    }

    // (öncelik, düğüm): hoparlör, kulaklık, hat çıkışı. Priz algılamaya bakılmaz.
    let mut pins = [(0u8, 0u8); MAX_PINS];
    let mut count = 0;
    for n in range.clone() {
        let nid = n as u8;
        if g.kind(nid) != PIN || g.caps[n as usize] & DIGITAL != 0 || count == MAX_PINS {
            continue;
        }
        if param(c, nid, PIN_CAPS)? & 1 << 4 == 0 {
            continue; // çıkış veremiyor
        }
        let config = c.cmd(nid, 0xF1C00)?;
        if config >> 30 == 1 {
            continue; // kartta bağlı değil
        }
        let rank = match config >> 20 & 0xF {
            1 => 0,
            2 => 1,
            0 => 2,
            _ => continue,
        };
        pins[count] = (rank, nid);
        count += 1;
    }
    pins[..count].sort_unstable();

    let mut opened = [(0u8, 0u8); MAX_PINS];
    let mut n_open = 0;
    for &(rank, nid) in &pins[..count] {
        g.visited = [false; 256];
        if g.route(c, nid, 0)? {
            opened[n_open] = (rank, nid);
            n_open += 1;
        }
    }
    if n_open == 0 {
        return Some(0);
    }

    let out_amp = param(c, afg, OUT_AMP)?;
    let in_amp = param(c, afg, IN_AMP)?;
    for n in range {
        let (i, nid) = (n as usize, n as u8);
        if !g.on_path[i] {
            continue;
        }
        let caps = g.caps[i];
        c.cmd(nid, 0x70500)?; // D0
        if let Some(k) = g.chosen[i]
            && matches!(g.kind(nid), PIN | SELECTOR)
            && g.conns(c, nid)?.1 > 1
        {
            c.cmd(nid, 0x70100 | k as u32)?;
        }
        // Yükselteçler 0 dB adımında ve açık.
        if caps & HAS_OUT_AMP != 0 {
            let amp = if caps & AMP_OVERRIDE != 0 { param(c, nid, OUT_AMP)? } else { out_amp };
            c.cmd(nid, 0x3B000 | zero_db(amp))?;
        }
        // Karıştırıcıda her girişin yükselteci ayrıdır; seçicide tektir (0).
        if let Some(k) = g.chosen[i]
            && caps & HAS_IN_AMP != 0
            && matches!(g.kind(nid), MIXER | SELECTOR)
        {
            let k = if g.kind(nid) == MIXER { k & 15 } else { 0 };
            let amp = if caps & AMP_OVERRIDE != 0 { param(c, nid, IN_AMP)? } else { in_amp };
            c.cmd(nid, 0x37000 | (k as u32) << 8 | zero_db(amp))?;
        }
        if g.kind(nid) == DAC {
            c.cmd(nid, 0x20000 | FORMAT as u32)?;
            c.cmd(nid, 0x70600 | (stream as u32 & 0xF) << 4)?;
        }
    }
    for &(rank, nid) in &opened[..n_open] {
        let caps = param(c, nid, PIN_CAPS)?;
        let headphone = if rank == 1 && caps & 1 << 3 != 0 { 0x80 } else { 0 };
        c.cmd(nid, 0x70700 | 0x40 | headphone)?;
        if caps & 1 << 16 != 0 {
            c.cmd(nid, 0x70C02)?; // EAPD: dış yükselteç açık
        }
    }
    Some(n_open as u32)
}

/// Yükselteç yeteneğindeki 0 dB adımı.
fn zero_db(amp: u32) -> u32 {
    (amp & 0x7F).min(amp >> 8 & 0x7F)
}

/// Kare dalga üreteci. Ton değişince evre sürer; açılış ve kapanışta kısa rampa vardır.
#[derive(Default, Clone, Copy)]
pub struct Square {
    pub phase: u32,
    pub step: u32,
    pub level: i32,
}

impl Square {
    /// Sıradaki örnek. 20 Hz'in altı (hoparlördeki gibi) ve örneklenemeyen tonlar susturur.
    pub fn next(&mut self, hz: u32) -> i16 {
        let on = (20..RATE / 2).contains(&hz);
        if on {
            self.step = (((hz as u64) << 32) / RATE as u64) as u32;
        }
        let target = if on { AMPLITUDE } else { 0 };
        self.level += (target - self.level).clamp(-RAMP, RAMP);
        let out = if self.phase < 1 << 31 { self.level } else { -self.level };
        self.phase = self.phase.wrapping_add(self.step);
        out as i16
    }
}
