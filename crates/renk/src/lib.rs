//! HolyC sözdizimi renklendirmesi; editör satır satır çağırır.
//! Kurallar `crates/holyp/src/lexer.rs` ile aynıdır.
#![no_std]
extern crate alloc;

use alloc::vec::Vec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Keyword,
    Type,
    Number,
    Text,
    Comment,
    Directive,
}

/// Satırlar arasında taşınan durum (açık blok yorumu gibi).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct State {
    pub block_comment: bool,
    /// Açık kalan dizgi ya da karakter sabitinin tırnağı.
    quote: Option<char>,
    /// `#` görüldü, adı bekleniyor (ad sonraki satırda da olabilir).
    hash: bool,
}

/// `out`u temizler ve satırdaki her `char` için bir tür yazar.
pub fn line(state: &mut State, text: &[char], out: &mut Vec<Kind>) {
    out.clear();
    out.resize(text.len(), Kind::Plain);
    let at = |i: usize| text.get(i).copied().unwrap_or('\0');
    let mut i = 0;
    while i < text.len() {
        let start = i;
        let c = text[i];
        let kind = if state.block_comment {
            i = comment_end(state, text, i);
            Kind::Comment
        } else if let Some(q) = state.quote {
            i = quote_end(state, q, text, i);
            Kind::Text
        } else if c == '/' && at(i + 1) == '/' {
            while i < text.len() && text[i] != '\n' {
                i += 1;
            }
            Kind::Comment
        } else if c == '/' && at(i + 1) == '*' {
            state.block_comment = true;
            i = comment_end(state, text, i + 2);
            Kind::Comment
        } else if matches!(c, ' ' | '\t' | '\r' | '\n') {
            // Boşluk `#` bekleyişini bozmaz.
            i += 1;
            continue;
        } else {
            let after_hash = core::mem::take(&mut state.hash);
            if c == '"' || c == '\'' {
                state.quote = Some(c);
                i = quote_end(state, c, text, i + 1);
                Kind::Text
            } else if c == '#' {
                state.hash = true;
                i += 1;
                Kind::Directive
            } else if c.is_ascii_digit() || (c == '.' && at(i + 1).is_ascii_digit()) {
                i = number_end(text, i);
                Kind::Number
            } else if is_word(c) {
                while i < text.len() && is_word(text[i]) {
                    i += 1;
                }
                word(&text[start..i], after_hash)
            } else {
                // `...` tek parça; ardındaki rakam sayıya `.` vermez.
                i += if c == '.' && at(i + 1) == '.' && at(i + 2) == '.' {
                    3
                } else {
                    1
                };
                Kind::Plain
            }
        };
        out[start..i].fill(kind);
    }
}

/// Arkheos betiğinin satırı; satırlar arasında durum taşınmaz. `anahtar`: dilin sözcükleri.
pub fn betik(text: &[char], anahtar: &[&str], out: &mut Vec<Kind>) {
    out.clear();
    out.resize(text.len(), Kind::Plain);
    let at = |i: usize| text.get(i).copied().unwrap_or('\0');
    let mut i = 0;
    let mut bas = true;
    while i < text.len() {
        let (start, c) = (i, text[i]);
        let kind = match c {
            ' ' | '\t' | '\r' | '\n' => {
                i += 1;
                continue;
            }
            '#' => {
                i = text.len();
                Kind::Comment
            }
            '$' if bas => {
                i = text.len();
                Kind::Directive
            }
            '"' | '\'' => {
                i += 1;
                while i < text.len() && text[i] != c {
                    i += if text[i] == '\\' && c == '"' { 2 } else { 1 };
                }
                i = (i + 1).min(text.len());
                Kind::Text
            }
            c if c.is_ascii_digit() => {
                // `1..5`: noktadan sonra rakam yoksa sayı bitmiştir.
                while at(i).is_ascii_digit() || at(i) == '_' || at(i) == '.' && at(i + 1).is_ascii_digit() {
                    i += 1;
                }
                Kind::Number
            }
            c if is_word(c) => {
                while is_word(at(i)) {
                    i += 1;
                }
                let nokta = start > 0 && text[start - 1] == '.' && (start < 2 || text[start - 2] != '.');
                let ad = &text[start..i];
                if !nokta && anahtar.iter().any(|k| k.chars().eq(ad.iter().copied())) { Kind::Keyword } else { Kind::Plain }
            }
            _ => {
                i += 1;
                Kind::Plain
            }
        };
        out[start..i].fill(kind);
        bas = false;
    }
}

/// Lexer yalnız ASCII ad kabul eder; Türkçe harfli sözcük hatalıdır, ama
/// içinden anahtar sözcük boyanmasın diye bütün sayılır.
fn is_word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// Blok yorumu iç içe geçmez: ilk `*/` kapatır.
fn comment_end(state: &mut State, text: &[char], mut i: usize) -> usize {
    while i < text.len() {
        if text[i] == '*' && text.get(i + 1) == Some(&'/') {
            state.block_comment = false;
            return i + 2;
        }
        i += 1;
    }
    i
}

/// Kapanmayan tırnak sonraki satıra taşar. Satır sonundaki `\` satır sonunu
/// yutar, sonraki satıra etkisi yoktur.
fn quote_end(state: &mut State, quote: char, text: &[char], mut i: usize) -> usize {
    while i < text.len() {
        if text[i] == '\\' {
            i += 2;
        } else if text[i] == quote {
            state.quote = None;
            return i + 1;
        } else {
            i += 1;
        }
    }
    text.len()
}

/// Eksik sayılar (`0x`, `1e`) da sayı boyanır.
fn number_end(text: &[char], mut i: usize) -> usize {
    let at = |i: usize| text.get(i).copied().unwrap_or('\0');
    let run = |mut i: usize, ok: fn(&char) -> bool| {
        while ok(&at(i)) {
            i += 1;
        }
        i
    };
    if at(i) == '0' {
        match at(i + 1) {
            'x' | 'X' => return run(i + 2, char::is_ascii_hexdigit),
            'b' | 'B' => return run(i + 2, |c| matches!(c, '0' | '1')),
            _ => {}
        }
    }
    i = run(i, char::is_ascii_digit);
    if at(i) == '.' && at(i + 1).is_ascii_digit() {
        i = run(i + 1, char::is_ascii_digit);
    }
    if matches!(at(i), 'e' | 'E') {
        i += 1;
        if matches!(at(i), '+' | '-') {
            i += 1;
        }
        i = run(i, char::is_ascii_digit);
    }
    i
}

const TYPES: &[&str] = &[
    "U0", "I0", "I8", "U8", "I16", "U16", "I32", "U32", "I64", "U64", "F64", "Bool", "bool", "char",
];

const KEYWORDS: &[&str] = &[
    "TRUE",
    "true",
    "FALSE",
    "false",
    "if",
    "else",
    "while",
    "for",
    "do",
    "switch",
    "case",
    "default",
    "break",
    "return",
    "goto",
    "class",
    "union",
    "public",
    "extern",
    "sizeof",
    "offset",
    "start",
    "end",
    "try",
    "catch",
    "throw",
    "lastclass",
    "no_warn",
];

const DIRECTIVES: &[&str] = &[
    "include",
    "define",
    "exe",
    "assert",
    "help_index",
    "help_file",
];

fn word(w: &[char], after_hash: bool) -> Kind {
    let is = |list: &[&str]| list.iter().any(|s| s.chars().eq(w.iter().copied()));
    if after_hash && is(DIRECTIVES) {
        Kind::Directive
    } else if is(TYPES) {
        Kind::Type
    } else if is(KEYWORDS) {
        Kind::Keyword
    } else {
        Kind::Plain
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;

    /// Her tür bir harf: . k t n s c d
    fn run(state: &mut State, src: &str) -> String {
        let text: Vec<char> = src.chars().collect();
        let mut out = Vec::new();
        line(state, &text, &mut out);
        out.iter()
            .map(|k| match k {
                Kind::Plain => '.',
                Kind::Keyword => 'k',
                Kind::Type => 't',
                Kind::Number => 'n',
                Kind::Text => 's',
                Kind::Comment => 'c',
                Kind::Directive => 'd',
            })
            .collect()
    }

    fn one(src: &str) -> String {
        run(&mut State::default(), src)
    }

    #[test]
    fn sozcukler() {
        assert_eq!(one("I64 ifx=if_;"), "ttt ........".replace(' ', "."));
        assert_eq!(one("if(U0)"), "kk.tt.");
        assert_eq!(one("şif ağfor"), ".........");
    }

    #[test]
    fn sayilar() {
        assert_eq!(one("0xFf 0b102"), "nnnn.nnnnn");
        assert_eq!(one("1.5e-3+.5 a1"), "nnnnnn.nn...");
        assert_eq!(one("1. 2if"), "n..nkk");
    }

    #[test]
    fn dizgi_ve_yorum() {
        assert_eq!(one(r#""a\"$FG,4$" 'AB' x"#), "sssssssssss.ssss..");
        assert_eq!(one("/* /* */ if // \"x"), "cccccccc.kk.ccccc");
        assert_eq!(one("#include \"a\""), "dddddddd.sss");
        assert_eq!(one("include"), ".......");
    }

    #[test]
    fn satirlar_arasi() {
        let mut s = State::default();
        assert_eq!(run(&mut s, "x /*/"), "..ccc");
        assert!(s.block_comment);
        assert_eq!(run(&mut s, "*/ \"ab\\"), "cc.ssss");
        assert_eq!(run(&mut s, "\" #"), "s.d");
        assert_eq!(run(&mut s, "define"), "dddddd");
        assert!(s == State::default());
    }

    #[test]
    fn arkheos_betigi() {
        let tur = |s: &str| {
            let (t, mut o) = (s.chars().collect::<Vec<_>>(), Vec::new());
            betik(&t, &["eğer", "son", "her"], &mut o);
            o.iter()
                .map(|k| match k {
                    Kind::Plain => '.',
                    Kind::Keyword => 'k',
                    Kind::Number => 'n',
                    Kind::Text => 't',
                    Kind::Comment => 'c',
                    Kind::Directive => 'd',
                    Kind::Type => '?',
                })
                .collect::<alloc::string::String>()
        };
        assert_eq!(tur("eğer x.son > 1..25 # not"), "kkkk.........n..nn.ccccc");
        assert_eq!(tur("yaz \"a \\\"son #{x}\" son"), "....tttttttttttttt.kkk");
        assert_eq!(tur("  $ ls \"a"), "..ddddddd");
        assert_eq!(tur("\"açık \\"), "ttttttt");
        assert_eq!(tur(""), "");
    }
}
