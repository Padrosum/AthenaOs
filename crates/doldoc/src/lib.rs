//! KatharsisOS belge biçimi (`.DD`) ayrıştırıcı, yerleşim ve gezinme.
//! Ekranı ve dosya sistemini bilmez; pencere/çizim katmanı bunun üstüne kurulur.
#![no_std]
extern crate alloc;

mod layout;
mod parse;
#[cfg(test)]
mod tests;

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::ops::Range;

pub use layout::{Layout, Rows};

/// Varsayılan VGA renk sabitleri (0..=15); çağıran `Colors` ile değiştirebilir.
pub const DEFAULT_FG: u8 = 1;
pub const DEFAULT_BG: u8 = 15;
pub const LINK_FG: u8 = 2;
pub const BUTTON_FG: u8 = 15;
pub const BUTTON_BG: u8 = 1;
pub const TREE_FG: u8 = 5;
pub const HL_KEYWORD: u8 = 4;
pub const HL_TYPE: u8 = 5;
pub const HL_NUMBER: u8 = 6;
pub const HL_TEXT: u8 = 2;
pub const HL_COMMENT: u8 = 8;
pub const HL_DIRECTIVE: u8 = 3;

/// Belge renk paleti.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colors {
    pub fg: u8,
    pub bg: u8,
    pub link_fg: u8,
    pub button_fg: u8,
    pub button_bg: u8,
    pub tree_fg: u8,
    pub hl_keyword: u8,
    pub hl_type: u8,
    pub hl_number: u8,
    pub hl_text: u8,
    pub hl_comment: u8,
    pub hl_directive: u8,
}

impl Colors {
    pub const DEFAULT: Self = Self {
        fg: DEFAULT_FG,
        bg: DEFAULT_BG,
        link_fg: LINK_FG,
        button_fg: BUTTON_FG,
        button_bg: BUTTON_BG,
        tree_fg: TREE_FG,
        hl_keyword: HL_KEYWORD,
        hl_type: HL_TYPE,
        hl_number: HL_NUMBER,
        hl_text: HL_TEXT,
        hl_comment: HL_COMMENT,
        hl_directive: HL_DIRECTIVE,
    };
}

impl Default for Colors {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Ekrana çizilecek tek hücre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: u8,
    pub bg: u8,
    pub underline: bool,
    pub item: Option<usize>,
}

/// Bir öğe etkinleştirildiğinde çağıranın yapacağı iş.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Belge aç (`FI:yol` veya `FI:yol,çapa`).
    OpenDoc { path: String, anchor: Option<String> },
    /// Kaynak dosyayı editörde aç (`FA:yol`).
    EditFile(String),
    /// HolyC kodunu yeni uçbirim penceresinde çalıştır.
    Run(String),
    /// Ağaç düğümü açıldı (`true`) ya da kapandı (`false`); yerleşim değişti.
    Toggled(bool),
}

#[derive(Debug, Clone)]
pub(crate) enum ItemKind {
    OpenDoc { path: String, anchor: Option<String> },
    EditFile(String),
    Run(String),
    Tree { open: bool },
}

#[derive(Debug, Clone)]
pub(crate) struct Item {
    pub(crate) kind: ItemKind,
    /// İçinde bulunduğu üst ağaç düğümü.
    pub(crate) parent: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpanKind {
    Text,
    Link(usize),
    Button(usize),
    Tree(usize),
}

#[derive(Debug, Clone)]
pub(crate) struct Span {
    pub(crate) text: Range<usize>,
    pub(crate) fg: Option<u8>,
    pub(crate) bg: Option<u8>,
    pub(crate) underline: bool,
    pub(crate) hl: bool,
    pub(crate) kind: SpanKind,
}

#[derive(Debug, Clone)]
pub(crate) struct Line {
    pub(crate) spans: Range<usize>,
    pub(crate) indent: i32,
    pub(crate) centered: bool,
    pub(crate) hl: bool,
    /// `$HL,1$` bloğunun başı; renklendirme durumu sıfırlanır.
    pub(crate) hl_reset: bool,
    pub(crate) parent: Option<usize>,
}

#[derive(Debug, Clone)]
pub(crate) struct Anchor {
    pub(crate) name: String,
    pub(crate) line: usize,
    pub(crate) parent: Option<usize>,
}

/// Ayrıştırılmış `.DD` belgesi.
#[derive(Debug, Clone)]
pub struct Doc {
    pub(crate) text: String,
    pub(crate) spans: Vec<Span>,
    pub(crate) lines: Vec<Line>,
    pub(crate) items: Vec<Item>,
    pub(crate) anchors: Vec<Anchor>,
}

/// Aramada harf boyu önemsizdir; `I64` de `ışık` da bulunsun diye dört i birdir.
pub(crate) fn fold(c: char) -> char {
    match c {
        'I' | 'İ' | 'ı' => 'i',
        c if c.is_ascii() => c.to_ascii_lowercase(),
        c => c.to_lowercase().next().unwrap_or(c),
    }
}

impl Doc {
    /// Belgeyi ayrıştırır; hiç hata vermez, bozuk kodlar metin olarak kalır.
    pub fn parse(src: &str) -> Self {
        parse::parse(src)
    }

    /// Varsayılan renklerle `width` sütunluk yerleşim kurar.
    pub fn layout(&self, width: usize) -> Layout {
        self.layout_with(width, &Colors::DEFAULT)
    }

    /// Verilen renk paletiyle `width` sütunluk yerleşim kurar.
    pub fn layout_with(&self, width: usize, colors: &Colors) -> Layout {
        layout::build(self, width, colors)
    }

    /// Görünen öğe ve satırlar için her öğenin görünürlük tablosu (doğrusal zaman).
    pub(crate) fn visibility(&self) -> Vec<bool> {
        let mut vis = vec![false; self.items.len()];
        for (i, item) in self.items.iter().enumerate() {
            vis[i] = match item.parent {
                None => true,
                Some(p) => vis[p] && matches!(self.items[p].kind, ItemKind::Tree { open: true }),
            };
        }
        vis
    }

    pub(crate) fn parent_open(&self, vis: &[bool], parent: Option<usize>) -> bool {
        match parent {
            None => true,
            Some(p) => vis[p] && matches!(self.items[p].kind, ItemKind::Tree { open: true }),
        }
    }

    /// Kapalı ağaçların içi hariç belgenin görünen düz metni.
    pub fn plain_text(&self) -> String {
        let vis = self.visibility();
        let mut out = String::new();
        let mut first = true;
        for line in &self.lines {
            if !self.parent_open(&vis, line.parent) {
                continue;
            }
            if !first {
                out.push('\n');
            }
            first = false;
            for span in &self.spans[line.spans.clone()] {
                let s = &self.text[span.text.clone()];
                match span.kind {
                    SpanKind::Text | SpanKind::Link(_) => out.push_str(s),
                    SpanKind::Button(_) => {
                        out.push('[');
                        out.push_str(s);
                        out.push(']');
                    }
                    SpanKind::Tree(id) => {
                        let open = matches!(self.items[id].kind, ItemKind::Tree { open: true });
                        out.push_str(if open { "[-]" } else { "[+]" });
                        if !s.is_empty() {
                            out.push(' ');
                            out.push_str(s);
                        }
                    }
                }
            }
        }
        out
    }

    /// Belgedeki toplam öğe sayısı (gizliler dahil).
    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    /// `current` öğesinden sonraki ilk görünen öğe (`None` ilk görüneni verir).
    pub fn next_item(&self, current: Option<usize>) -> Option<usize> {
        let vis = self.visibility();
        let start = current.map_or(0, |i| i.saturating_add(1));
        (start..vis.len()).find(|&i| vis[i])
    }

    /// `current` öğesinden önceki son görünen öğe (`None` son görüneni verir).
    pub fn prev_item(&self, current: Option<usize>) -> Option<usize> {
        let vis = self.visibility();
        let end = current.map_or(vis.len(), |i| i.min(vis.len()));
        (0..end).rev().find(|&i| vis[i])
    }

    /// Öğeyi etkinleştirir; gizli ya da geçersizse `None`.
    pub fn activate(&mut self, item: usize) -> Option<Action> {
        let vis = self.visibility();
        if !vis.get(item).copied().unwrap_or(false) {
            return None;
        }
        match &mut self.items[item].kind {
            ItemKind::OpenDoc { path, anchor } => {
                Some(Action::OpenDoc { path: path.clone(), anchor: anchor.clone() })
            }
            ItemKind::EditFile(path) => Some(Action::EditFile(path.clone())),
            ItemKind::Run(src) => Some(Action::Run(src.clone())),
            ItemKind::Tree { open } => {
                *open = !*open;
                Some(Action::Toggled(*open))
            }
        }
    }

    /// Öğenin hedefini durumunu değiştirmeden döndürür (`Toggled` şimdiki açık/kapalı hâlidir).
    pub fn peek(&self, item: usize) -> Option<Action> {
        let vis = self.visibility();
        if !vis.get(item).copied().unwrap_or(false) {
            return None;
        }
        match &self.items[item].kind {
            ItemKind::OpenDoc { path, anchor } => {
                Some(Action::OpenDoc { path: path.clone(), anchor: anchor.clone() })
            }
            ItemKind::EditFile(path) => Some(Action::EditFile(path.clone())),
            ItemKind::Run(src) => Some(Action::Run(src.clone())),
            ItemKind::Tree { open } => Some(Action::Toggled(*open)),
        }
    }

    /// Çapayı kapsayan kapalı ağaçları açar.
    /// Çapa yoksa `None`, varsa ve en az bir ağaç açıldıysa `Some(true)` döndürür.
    pub fn reveal_anchor(&mut self, name: &str) -> Option<bool> {
        let mut parent = self.anchors.iter().find(|a| a.name == name)?.parent;
        let mut changed = false;
        while let Some(p) = parent {
            if let ItemKind::Tree { open } = &mut self.items[p].kind
                && !*open
            {
                *open = true;
                changed = true;
            }
            parent = self.items[p].parent;
        }
        Some(changed)
    }
}
