//! Editörün metin arabelleği: satırlar, imleç, seçim, geri alma, arama. Ekranı ve dosyayı bilmez.
#![no_std]
extern crate alloc;

pub mod oneri;

use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec::Vec;
use alloc::{str, vec};
use core::mem::size_of;

/// Satır ve karakter sırası, ikisi de 0'dan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Line {
    pub text: Vec<char>,
    /// Satır `\r\n` ile bitiyor.
    pub cr: bool,
}

/// Metin parçası: en az bir satır, sonuncusunun satır sonu yoktur.
pub type Part = Vec<Line>;

/// Parçanın bellekteki yaklaşık boyu, bayt.
pub fn weight(p: &[Line]) -> usize {
    p.iter().map(|l| size_of::<Line>() + l.text.len() * 4).sum()
}

fn one(text: Vec<char>) -> Part {
    vec![Line { text, cr: false }]
}

fn end_of(at: Pos, p: &[Line]) -> Pos {
    let last = p[p.len() - 1].text.len();
    if p.len() == 1 {
        Pos { line: at.line, col: at.col + last }
    } else {
        Pos { line: at.line + p.len() - 1, col: last }
    }
}

/// Aramada harf boyu önemsizdir; `I64` de `ışık` da bulunsun diye dört i birdir.
fn fold(c: char) -> char {
    match c {
        'I' | 'İ' | 'ı' => 'i',
        c if c.is_ascii() => c.to_ascii_lowercase(),
        c => c.to_lowercase().next().unwrap_or(c),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Move {
    Left,
    Right,
    Up(usize),
    Down(usize),
    Home,
    End,
    Start,
    Finish,
}

/// Art arda gelen aynı tür değişiklikler tek adımda geri alınır; `One` hiç birleşmez.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    One,
    Type,
    Back,
    Del,
}

struct Op {
    id: u64,
    kind: Kind,
    at: Pos,
    old: Part,
    new: Part,
    /// Değişiklikten önceki imleç ve seçim.
    before: (Pos, Option<Pos>),
}

impl Op {
    fn weight(&self) -> usize {
        size_of::<Op>() + weight(&self.old) + weight(&self.new)
    }
}

/// Geri alma için saklanan en çok bayt; aşılınca en eski adımlar unutulur.
const UNDO_LIMIT: usize = 8 << 20;

pub struct Buf {
    lines: Vec<Line>,
    cur: Pos,
    anchor: Option<Pos>,
    /// Yukarı/aşağı giderken korunmak istenen sütun.
    goal: Option<usize>,
    /// Yeni satırlar dosyanın ilk satırı gibi biter.
    crlf: bool,
    undo: VecDeque<Op>,
    redo: Vec<Op>,
    undo_weight: usize,
    /// Sonraki değişiklik öncekiyle birleşmez.
    sealed: bool,
    next_id: u64,
    /// Geri alınacak adım kalmadığındaki durumun kimliği.
    base: u64,
    saved: u64,
    /// Son `take_changed`'den beri değişen ilk satır.
    changed: usize,
}

impl Buf {
    /// İkili ya da UTF-8 olmayan içerik `None` döndürür.
    pub fn new(data: &[u8]) -> Option<Self> {
        let s = str::from_utf8(data).ok().filter(|s| !s.contains('\0'))?;
        let n = data.iter().filter(|b| **b == b'\n').count();
        let mut lines = Vec::with_capacity(n + 1);
        for (i, l) in s.split('\n').enumerate() {
            let cut = l.strip_suffix('\r').filter(|_| i < n);
            lines.push(Line { text: cut.unwrap_or(l).chars().collect(), cr: cut.is_some() });
        }
        Some(Self {
            crlf: lines[0].cr,
            lines,
            cur: Pos::default(),
            anchor: None,
            goal: None,
            undo: VecDeque::new(),
            redo: Vec::new(),
            undo_weight: 0,
            sealed: true,
            next_id: 1,
            base: 0,
            saved: 0,
            changed: 0,
        })
    }

    pub fn text(&self) -> String {
        let mut s = String::with_capacity(self.lines.iter().map(|l| l.text.len() + 2).sum());
        for (i, l) in self.lines.iter().enumerate() {
            s.extend(&l.text);
            if i + 1 < self.lines.len() {
                s.push_str(if l.cr { "\r\n" } else { "\n" });
            }
        }
        s
    }

    pub fn lines(&self) -> &[Line] {
        &self.lines
    }
    pub fn cur(&self) -> Pos {
        self.cur
    }
    pub fn take_changed(&mut self) -> usize {
        core::mem::replace(&mut self.changed, usize::MAX)
    }

    fn state(&self) -> u64 {
        self.undo.back().map_or(self.base, |o| o.id)
    }
    pub fn modified(&self) -> bool {
        self.state() != self.saved
    }
    pub fn mark_saved(&mut self) {
        self.saved = self.state();
        self.sealed = true;
    }

    // ---- İmleç ve seçim

    fn clamp(&self, p: Pos) -> Pos {
        let line = p.line.min(self.lines.len() - 1);
        Pos { line, col: p.col.min(self.lines[line].text.len()) }
    }

    /// İmleci taşır; `select` ise seçim eski yerinden uzar.
    pub fn place(&mut self, p: Pos, select: bool) {
        if !select {
            self.anchor = None;
        } else if self.anchor.is_none() {
            self.anchor = Some(self.cur);
        }
        self.cur = self.clamp(p);
        self.goal = None;
        self.sealed = true;
    }

    /// Derleyicinin verdiği yer: satır ve bayt cinsinden sütun, 1'den başlar.
    pub fn place_byte(&mut self, line: usize, col: usize) {
        let line = line.saturating_sub(1).min(self.lines.len() - 1);
        let mut left = col.saturating_sub(1);
        let fits = |c: &&char| {
            let ok = left > 0;
            left = left.saturating_sub(c.len_utf8());
            ok
        };
        let col = self.lines[line].text.iter().take_while(fits).count();
        self.place(Pos { line, col }, false);
    }

    pub fn go(&mut self, m: Move, select: bool) {
        let Pos { line, col } = self.cur;
        let goal = self.goal.unwrap_or(col);
        let end = |line: usize| Pos { line, col: self.lines[line].text.len() };
        let to = match (m, self.selection().filter(|_| !select)) {
            (Move::Left, Some((a, _))) => a,
            (Move::Right, Some((_, b))) => b,
            (Move::Left, _) if col > 0 => Pos { line, col: col - 1 },
            (Move::Left, _) if line > 0 => end(line - 1),
            (Move::Right, _) if col < end(line).col => Pos { line, col: col + 1 },
            (Move::Right, _) if line + 1 < self.lines.len() => Pos { line: line + 1, col: 0 },
            (Move::Left | Move::Right, _) => self.cur,
            (Move::Up(n), _) => Pos { line: line.saturating_sub(n), col: goal },
            (Move::Down(n), _) => Pos { line: (line + n).min(self.lines.len() - 1), col: goal },
            (Move::Home, _) => Pos { line, col: 0 },
            (Move::End, _) => end(line),
            (Move::Start, _) => Pos::default(),
            (Move::Finish, _) => end(self.lines.len() - 1),
        };
        self.place(to, select);
        if matches!(m, Move::Up(_) | Move::Down(_)) {
            self.goal = Some(goal);
        }
    }

    pub fn select_all(&mut self) {
        self.place(Pos::default(), false);
        self.go(Move::Finish, true);
    }

    pub fn selection(&self) -> Option<(Pos, Pos)> {
        let a = self.anchor.filter(|a| *a != self.cur)?;
        Some((a.min(self.cur), a.max(self.cur)))
    }

    pub fn copy(&self) -> Option<Part> {
        let (a, b) = self.selection()?;
        let mut p = self.lines[a.line..=b.line].to_vec();
        let last = p.len() - 1;
        p[last].text.truncate(b.col);
        p[last].cr = false;
        p[0].text.drain(..a.col);
        Some(p)
    }

    // ---- Değiştirme

    /// `a..b` arasını `new` ile değiştirir, çıkanı döndürür. Bütün değişiklikler buradan geçer.
    fn splice(&mut self, a: Pos, b: Pos, mut new: Part) -> Part {
        self.changed = self.changed.min(a.line);
        if a.line == b.line && new.len() == 1 {
            let text = &mut self.lines[a.line].text;
            return one(text.splice(a.col..b.col, new.remove(0).text).collect());
        }
        let l = &mut self.lines[b.line];
        let (tail, tail_cr) = (l.text.split_off(b.col), l.cr);
        let first = &mut self.lines[a.line];
        let mut old = vec![Line { text: first.text.split_off(a.col), cr: first.cr }];
        old.extend(self.lines.drain(a.line + 1..=b.line));
        if let Some(l) = old.last_mut() {
            l.cr = false;
        }
        if let Some(l) = new.last_mut() {
            l.text.extend(tail);
            l.cr = tail_cr;
        }
        let mut new = new.into_iter();
        if let Some(l) = new.next() {
            let first = &mut self.lines[a.line];
            first.text.extend(l.text);
            first.cr = l.cr;
        }
        self.lines.splice(a.line + 1..a.line + 1, new);
        old
    }

    fn edit(&mut self, a: Pos, b: Pos, new: Part, kind: Kind) {
        let end = end_of(a, &new);
        if a == b && a == end {
            return;
        }
        let before = (self.cur, self.anchor);
        let old = self.splice(a, b, new.clone());
        self.redo.clear();
        (self.cur, self.anchor, self.goal) = (end, None, None);
        let sealed = core::mem::replace(&mut self.sealed, false);
        let flat = old.len() == 1 && new.len() == 1;
        if let Some(op) = self.undo.back_mut().filter(|o| !sealed && flat && o.kind == kind) {
            let (was, add) = (op.weight(), &new[0].text);
            // Her sözcük ayrı adımdır.
            let word = |t: &[char]| t.last() == Some(&' ') && add.first() != Some(&' ');
            let joined = match kind {
                Kind::Type if a == b && a == end_of(op.at, &op.new) && !word(&op.new[0].text) => {
                    op.new[0].text.extend(add);
                    true
                }
                Kind::Back if b == op.at => {
                    op.old[0].text.splice(0..0, old[0].text.iter().copied());
                    op.at = a;
                    true
                }
                Kind::Del if a == op.at => {
                    let last = op.old.len() - 1;
                    op.old[last].text.extend(&old[0].text);
                    true
                }
                _ => false,
            };
            if joined {
                self.undo_weight += op.weight() - was;
                return;
            }
        }
        let op = Op { id: self.next_id, kind, at: a, old, new, before };
        self.next_id += 1;
        self.push_undo(op);
    }

    fn push_undo(&mut self, op: Op) {
        self.undo_weight += op.weight();
        self.undo.push_back(op);
        while self.undo_weight > UNDO_LIMIT && self.undo.len() > 1 {
            if let Some(o) = self.undo.pop_front() {
                self.undo_weight -= o.weight();
                self.base = o.id;
            }
        }
    }

    pub fn undo(&mut self) -> bool {
        let Some(op) = self.undo.pop_back() else { return false };
        self.undo_weight -= op.weight();
        self.splice(op.at, end_of(op.at, &op.new), op.old.clone());
        (self.cur, self.anchor) = op.before;
        (self.goal, self.sealed) = (None, true);
        self.redo.push(op);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(op) = self.redo.pop() else { return false };
        self.splice(op.at, end_of(op.at, &op.old), op.new.clone());
        (self.cur, self.anchor) = (end_of(op.at, &op.new), None);
        (self.goal, self.sealed) = (None, true);
        self.push_undo(op);
        true
    }

    /// Seçim, yoksa imlecin yeri.
    fn target(&self) -> (Pos, Pos) {
        self.selection().unwrap_or((self.cur, self.cur))
    }

    /// Seçimin yerine koyar; satır sonları dosyanınkine uyar.
    pub fn insert(&mut self, mut p: Part) {
        let last = p.len() - 1;
        p[..last].iter_mut().for_each(|l| l.cr = self.crlf);
        let (a, b) = self.target();
        self.edit(a, b, p, Kind::One);
    }

    pub fn type_char(&mut self, c: char) {
        let (mut a, b) = self.target();
        let head = &self.lines[a.line].text[..a.col];
        // Boş satırdaki `}` bir basamak geri çekilir.
        if c == '}' && head.iter().all(|c| *c == ' ') {
            a.col -= a.col.min(2);
        }
        self.edit(a, b, one(vec![c]), Kind::Type);
    }

    /// Yeni satır öncekinin girintisiyle, `{` sonrasında bir basamak içeriden başlar.
    pub fn enter(&mut self) {
        let (a, b) = self.target();
        let head = &self.lines[a.line].text[..a.col];
        let mut pad: Vec<char> =
            head.iter().copied().take_while(|c| matches!(c, ' ' | '\t')).collect();
        if head.iter().rev().find(|c| **c != ' ') == Some(&'{') {
            pad.extend([' ', ' ']);
        }
        let new = vec![Line { text: vec![], cr: self.crlf }, Line { text: pad, cr: false }];
        self.edit(a, b, new, Kind::One);
    }

    pub fn delete_selection(&mut self) -> bool {
        let Some((a, b)) = self.selection() else { return false };
        self.edit(a, b, one(vec![]), Kind::One);
        true
    }

    pub fn backspace(&mut self) {
        self.erase(Move::Left, Kind::Back);
    }
    pub fn delete(&mut self) {
        self.erase(Move::Right, Kind::Del);
    }
    fn erase(&mut self, m: Move, kind: Kind) {
        if self.delete_selection() {
            return;
        }
        let (at, sealed) = (self.cur, self.sealed);
        self.go(m, false);
        let to = core::mem::replace(&mut self.cur, at);
        self.sealed = sealed;
        self.edit(at.min(to), at.max(to), one(vec![]), kind);
    }

    // ---- Arama

    /// İmleçten sonrakini seçer; dosya sonuna gelince baştan sürer ve `Some(true)` döndürür.
    pub fn find(&mut self, needle: &[char]) -> Option<bool> {
        let (from, n) = (self.target().1, self.lines.len());
        if needle.is_empty() {
            return None;
        }
        let needle: Vec<char> = needle.iter().map(|c| fold(*c)).collect();
        for k in 0..=n {
            let line = (from.line + k) % n;
            let skip = if k == 0 { from.col } else { 0 };
            let hit = self.lines[line].text[skip..]
                .windows(needle.len())
                .position(|w| w.iter().zip(&needle).all(|(a, b)| fold(*a) == *b));
            if let Some(i) = hit {
                let col = skip + i;
                self.place(Pos { line, col }, false);
                self.place(Pos { line, col: col + needle.len() }, true);
                return Some(from.line + k >= n);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::collections::BTreeMap;

    fn buf(s: &str) -> Buf {
        Buf::new(s.as_bytes()).unwrap()
    }
    fn typed(b: &mut Buf, s: &str) {
        s.chars().for_each(|c| if c == '\n' { b.enter() } else { b.type_char(c) });
    }
    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }
    fn at(line: usize, col: usize) -> Pos {
        Pos { line, col }
    }

    #[test]
    fn dosya_bayt_bayt_korunur() {
        for s in ["", "a", "a\n", "a\r\nb", "a\r\nb\nc\r\n", "a\r", "\r\r\n\r", "日本\t\u{5}é\u{feff}\n\n"] {
            assert_eq!(buf(s).text(), s);
        }
        assert!(Buf::new(b"a\0b").is_none());
        assert!(Buf::new(b"\xFFa").is_none());
    }

    #[test]
    fn yazma_ve_girinti() {
        let mut b = buf("");
        typed(&mut b, "U0 F()\n{\nif (x) {\ny;\n}\n}");
        assert_eq!(b.text(), "U0 F()\n{\n  if (x) {\n    y;\n  }\n}");
        let mut b = buf("a\r\nb");
        b.go(Move::End, false);
        b.enter();
        assert_eq!(b.text(), "a\r\n\r\nb");
        b.backspace();
        b.delete();
        assert_eq!(b.text(), "ab");
        // Sınırlarda bir şey olmaz.
        b.go(Move::Start, false);
        b.backspace();
        b.go(Move::Finish, false);
        b.delete();
        assert_eq!(b.text(), "ab");
    }

    #[test]
    fn geri_alma_sozcuk_sozcuk() {
        let mut b = buf("");
        typed(&mut b, "bir iki");
        assert!(b.undo());
        assert_eq!(b.text(), "bir ");
        assert!(b.redo() && !b.redo());
        assert_eq!(b.text(), "bir iki");
        b.mark_saved();
        (0..3).for_each(|_| b.backspace());
        assert!(b.modified());
        b.undo();
        assert_eq!(b.text(), "bir iki");
        assert!(!b.modified());
        // Kaydedilen adımın üstüne yazmak "değişmedi" görünmemeli.
        typed(&mut b, "x");
        assert!(b.modified());
        // İmleç oynayınca yeni adım başlar.
        b.go(Move::Left, false);
        typed(&mut b, "y");
        b.undo();
        assert_eq!(b.text(), "bir ikix");
        assert_eq!(b.cur(), at(0, 7));
    }

    #[test]
    fn secim() {
        let mut b = buf("bir\r\niki\nüç");
        b.place(at(0, 1), false);
        b.go(Move::Down(2), true);
        let p = b.copy().unwrap();
        assert!(b.delete_selection());
        assert_eq!(b.text(), "bç");
        b.undo();
        assert_eq!(b.selection(), Some((at(0, 1), at(2, 1))));
        b.go(Move::Left, false);
        assert_eq!((b.cur(), b.selection()), (at(0, 1), None));
        b.go(Move::Finish, false);
        b.insert(p);
        assert_eq!(b.text(), "bir\r\niki\nüçir\r\niki\r\nü");
        b.select_all();
        b.type_char('x');
        assert_eq!(b.text(), "x");
    }

    #[test]
    fn sutun_korunur() {
        let mut b = buf("uzun satır\nk\nuzun satır");
        b.go(Move::End, false);
        b.go(Move::Down(1), false);
        assert_eq!(b.cur(), at(1, 1));
        b.go(Move::Down(1), false);
        assert_eq!(b.cur(), at(2, 10));
        b.go(Move::Down(9), false);
        assert_eq!(b.cur(), at(2, 10));
    }

    #[test]
    fn arama() {
        let mut b = buf("I64 ışık;\nIŞIK Şeker\nşeker");
        assert_eq!(b.find(&chars("ışık")), Some(false));
        assert_eq!(b.selection(), Some((at(0, 4), at(0, 8))));
        assert_eq!(b.find(&chars("ışık")), Some(false));
        assert_eq!(b.cur(), at(1, 4));
        assert_eq!(b.find(&chars("ışık")), Some(true));
        assert_eq!(b.cur(), at(0, 8));
        assert_eq!(b.find(&chars("ŞEKER")), Some(false));
        assert_eq!(b.cur(), at(1, 10));
        assert_eq!(b.find(&chars("yok")), None);
        assert_eq!(b.find(&[]), None);
        assert_eq!(b.cur(), at(1, 10));
    }

    #[test]
    fn bayt_sutunu() {
        let mut b = buf("\"ığ\" x");
        b.place_byte(1, 8); // x: 1 + 2 + 2 + 1 + 1 bayttan sonra
        assert_eq!(b.cur(), at(0, 5));
        b.place_byte(9, 99);
        assert_eq!(b.cur(), at(0, 6));
        b.place_byte(0, 0);
        assert_eq!(b.cur(), at(0, 0));
    }

    #[test]
    fn eski_adimlar_unutulur() {
        let mut b = buf("");
        let big = one(vec!['a'; 300_000]);
        for _ in 0..12 {
            b.insert(big.clone());
        }
        assert!(b.undo.len() < 12 && b.undo_weight <= UNDO_LIMIT);
        while b.undo() {}
        assert_eq!(b.undo_weight, 0);
        assert!(b.modified() && !b.text().is_empty());
    }

    /// Düz bir karakter dizisi olan modelle aynı sonucu vermeli; geri alma her durumu aynen getirmeli.
    #[test]
    fn rastgele_islemler() {
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut rnd = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 20) as usize % n
        };
        // Model: satır sonu tek simge; '\n' ve CRLF için '\u{1}'.
        let flat = |s: &str| chars(&s.replace("\r\n", "\u{1}"));
        for round in 0..150 {
            let start = ["", "a\nb\n", "ab\r\ncd\r\n\r\nş", "a\r\nb\nc"][round % 4];
            let nl = if start.contains('\r') { '\u{1}' } else { '\n' };
            let mut b = buf(start);
            let mut model = flat(start);
            let mut clip: Option<Part> = None;
            let mut seen = BTreeMap::from([(b.state(), b.text())]);
            for _ in 0..300 {
                let off = |b: &Buf, p: Pos| {
                    b.lines[..p.line].iter().map(|l| l.text.len() + 1).sum::<usize>() + p.col
                };
                let (from, to) = b.target();
                let (i, j) = (off(&b, from), off(&b, to));
                let mut put = |i: usize, j: usize, s: Vec<char>| {
                    model.splice(i..j, s);
                };
                match rnd(12) {
                    0..=2 => {
                        let c = ['x', ' ', 'ş', '\t'][rnd(4)];
                        put(i, j, vec![c]);
                        b.type_char(c);
                    }
                    3 => {
                        // Girintisiz satır sonu, parça olarak.
                        put(i, j, vec![nl]);
                        b.insert(vec![Line::default(), Line::default()]);
                    }
                    4 | 5 => {
                        put(if i == j { i.saturating_sub(1) } else { i }, j, vec![]);
                        b.backspace();
                    }
                    6 => {
                        let end = if i == j { (j + 1).min(b.text().replace('\r', "").chars().count()) } else { j };
                        put(i, end, vec![]);
                        b.delete();
                    }
                    7 => clip = b.copy().or(clip),
                    8 => {
                        if let Some(p) = &clip {
                            let mut s = Vec::new();
                            for (k, l) in p.iter().enumerate() {
                                s.extend(&l.text);
                                if k + 1 < p.len() {
                                    s.push(nl);
                                }
                            }
                            put(i, j, s);
                            b.insert(p.clone());
                        }
                    }
                    9 => {
                        let ok = if rnd(3) > 0 { b.undo() } else { b.redo() };
                        assert!(!ok || seen[&b.state()] == b.text());
                        model = flat(&b.text());
                    }
                    _ => {
                        let p = Pos { line: rnd(b.lines.len() + 1), col: rnd(6) };
                        b.place(p, rnd(2) == 0);
                    }
                }
                assert_eq!(flat(&b.text()), model);
                assert_eq!(b.clamp(b.cur), b.cur);
                seen.insert(b.state(), b.text());
            }
            while b.redo() {}
            let last = b.text();
            while b.undo() {
                assert_eq!(seen[&b.state()], b.text());
            }
            assert_eq!(b.text(), start);
            assert!(!b.modified());
            while b.redo() {}
            assert_eq!(b.text(), last);
        }
    }
}
