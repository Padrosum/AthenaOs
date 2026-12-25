//! Renklendiriciyi holyp'nin gerçek lexer'ıyla karakter karakter karşılaştırır.
//! Lexer dışa açık olmadığı için kaynak dosyaları buraya doğrudan alınır.

use std::fs;
use std::path::{Path, PathBuf};

use renk::{Kind, State};

#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../holyp/src/error.rs"]
mod error;
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../holyp/src/token.rs"]
mod token;

/// Sözcükleyici belleği sorar; konakta sınır yok.
mod memory {
    pub fn room(_: usize) -> crate::error::Result<()> {
        Ok(())
    }
}

#[allow(dead_code)]
#[allow(clippy::items_after_test_module)]
mod lexer {
    include!("../../holyp/src/lexer.rs");

    use renk::Kind;

    /// Her bayt için lexer'a göre tür; lexer hata verirse `None`.
    pub fn kinds(src: &str) -> Option<Vec<Kind>> {
        let mut lx = Lexer::new(src, "t.HC");
        let mut out = vec![Kind::Plain; src.len()];
        let mut hash = false;
        loop {
            let a = lx.pos;
            lx.skip_ws_and_comments().ok()?;
            out[a..lx.pos].fill(Kind::Comment);
            // Atlanan parçada yorum dışındaki boşluklar düz kalır.
            plain_spaces(&src[a..lx.pos], &mut out[a..lx.pos]);
            let Some(c) = lx.peek() else {
                return Some(out);
            };
            let start = lx.pos;
            let after_hash = std::mem::take(&mut hash);
            let kind = if c == b'#' {
                lx.bump();
                hash = true;
                Kind::Directive
            } else {
                let t = lx.next_token().ok()?.kind;
                match t {
                    TokenKind::Ident(s)
                        if after_hash
                            && matches!(
                                s.as_str(),
                                "include"
                                    | "define"
                                    | "exe"
                                    | "assert"
                                    | "help_index"
                                    | "help_file"
                            ) =>
                    {
                        Kind::Directive
                    }
                    TokenKind::Ident(_) => Kind::Plain,
                    TokenKind::String(_) | TokenKind::Char(_) => Kind::Text,
                    TokenKind::Int(_) | TokenKind::Float(_) => Kind::Number,
                    TokenKind::U0
                    | TokenKind::I0
                    | TokenKind::I8
                    | TokenKind::U8
                    | TokenKind::I16
                    | TokenKind::U16
                    | TokenKind::I32
                    | TokenKind::U32
                    | TokenKind::I64
                    | TokenKind::U64
                    | TokenKind::F64
                    | TokenKind::Bool
                    | TokenKind::CharKw => Kind::Type,
                    _ if c.is_ascii_alphabetic() || c == b'_' => Kind::Keyword,
                    _ => Kind::Plain,
                }
            };
            out[start..lx.pos].fill(kind);
        }
    }

    fn plain_spaces(skipped: &str, out: &mut [Kind]) {
        let b = skipped.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i..].starts_with(b"//") {
                i += skipped[i..].find('\n').unwrap_or(b.len() - i);
            } else if b[i..].starts_with(b"/*") {
                i += skipped[i + 2..].find("*/").map_or(b.len() - i, |n| n + 4);
            } else {
                out[i] = Kind::Plain;
                i += 1;
            }
        }
    }
}

/// Lexer'ın bayt türlerini satır satır `char` türlerine çevirip karşılaştırır.
fn compare(src: &str, expected: &[Kind], name: &str) {
    let mut state = State::default();
    let mut out = Vec::new();
    let mut offset = 0;
    for (n, l) in src.split('\n').enumerate() {
        let chars: Vec<char> = l.chars().collect();
        renk::line(&mut state, &chars, &mut out);
        let want: Vec<Kind> = l
            .char_indices()
            .map(|(i, _)| expected[offset + i])
            .collect();
        assert_eq!(out, want, "{name}:{} {l:?}\nkaynak: {src:?}", n + 1);
        offset += l.len() + 1;
    }
}

fn hc_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            hc_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "HC") {
            out.push(p);
        }
    }
}

#[test]
fn hc_dosyalari_lexer_ile_ayni() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for dir in ["disk", "crates/holyp/tests/compat"] {
        let mut files = Vec::new();
        hc_files(&root.join(dir), &mut files);
        assert!(!files.is_empty(), "{dir} boş");
        for f in files {
            let src = fs::read_to_string(&f).unwrap();
            let name = f.display().to_string();
            let want = lexer::kinds(&src).unwrap_or_else(|| panic!("lexer hatası: {name}"));
            compare(&src, &want, &name);
        }
    }
}

const PIECES: &[&str] = &[
    "a", "b", "e", "x", "f", "_", "0", "1", "7", ".", "..", "+", "-", "*", "/", "=", "#", "\"",
    "'", "\\", "$", " ", "\t", "\r", "\n", "(", "if", "I64", "include", "define", "true", "//",
    "/*", "*/", "0x", "0b", "ş", "İ", "€", "@", "\0",
];

fn rnd(seed: &mut u64) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed as usize
}

#[test]
fn rastgele_girdi() {
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut compared = 0;
    let mut out = Vec::new();
    for _ in 0..200_000 {
        let n = rnd(&mut seed) % 16;
        let src: String = (0..n)
            .map(|_| PIECES[rnd(&mut seed) % PIECES.len()])
            .collect();

        // Geçersiz girdide de panik yok, her `char`a bir tür.
        let chars: Vec<char> = src.chars().collect();
        renk::line(&mut State::default(), &chars, &mut out);
        assert_eq!(out.len(), chars.len(), "{src:?}");

        // Lexer `\` + ASCII dışı harfte panikliyor; o girdi karşılaştırılmaz.
        if src.contains("\\ş") || src.contains("\\İ") || src.contains("\\€") {
            continue;
        }
        if let Some(want) = lexer::kinds(&src) {
            compare(&src, &want, "rastgele");
            compared += 1;
        }
    }
    assert!(compared > 10_000, "{compared}");
}
