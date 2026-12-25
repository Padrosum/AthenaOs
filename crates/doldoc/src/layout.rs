//! Satır yerleşimi, sözcük kaydırma, `$HL` renklendirme ve arama.
use crate::{Cell, Colors, Doc, ItemKind, SpanKind, fold};
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::ops::Index;
use renk::Kind;

const TAB: usize = 8;

#[derive(Debug, Clone, Copy)]
struct RowMeta {
    start: usize,
    len: usize,
    /// Önceki satırın kaydırma devamı mı?
    cont: bool,
    /// Bu satırdan önce kaydırma sırasında atılan boşluk var mıydı?
    space_before: bool,
    /// Satır başındaki girinti sütunu (devam satırlarında aramada atlanır).
    pad: usize,
}

/// Belirli bir genişlik için kurulmuş belge satırları.
#[derive(Debug, Clone)]
pub struct Layout {
    cells: Vec<Cell>,
    rows: Vec<RowMeta>,
    item_rows: Vec<Option<usize>>,
    anchors: Vec<(String, usize)>,
}

/// `Layout` satırları üzerinde gezici.
pub struct Rows<'a> {
    layout: &'a Layout,
    idx: usize,
}

impl<'a> Iterator for Rows<'a> {
    type Item = &'a [Cell];
    fn next(&mut self) -> Option<Self::Item> {
        let row = self.layout.row(self.idx)?;
        self.idx += 1;
        Some(row)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.layout.rows.len() - self.idx;
        (left, Some(left))
    }
}

impl ExactSizeIterator for Rows<'_> {}

impl Layout {
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn row(&self, row: usize) -> Option<&[Cell]> {
        let m = self.rows.get(row)?;
        Some(&self.cells[m.start..m.start + m.len])
    }

    pub fn rows(&self) -> Rows<'_> {
        Rows { layout: self, idx: 0 }
    }

    /// `(row, col)` hücresindeki öğe (fare tıklaması için).
    pub fn item_at(&self, row: usize, col: usize) -> Option<usize> {
        self.row(row)?.get(col)?.item
    }

    /// Öğenin başladığı satır (gizliyse ya da geçersizse `None`).
    pub fn item_row(&self, item: usize) -> Option<usize> {
        self.item_rows.get(item).copied().flatten()
    }

    /// Çapanın satırı (yoksa ya da kapalı ağaçtaysa `None`).
    pub fn anchor_row(&self, name: &str) -> Option<usize> {
        self.anchors.iter().find(|(n, _)| n == name).map(|&(_, r)| r)
    }

    /// `from_row` satırından başlayarak harf boyu önemsiz arar; `(satır, sütun)` döndürür.
    pub fn find(&self, query: &str, from_row: usize) -> Option<(usize, usize)> {
        if query.is_empty() || from_row >= self.rows.len() {
            return None;
        }
        let needle: Vec<char> = query.chars().map(fold).collect();
        let nlen = needle.len();
        let mut r = from_row;
        let mut joined: Vec<(char, usize, usize)> = Vec::new();
        while r < self.rows.len() {
            let mut end = r + 1;
            while end < self.rows.len() && self.rows[end].cont {
                end += 1;
            }
            if end == r + 1 {
                let m = self.rows[r];
                let cells = &self.cells[m.start..m.start + m.len];
                let skip = m.pad.min(cells.len());
                if let Some(col) = cells[skip..]
                    .windows(nlen)
                    .position(|w| w.iter().zip(&needle).all(|(c, &q)| fold(c.ch) == q))
                {
                    return Some((r, skip + col));
                }
            } else {
                joined.clear();
                for cur in r..end {
                    let m = self.rows[cur];
                    let cells = &self.cells[m.start..m.start + m.len];
                    if cur > r && m.space_before {
                        joined.push((' ', cur - 1, self.rows[cur - 1].len));
                    }
                    let skip = m.pad.min(cells.len());
                    for (col, c) in cells.iter().enumerate().skip(skip) {
                        joined.push((c.ch, cur, col));
                    }
                }
                if let Some(i) = joined
                    .windows(nlen)
                    .position(|w| w.iter().zip(&needle).all(|((c, _, _), &q)| fold(*c) == q))
                {
                    return Some((joined[i].1, joined[i].2));
                }
            }
            r = end;
        }
        None
    }
}

impl Index<usize> for Layout {
    type Output = [Cell];
    fn index(&self, row: usize) -> &Self::Output {
        let m = self.rows[row];
        &self.cells[m.start..m.start + m.len]
    }
}

/// Metne her zaman yer kalsın diye girinti sınırı.
fn clamp_indent(indent: i32, width: usize) -> usize {
    let min_room = (width / 2).clamp(1, 16);
    let max_indent = width.saturating_sub(min_room);
    (indent.max(0) as usize).min(max_indent)
}

fn hl_color(kind: Kind, colors: &Colors, fallback: u8) -> u8 {
    match kind {
        Kind::Plain => fallback,
        Kind::Keyword => colors.hl_keyword,
        Kind::Type => colors.hl_type,
        Kind::Number => colors.hl_number,
        Kind::Text => colors.hl_text,
        Kind::Comment => colors.hl_comment,
        Kind::Directive => colors.hl_directive,
    }
}

pub(crate) fn build(doc: &Doc, width: usize, colors: &Colors) -> Layout {
    let mut item_rows = vec![None; doc.items.len()];
    if width == 0 {
        return Layout { cells: Vec::new(), rows: Vec::new(), item_rows, anchors: Vec::new() };
    }

    let vis = doc.visibility();
    let mut cells = Vec::with_capacity(doc.text.len());
    let mut rows = Vec::with_capacity(doc.lines.len());
    let mut line_rows: Vec<Option<usize>> = vec![None; doc.lines.len()];

    let mut line_cells: Vec<Cell> = Vec::new();
    let mut hl_chars: Vec<char> = Vec::new();
    let mut hl_kinds: Vec<Kind> = Vec::new();
    let mut hl_state = renk::State::default();

    let blank = Cell { ch: ' ', fg: colors.fg, bg: colors.bg, underline: false, item: None };

    for (li, line) in doc.lines.iter().enumerate() {
        if !doc.parent_open(&vis, line.parent) {
            continue;
        }
        line_rows[li] = Some(rows.len());
        let indent = clamp_indent(line.indent, width);
        let avail = width - indent;

        if line.hl_reset {
            hl_state = renk::State::default();
        }

        line_cells.clear();
        if line.hl {
            hl_chars.clear();
            let spans = &doc.spans[line.spans.clone()];
            for span in spans {
                if span.hl && span.kind == SpanKind::Text {
                    hl_chars.extend(doc.text[span.text.clone()].chars());
                }
            }
            renk::line(&mut hl_state, &hl_chars, &mut hl_kinds);
            let mut hk = 0;
            for span in spans {
                let s = &doc.text[span.text.clone()];
                if span.hl && span.kind == SpanKind::Text {
                    let bg = span.bg.unwrap_or(colors.bg);
                    for c in s.chars() {
                        let kind = hl_kinds.get(hk).copied().unwrap_or(Kind::Plain);
                        hk += 1;
                        let fg = span.fg.unwrap_or_else(|| hl_color(kind, colors, colors.fg));
                        push_char(&mut line_cells, c, fg, bg, span.underline, None);
                    }
                } else {
                    push_span(doc, span, colors, &mut line_cells);
                }
            }
        } else {
            for span in &doc.spans[line.spans.clone()] {
                push_span(doc, span, colors, &mut line_cells);
            }
        }

        if line_cells.is_empty() {
            rows.push(RowMeta {
                start: cells.len(),
                len: 0,
                cont: false,
                space_before: false,
                pad: 0,
            });
            continue;
        }

        if line.hl {
            // `$HL` içinde sözcük kaydırma yok; doğrudan satırlara bölünür.
            for (k, chunk) in line_cells.chunks(avail).enumerate() {
                emit_row(
                    &mut cells,
                    &mut rows,
                    &mut item_rows,
                    indent,
                    blank,
                    chunk,
                    k > 0,
                    false,
                );
            }
        } else if line.centered {
            wrap_cells(&line_cells, avail, |chunk, cont, space_before| {
                let pad = indent + avail.saturating_sub(chunk.len()) / 2;
                emit_row(
                    &mut cells,
                    &mut rows,
                    &mut item_rows,
                    pad,
                    blank,
                    chunk,
                    cont,
                    space_before,
                );
            });
        } else {
            wrap_cells(&line_cells, avail, |chunk, cont, space_before| {
                emit_row(
                    &mut cells,
                    &mut rows,
                    &mut item_rows,
                    indent,
                    blank,
                    chunk,
                    cont,
                    space_before,
                );
            });
        }
    }

    let mut anchors = Vec::new();
    for anc in &doc.anchors {
        if !doc.parent_open(&vis, anc.parent) || rows.is_empty() {
            continue;
        }
        let row = line_rows
            .get(anc.line..)
            .and_then(|tail| tail.iter().flatten().next().copied())
            .or_else(|| {
                line_rows[..anc.line.min(line_rows.len())]
                    .iter()
                    .rev()
                    .flatten()
                    .next()
                    .copied()
            })
            .unwrap_or(rows.len() - 1);
        anchors.push((anc.name.clone(), row));
    }

    Layout { cells, rows, item_rows, anchors }
}

fn push_char(out: &mut Vec<Cell>, c: char, fg: u8, bg: u8, underline: bool, item: Option<usize>) {
    if c == '\t' {
        let n = TAB - out.len() % TAB;
        for _ in 0..n {
            out.push(Cell { ch: ' ', fg, bg, underline, item });
        }
    } else {
        out.push(Cell { ch: c, fg, bg, underline, item });
    }
}

fn push_span(doc: &Doc, span: &crate::Span, colors: &Colors, out: &mut Vec<Cell>) {
    let s = &doc.text[span.text.clone()];
    match span.kind {
        SpanKind::Text => {
            let fg = span.fg.unwrap_or(colors.fg);
            let bg = span.bg.unwrap_or(colors.bg);
            for c in s.chars() {
                push_char(out, c, fg, bg, span.underline, None);
            }
        }
        SpanKind::Link(id) => {
            let fg = span.fg.unwrap_or(colors.link_fg);
            let bg = span.bg.unwrap_or(colors.bg);
            for c in s.chars() {
                push_char(out, c, fg, bg, true, Some(id));
            }
        }
        SpanKind::Button(id) => {
            let fg = span.fg.unwrap_or(colors.button_fg);
            let bg = span.bg.unwrap_or(colors.button_bg);
            push_char(out, '[', fg, bg, span.underline, Some(id));
            for c in s.chars() {
                push_char(out, c, fg, bg, span.underline, Some(id));
            }
            push_char(out, ']', fg, bg, span.underline, Some(id));
        }
        SpanKind::Tree(id) => {
            let fg = span.fg.unwrap_or(colors.tree_fg);
            let bg = span.bg.unwrap_or(colors.bg);
            let open = matches!(doc.items[id].kind, ItemKind::Tree { open: true });
            for c in (if open { "[-]" } else { "[+]" }).chars() {
                push_char(out, c, fg, bg, span.underline, Some(id));
            }
            if !s.is_empty() {
                push_char(out, ' ', fg, bg, span.underline, Some(id));
                for c in s.chars() {
                    push_char(out, c, fg, bg, span.underline, Some(id));
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_row(
    cells: &mut Vec<Cell>,
    rows: &mut Vec<RowMeta>,
    item_rows: &mut [Option<usize>],
    pad: usize,
    blank: Cell,
    chunk: &[Cell],
    cont: bool,
    space_before: bool,
) {
    let row_idx = rows.len();
    let start = cells.len();
    for _ in 0..pad {
        cells.push(blank);
    }
    for &c in chunk {
        if let Some(id) = c.item
            && item_rows[id].is_none()
        {
            item_rows[id] = Some(row_idx);
        }
        cells.push(c);
    }
    rows.push(RowMeta { start, len: pad + chunk.len(), cont, space_before, pad });
}

/// Sözcük kaydırma: boşlukta kırar, satırdan uzun sözcüğü böler.
fn wrap_cells(cells: &[Cell], avail: usize, mut emit: impl FnMut(&[Cell], bool, bool)) {
    let n = cells.len();
    let mut i = 0;
    let mut cont = false;
    let mut space_before = false;
    while i < n {
        if n - i <= avail {
            emit(&cells[i..n], cont, space_before);
            break;
        }
        if cells[i + avail].ch == ' ' {
            emit(&cells[i..i + avail], cont, space_before);
            i += avail + 1;
            cont = true;
            space_before = true;
        } else if let Some(rel) = cells[i..i + avail].iter().rposition(|c| c.ch == ' ') {
            if rel == 0 {
                emit(&cells[i..i + 1], cont, space_before);
                i += 1;
                cont = true;
                space_before = false;
            } else {
                emit(&cells[i..i + rel], cont, space_before);
                i += rel + 1;
                cont = true;
                space_before = true;
            }
        } else {
            emit(&cells[i..i + avail], cont, space_before);
            i += avail;
            cont = true;
            space_before = false;
        }
    }
}
