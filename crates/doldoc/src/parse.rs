//! `.DD` belge ayrıştırıcısı. Doğrusal zamanda çalışır, bozuk kodlar metin kalır.
use crate::{Anchor, Doc, Item, ItemKind, Line, Span, SpanKind};
use alloc::string::String;
use alloc::vec::Vec;

enum Code {
    Fg(Option<u8>),
    Bg(Option<u8>),
    Ul(bool),
    Id(i32),
    Hl(bool),
    TxCx(String),
    LinkDoc { text: String, path: String, anchor: Option<String> },
    LinkEdit { text: String, path: String },
    An(String),
    Button { text: String, src: String },
    Macro { text: String, src: String },
    Tr { title: String, open: bool },
}

struct State {
    text: String,
    spans: Vec<Span>,
    lines: Vec<Line>,
    items: Vec<Item>,
    anchors: Vec<Anchor>,
    fg: Option<u8>,
    bg: Option<u8>,
    underline: bool,
    hl: bool,
    hl_just_started: bool,
    indent: i32,
    /// Açık ağaç kapsamları: `(öğe_dizini, ağaç_girintisi)`.
    tree_stack: Vec<(usize, i32)>,
}

impl State {
    fn sync_trees(&mut self, indent: i32) {
        while let Some(&(_, ti)) = self.tree_stack.last() {
            if ti >= indent {
                self.tree_stack.pop();
            } else {
                break;
            }
        }
    }

    fn current_parent(&self) -> Option<usize> {
        self.tree_stack.last().map(|&(id, _)| id)
    }

    fn push_plain(&mut self, line_spans_start: usize, s: &str) {
        let start = self.text.len();
        for c in s.chars() {
            if c >= ' ' || c == '\t' {
                self.text.push(c);
            }
        }
        let end = self.text.len();
        if start == end {
            return;
        }
        if self.spans.len() > line_spans_start
            && let Some(last) = self.spans.last_mut()
            && last.kind == SpanKind::Text
            && last.fg == self.fg
            && last.bg == self.bg
            && last.underline == self.underline
            && last.hl == self.hl
            && last.text.end == start
        {
            last.text.end = end;
            return;
        }
        self.spans.push(Span {
            text: start..end,
            fg: self.fg,
            bg: self.bg,
            underline: self.underline,
            hl: self.hl,
            kind: SpanKind::Text,
        });
    }

    /// Görünen başlık/etiket metni (denetim karakterleri temizlenir, `\n` boşluk olur).
    fn push_label(&mut self, s: &str) -> core::ops::Range<usize> {
        let start = self.text.len();
        for c in s.chars() {
            if c == '\n' {
                self.text.push(' ');
            } else if c >= ' ' || c == '\t' {
                self.text.push(c);
            }
        }
        start..self.text.len()
    }
}

pub(crate) fn parse(src: &str) -> Doc {
    let mut st = State {
        text: String::with_capacity(src.len()),
        spans: Vec::new(),
        lines: Vec::new(),
        items: Vec::new(),
        anchors: Vec::new(),
        fg: None,
        bg: None,
        underline: false,
        hl: false,
        hl_just_started: false,
        indent: 0,
        tree_stack: Vec::new(),
    };

    let mut rest = src;
    while !rest.is_empty() {
        let (raw, next) = match rest.find('\n') {
            Some(i) => (&rest[..i], &rest[i + 1..]),
            None => (rest, ""),
        };
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        parse_line(&mut st, raw);
        rest = next;
    }

    Doc {
        text: st.text,
        spans: st.spans,
        lines: st.lines,
        items: st.items,
        anchors: st.anchors,
    }
}

fn parse_line(st: &mut State, line: &str) {
    let mut cur_spans_start = st.spans.len();
    let mut has_visible = false;
    let mut had_code = false;
    let mut emitted_any = false;
    let mut line_indent = st.indent;
    let mut line_hl = st.hl;
    let mut line_parent = None;
    let mut pending_trees: Vec<(usize, i32)> = Vec::new();

    let flush = |st: &mut State,
                 cur_spans_start: &mut usize,
                 has_visible: &mut bool,
                 line_indent: i32,
                 line_hl: &mut bool,
                 line_parent: Option<usize>,
                 pending_trees: &mut Vec<(usize, i32)>| {
        let hl_reset = if *line_hl {
            core::mem::take(&mut st.hl_just_started)
        } else {
            false
        };
        st.lines.push(Line {
            spans: *cur_spans_start..st.spans.len(),
            indent: line_indent,
            centered: false,
            hl: *line_hl,
            hl_reset,
            parent: line_parent,
        });
        for (tid, ti) in pending_trees.drain(..) {
            st.sync_trees(ti);
            st.tree_stack.push((tid, ti));
        }
        *cur_spans_start = st.spans.len();
        *has_visible = false;
        *line_hl = st.hl;
    };

    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let next_dollar = line[i..].find('$').map(|d| i + d);
        let plain_end = next_dollar.unwrap_or(bytes.len());
        if plain_end > i {
            if !has_visible {
                line_indent = st.indent;
                st.sync_trees(line_indent);
                line_parent = st.current_parent();
                has_visible = true;
                line_hl = st.hl;
            }
            if st.hl {
                line_hl = true;
            }
            st.push_plain(cur_spans_start, &line[i..plain_end]);
            i = plain_end;
        }
        if i >= bytes.len() {
            break;
        }
        // `$$` -> düz `$`.
        if i + 1 < bytes.len() && bytes[i + 1] == b'$' {
            if !has_visible {
                line_indent = st.indent;
                st.sync_trees(line_indent);
                line_parent = st.current_parent();
                has_visible = true;
                line_hl = st.hl;
            }
            if st.hl {
                line_hl = true;
            }
            st.push_plain(cur_spans_start, "$");
            i += 2;
            continue;
        }
        let Some((code, after)) = scan_code(line, i) else {
            // Bozuk ya da tanınmayan kod: baştaki `$` metin kalır, arkasından sürer.
            if !has_visible {
                line_indent = st.indent;
                st.sync_trees(line_indent);
                line_parent = st.current_parent();
                has_visible = true;
                line_hl = st.hl;
            }
            if st.hl {
                line_hl = true;
            }
            st.push_plain(cur_spans_start, "$");
            i += 1;
            continue;
        };
        i = after;
        match code {
            Code::Fg(c) => {
                st.fg = c;
                had_code = true;
            }
            Code::Bg(c) => {
                st.bg = c;
                had_code = true;
            }
            Code::Ul(on) => {
                st.underline = on;
                had_code = true;
            }
            Code::Hl(on) => {
                if on && !st.hl {
                    st.hl_just_started = true;
                }
                st.hl = on;
                had_code = true;
            }
            Code::Id(delta) => {
                st.indent = st.indent.saturating_add(delta).max(0);
                had_code = true;
                if !has_visible {
                    line_indent = st.indent;
                    st.sync_trees(line_indent);
                }
            }
            Code::An(name) => {
                had_code = true;
                if !has_visible {
                    st.sync_trees(st.indent);
                }
                let parent = if has_visible { line_parent } else { st.current_parent() };
                st.anchors.push(Anchor { name, line: st.lines.len(), parent });
            }
            Code::TxCx(title) => {
                if has_visible {
                    flush(
                        st,
                        &mut cur_spans_start,
                        &mut has_visible,
                        line_indent,
                        &mut line_hl,
                        line_parent,
                        &mut pending_trees,
                    );
                }
                st.sync_trees(st.indent);
                let parent = st.current_parent();
                let r = st.push_label(&title);
                let span_start = st.spans.len();
                if !r.is_empty() {
                    st.spans.push(Span {
                        text: r,
                        fg: st.fg,
                        bg: st.bg,
                        underline: st.underline,
                        hl: false,
                        kind: SpanKind::Text,
                    });
                }
                st.lines.push(Line {
                    spans: span_start..st.spans.len(),
                    indent: st.indent,
                    centered: true,
                    hl: false,
                    hl_reset: false,
                    parent,
                });
                cur_spans_start = st.spans.len();
                emitted_any = true;
            }
            Code::LinkDoc { text, path, anchor } => {
                if !has_visible {
                    line_indent = st.indent;
                    st.sync_trees(line_indent);
                    line_parent = st.current_parent();
                    has_visible = true;
                    line_hl = st.hl;
                }
                let id = st.items.len();
                st.items.push(Item {
                    kind: ItemKind::OpenDoc { path, anchor },
                    parent: line_parent,
                });
                let r = st.push_label(&text);
                st.spans.push(Span {
                    text: r,
                    fg: st.fg,
                    bg: st.bg,
                    underline: true,
                    hl: false,
                    kind: SpanKind::Link(id),
                });
            }
            Code::LinkEdit { text, path } => {
                if !has_visible {
                    line_indent = st.indent;
                    st.sync_trees(line_indent);
                    line_parent = st.current_parent();
                    has_visible = true;
                    line_hl = st.hl;
                }
                let id = st.items.len();
                st.items.push(Item { kind: ItemKind::EditFile(path), parent: line_parent });
                let r = st.push_label(&text);
                st.spans.push(Span {
                    text: r,
                    fg: st.fg,
                    bg: st.bg,
                    underline: true,
                    hl: false,
                    kind: SpanKind::Link(id),
                });
            }
            Code::Button { text, src } => {
                if !has_visible {
                    line_indent = st.indent;
                    st.sync_trees(line_indent);
                    line_parent = st.current_parent();
                    has_visible = true;
                    line_hl = st.hl;
                }
                let id = st.items.len();
                st.items.push(Item { kind: ItemKind::Run(src), parent: line_parent });
                let r = st.push_label(&text);
                st.spans.push(Span {
                    text: r,
                    fg: st.fg,
                    bg: st.bg,
                    underline: st.underline,
                    hl: false,
                    kind: SpanKind::Button(id),
                });
            }
            Code::Macro { text, src } => {
                if !has_visible {
                    line_indent = st.indent;
                    st.sync_trees(line_indent);
                    line_parent = st.current_parent();
                    has_visible = true;
                    line_hl = st.hl;
                }
                let id = st.items.len();
                st.items.push(Item { kind: ItemKind::Run(src), parent: line_parent });
                let r = st.push_label(&text);
                st.spans.push(Span {
                    text: r,
                    fg: st.fg,
                    bg: st.bg,
                    underline: true,
                    hl: false,
                    kind: SpanKind::Link(id),
                });
            }
            Code::Tr { title, open } => {
                if !has_visible {
                    line_indent = st.indent;
                    st.sync_trees(line_indent);
                    line_parent = st.current_parent();
                    has_visible = true;
                    line_hl = st.hl;
                }
                let id = st.items.len();
                st.items.push(Item { kind: ItemKind::Tree { open }, parent: line_parent });
                let r = st.push_label(&title);
                st.spans.push(Span {
                    text: r,
                    fg: st.fg,
                    bg: st.bg,
                    underline: st.underline,
                    hl: false,
                    kind: SpanKind::Tree(id),
                });
                pending_trees.push((id, line_indent));
            }
        }
    }

    if has_visible {
        flush(
            st,
            &mut cur_spans_start,
            &mut has_visible,
            line_indent,
            &mut line_hl,
            line_parent,
            &mut pending_trees,
        );
    } else if !had_code && !emitted_any {
        // Gerçek boş satır korunur.
        st.sync_trees(st.indent);
        let parent = st.current_parent();
        let hl_reset = if st.hl { core::mem::take(&mut st.hl_just_started) } else { false };
        st.lines.push(Line {
            spans: cur_spans_start..st.spans.len(),
            indent: st.indent,
            centered: false,
            hl: st.hl,
            hl_reset,
            parent,
        });
    } else {
        st.sync_trees(st.indent);
    }
}

/// `start` konumundaki `$` ile başlayan kodu tarar; doğrusal zaman için tırnak
/// içindeki tek `$` derhâl başarısız olur (`$$` kaçış sayılır).
fn scan_code(line: &str, start: usize) -> Option<(Code, usize)> {
    let bytes = line.as_bytes();
    let mut i = start + 1;
    let mut in_quote = false;
    let end = loop {
        if i >= bytes.len() {
            return None;
        }
        let b = bytes[i];
        if in_quote {
            match b {
                b'\\' => {
                    if i + 1 < bytes.len() && matches!(bytes[i + 1], b'"' | b'\\' | b'n') {
                        i += 2;
                    } else {
                        return None;
                    }
                }
                b'$' => {
                    if i + 1 < bytes.len() && bytes[i + 1] == b'$' {
                        i += 2;
                    } else {
                        return None;
                    }
                }
                b'"' => {
                    in_quote = false;
                    i += 1;
                }
                _ => i += 1,
            }
        } else if b == b'"' {
            in_quote = true;
            i += 1;
        } else if b == b'$' {
            break i;
        } else {
            i += 1;
        }
    };
    let code = parse_inner(&line[start + 1..end])?;
    Some((code, end + 1))
}

fn parse_inner(inner: &str) -> Option<Code> {
    let (head, rest) = match inner.find(',') {
        Some(c) => (&inner[..c], Some(&inner[c + 1..])),
        None => (inner, None),
    };
    match head {
        "FG" => match rest {
            None => Some(Code::Fg(None)),
            Some(arg) => Some(Code::Fg(Some(parse_color(arg)?))),
        },
        "BG" => match rest {
            None => Some(Code::Bg(None)),
            Some(arg) => Some(Code::Bg(Some(parse_color(arg)?))),
        },
        "UL" => Some(Code::Ul(parse_bool(rest?)?)),
        "HL" => Some(Code::Hl(parse_bool(rest?)?)),
        "ID" => Some(Code::Id(rest?.trim().parse::<i32>().ok()?)),
        "TX+CX" => {
            let (s, tail) = parse_quoted(rest?)?;
            tail.trim().is_empty().then_some(Code::TxCx(s))
        }
        "AN" => {
            let (s, tail) = parse_quoted(rest?)?;
            tail.trim().is_empty().then_some(Code::An(s))
        }
        "TR" => {
            let (title, tail) = parse_quoted(rest?)?;
            tail.trim().is_empty().then_some(Code::Tr { title, open: false })
        }
        "TR+UC" => {
            let (title, tail) = parse_quoted(rest?)?;
            tail.trim().is_empty().then_some(Code::Tr { title, open: true })
        }
        "LK" => {
            let (text, tail) = parse_quoted(rest?)?;
            if !has_visible_char(&text) {
                return None;
            }
            let target = parse_named_arg(tail, "A=")?;
            if let Some(fi) = target.strip_prefix("FI:") {
                let (path, anchor) = match fi.split_once(',') {
                    Some((p, a)) => (p, Some(a)),
                    None => (fi, None),
                };
                if anchor == Some("") || (path.is_empty() && anchor.is_none()) {
                    return None;
                }
                Some(Code::LinkDoc {
                    text,
                    path: String::from(path),
                    anchor: anchor.map(String::from),
                })
            } else if let Some(fa) = target.strip_prefix("FA:") {
                (!fa.is_empty()).then(|| Code::LinkEdit { text, path: String::from(fa) })
            } else {
                None
            }
        }
        "BT" => {
            let (text, tail) = parse_quoted(rest?)?;
            let src = parse_named_arg(tail, "LM=")?;
            Some(Code::Button { text, src })
        }
        "MA" => {
            let (text, tail) = parse_quoted(rest?)?;
            if !has_visible_char(&text) {
                return None;
            }
            let src = parse_named_arg(tail, "LM=")?;
            Some(Code::Macro { text, src })
        }
        _ => None,
    }
}

fn has_visible_char(s: &str) -> bool {
    s.chars().any(|c| c >= ' ' || c == '\t' || c == '\n')
}

fn parse_color(arg: &str) -> Option<u8> {
    let s = arg.trim();
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u8>().ok().filter(|&n| n < 23)
}

fn parse_bool(arg: &str) -> Option<bool> {
    match arg.trim() {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    }
}

fn parse_named_arg(tail: &str, key: &str) -> Option<String> {
    let tail = tail.trim_start_matches(' ').strip_prefix(',')?;
    let tail = tail.trim_start_matches(' ').strip_prefix(key)?;
    let (val, rest) = parse_quoted(tail)?;
    rest.trim().is_empty().then_some(val)
}

/// Tırnak içindeki kaçışlar: `\"`, `\\`, `\n`, `$$`.
fn parse_quoted(s: &str) -> Option<(String, &str)> {
    let s = s.trim_start_matches(' ');
    let rest = s.strip_prefix('"')?;
    let bytes = rest.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return Some((out, &rest[i + 1..])),
            b'\\' => {
                if i + 1 >= bytes.len() {
                    return None;
                }
                match bytes[i + 1] {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'n' => out.push('\n'),
                    _ => return None,
                }
                i += 2;
            }
            b'$' => {
                if i + 1 >= bytes.len() || bytes[i + 1] != b'$' {
                    return None;
                }
                out.push('$');
                i += 2;
            }
            _ => {
                let c = rest[i..].chars().next()?;
                out.push(c);
                i += c.len_utf8();
            }
        }
    }
    None
}
