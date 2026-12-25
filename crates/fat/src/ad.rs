//! Klasör girdileri: uzun ve kısa adlar.
use crate::{u16_at, u32_at};
use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;
use alloc::{format, vec};

/// Uzun ad girdisinde 13 harfin yerleri.
const LETTERS: [usize; 13] = [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30];
const LFN: u8 = 0x0F;

/// Çözülmüş bir girdi; `from..=at` klasördeki 32 baytlık sıralardır, kısa girdi `at`tedir.
pub(crate) struct Slot {
    pub name: String,
    pub short: [u8; 11],
    pub attr: u8,
    pub first: u32,
    pub size: u32,
    pub from: usize,
    pub at: usize,
}

impl Slot {
    pub fn is_dir(&self) -> bool {
        self.attr & 0x10 != 0
    }
}

/// Dosya adı olabilir mi? Windows ve Linux'un da kabul ettikleri.
pub fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.encode_utf16().count() <= 255
        && !s.ends_with(['.', ' '])
        && !s.contains(|c: char| c < ' ' || "\"*/:<>?\\|\x7F".contains(c))
}

/// Büyük küçük harf ayırmadan karşılaştırır. `ı` ve `İ`, `i`/`I` ile bir sayılmaz.
pub fn same_name(a: &str, b: &str) -> bool {
    fn fold(c: char) -> char {
        let mut up = c.to_uppercase();
        match (up.next(), up.next()) {
            (Some(u), None) if c != 'ı' => u,
            _ => c,
        }
    }
    a.chars().map(fold).eq(b.chars().map(fold))
}

/// Birebir eşleşen önce gelir: Linux yalnız harf boyu farklı iki ad yaratmış olabilir.
pub(crate) fn find<'a>(list: &'a [Slot], name: &str) -> Option<&'a Slot> {
    list.iter()
        .find(|s| s.name == name)
        .or_else(|| list.iter().find(|s| same_name(&s.name, name)))
}

fn checksum(short: &[u8]) -> u8 {
    short
        .iter()
        .fold(0u8, |s, b| s.rotate_right(1).wrapping_add(*b))
}

/// ASCII dışı baytların kod sayfası bilinmez; karışmasınlar diye her biri ayrı harf olur.
fn text(b: &[u8]) -> String {
    b.iter()
        .map(|b| *b as char)
        .collect::<String>()
        .trim_end_matches(' ')
        .into()
}

fn short_text(short: &[u8; 11], case: u8) -> String {
    let mut s = *short;
    if s[0] == 0x05 {
        s[0] = 0xE5;
    }
    let (base, ext) = s.split_at_mut(8);
    if case & 0x08 != 0 {
        base.make_ascii_lowercase();
    }
    if case & 0x10 != 0 {
        ext.make_ascii_lowercase();
    }
    let (base, ext) = (text(base), text(ext));
    if ext.is_empty() {
        base
    } else {
        format!("{base}.{ext}")
    }
}

pub(crate) fn label(buf: &[u8]) -> String {
    buf.chunks_exact(32)
        .take_while(|e| e[0] != 0)
        .find(|e| e[0] != 0xE5 && e[11] & 0x3F != LFN && e[11] & 0x08 != 0)
        .map_or(String::new(), |e| text(&e[..11]))
}

/// Klasördeki dosyalar ve bitiş işaretinin sırası. `.`, `..` ve etiket atlanır.
pub(crate) fn slots(buf: &[u8]) -> (Vec<Slot>, usize) {
    let mut out = Vec::new();
    // Toplanan uzun ad: harfler, kalan parça, denetim toplamı, başladığı sıra.
    let mut long: Option<(Vec<u16>, usize, u8, usize)> = None;
    for (i, e) in buf.chunks_exact(32).enumerate() {
        let attr = e[11];
        if e[0] == 0 {
            return (out, i);
        }
        if e[0] != 0xE5 && attr & 0x3F == LFN {
            let n = (e[0] & 0x3F) as usize;
            if e[0] & 0x40 != 0 {
                long = (1..=20)
                    .contains(&n)
                    .then(|| (vec![0; n * 13], n, e[13], i));
            }
            long = long.filter(|(_, left, sum, _)| n == *left && n > 0 && e[13] == *sum);
            if let Some((name, left, ..)) = &mut long {
                *left -= 1;
                for (k, at) in LETTERS.iter().enumerate() {
                    name[*left * 13 + k] = u16_at(e, *at);
                }
            }
            continue;
        }
        let long = long.take();
        let dots = matches!(&e[..11], b".          " | b"..         ");
        if e[0] == 0xE5 || dots || attr & 0x08 != 0 {
            continue;
        }
        let mut short = [0; 11];
        short.copy_from_slice(&e[..11]);
        let long = long.filter(|(_, left, sum, _)| *left == 0 && *sum == checksum(&short));
        let long = long.and_then(|(name, _, _, from)| {
            let n = name.iter().position(|u| *u == 0).unwrap_or(name.len());
            Some((String::from_utf16(&name[..n]).ok()?, from))
        });
        let (name, from) = long.unwrap_or_else(|| (short_text(&short, e[12]), i));
        out.push(Slot {
            name,
            short,
            attr,
            first: (u16_at(e, 20) as u32) << 16 | u16_at(e, 26) as u32,
            size: u32_at(e, 28),
            from,
            at: i,
        });
    }
    (out, buf.len() / 32)
}

/// Klasörde benzersiz kısa ad; asıl ad ona birebir uymuyorsa `true`.
fn short_for(name: &str, list: &[Slot]) -> ([u8; 11], bool) {
    let taken: BTreeSet<[u8; 11]> = list.iter().map(|s| s.short).collect();
    let conv = |s: &str| -> Vec<u8> {
        let ok = |c: char| c.is_ascii_alphanumeric() || "!#$%&'()-@^_`{}~".contains(c);
        let keep = s.chars().filter(|c| !matches!(c, ' ' | '.'));
        keep.map(|c| {
            if ok(c) {
                c.to_ascii_uppercase() as u8
            } else {
                b'_'
            }
        })
        .collect()
    };
    let trimmed = name.trim_start_matches(['.', ' ']);
    let (base, ext) = trimmed.rsplit_once('.').unwrap_or((trimmed, ""));
    let (mut base, ext) = (conv(base), conv(ext));
    if base.is_empty() {
        base.push(b'_');
    }
    let pack = |keep: usize, tail: &str| {
        let mut s = [b' '; 11];
        let head = base.iter().take(keep).copied().chain(tail.bytes());
        s[..8].iter_mut().zip(head).for_each(|(d, b)| *d = b);
        s[8..].iter_mut().zip(&ext).for_each(|(d, b)| *d = *b);
        s
    };
    let plain = pack(8, "");
    let shown = short_text(&plain, 0);
    if shown.eq_ignore_ascii_case(name) && !taken.contains(&plain) {
        return (plain, shown != name);
    }
    let mut n = 1;
    loop {
        // Klasörde en çok 65536 girdi olduğundan sayı 6 haneyi geçmez.
        let tail = format!("~{n}");
        let s = pack(8 - tail.len(), &tail);
        if !taken.contains(&s) {
            return (s, true);
        }
        n += 1;
    }
}

/// Adın klasör girdileri: gerekiyorsa uzun ad parçaları, sonra kısa girdi.
pub(crate) fn entries(name: &str, list: &[Slot]) -> Vec<u8> {
    let (short, long) = short_for(name, list);
    let mut units: Vec<u16> = if long {
        name.encode_utf16().collect()
    } else {
        Vec::new()
    };
    let n = units.len().div_ceil(13);
    if units.len() % 13 != 0 {
        units.push(0);
        units.resize(n * 13, 0xFFFF);
    }
    let mut out = vec![0; n * 32 + 32];
    for (e, k) in out.chunks_exact_mut(32).zip((0..n).rev()) {
        e[0] = (k + 1) as u8 | if k + 1 == n { 0x40 } else { 0 };
        (e[11], e[13]) = (LFN, checksum(&short));
        for (at, u) in LETTERS.iter().zip(&units[k * 13..]) {
            e[*at..at + 2].copy_from_slice(&u.to_le_bytes());
        }
    }
    out[n * 32..][..11].copy_from_slice(&short);
    out
}
