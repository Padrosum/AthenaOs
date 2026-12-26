//! Ayrıştırıcı ve derleyici özyinelemelidir; çok iç içe kaynak çekirdekteki 1 MB'lık görev
//! yığınını taşırırdı. Burada kaynak ayrıştırılmadan önce gereken yığın üstten kestirilir.
use crate::error::{Error, Result, Span};
use crate::token::{Token, TokenKind as K};
use std::prelude::*;

/// Ölçülen değerler (x86_64-unknown-uefi, release), bayt: parantez 8500, `{` 3300,
/// `if` 2700, tekli işleç 1400, ikili işleç 400. Aşağıdakiler bunlardan biraz büyüktür.
const BRACKET: usize = 10_000;
const BLOCK: usize = 4_000;
const STMT: usize = 3_000;
const OP: usize = 1_600;
const LIMIT: usize = 800_000;
/// Derleyiciden sonra yürütmeye kalan yığın.
const KALAN: usize = 200_000;

/// Açık bir parantezin içi.
#[derive(Default)]
struct Level {
    /// Şimdiki ifadenin işleçleri ve onun içindeki en derin parantez.
    ops: usize,
    inner: usize,
    /// Virgül ya da `;` ile bitmiş kardeşlerin en derini.
    done: usize,
}

impl Level {
    fn next(&mut self) {
        self.done = self.peak();
        (self.ops, self.inner) = (0, 0);
    }
    fn peak(&self) -> usize {
        self.done.max(self.ops + self.inner)
    }
}

pub fn check(tokens: &[Token]) -> Result<()> {
    // Arkheos betiğinin içinden derlenirken yığının bir bölümü doludur.
    let limit = LIMIT.min((std::hal::get().yigin)().saturating_sub(KALAN));
    let mut open: Vec<(Level, usize)> = Vec::new();
    let mut l = Level::default();
    for (i, t) in tokens.iter().enumerate() {
        // `else` ve `catch` kendinden önceki deyimin içindedir.
        let goes_on = || matches!(tokens.get(i + 1).map(|t| &t.kind), Some(K::Else | K::Catch));
        match &t.kind {
            K::LParen | K::LBracket | K::LBrace => {
                let cost = if t.kind == K::LBrace { BLOCK } else { BRACKET };
                // Arka arkaya gelen parantezler de (`a[0][0]`) ağacı derinleştirir.
                l.ops += OP;
                open.push((core::mem::take(&mut l), cost));
            }
            K::RParen | K::RBracket | K::RBrace => {
                if let Some((mut up, cost)) = open.pop() {
                    up.inner = up.inner.max(l.peak() + cost);
                    l = up;
                }
                if t.kind == K::RBrace && !goes_on() {
                    l.next();
                }
            }
            K::Semicolon if goes_on() => {}
            K::Semicolon | K::Comma => l.next(),
            K::If | K::While | K::For | K::Do | K::Switch | K::Try => l.ops += STMT,
            K::Ident(_) | K::Int(_) | K::Float(_) | K::String(_) | K::Char(_) => {}
            K::Colon | K::Case | K::Default | K::Eof => {}
            k if k.is_type_kw() => {}
            _ => l.ops += OP,
        }
        if l.peak() > limit {
            return Err(too_deep(t.span.clone()));
        }
    }
    // Kapanmamış parantezler de sayılır: ayrıştırıcı sonuna kadar iner.
    while let Some((mut up, cost)) = open.pop() {
        up.inner = up.inner.max(l.peak() + cost);
        l = up;
    }
    match tokens.last() {
        Some(t) if l.peak() > limit => Err(too_deep(t.span.clone())),
        _ => Ok(()),
    }
}

fn too_deep(span: Span) -> Error {
    Error::at(span, "kaynak çok iç içe; ifadeyi ya da blokları bölün")
}

#[cfg(test)]
mod tests {
    use crate::parse_source;
    use std::prelude::*;

    fn ok(src: &str) -> bool {
        match parse_source(src, "t") {
            Ok(_) => true,
            Err(e) => !e.message.contains("iç içe"),
        }
    }

    #[test]
    fn olagan_kaynak_gecer() {
        let elseif = "if (x == 1) { y = 2; } ".to_string() + &"else if (x == 2) { y = a[3] + 1; } ".repeat(60);
        assert!(ok(&("I64 x, y, a[9]; ".to_string() + &elseif)));
        assert!(ok(&("I64 x = 1".to_string() + &" + 1".repeat(400) + ";")));
        assert!(ok(&format!("I64 x = {}1{};", "(".repeat(40), ")".repeat(40))));
        assert!(ok(&"U0 F(I64 a) { if (a) { a = (a + 1) * 2; } }\n".repeat(3000)));
        assert!(ok(&("I64 a[9000] = {".to_string() + &"-1, ".repeat(8999) + "1};")));
    }

    #[test]
    fn derin_kaynak_reddedilir() {
        for (a, m, b) in [
            ("(", "1", ")"), ("a[", "0", "]"), ("- ", "1", ""), ("", "1", "+1"), ("{", "1;", "}"),
            ("if(1) ", "1;", ""), ("if(0) 1; else ", "1;", ""), ("(", "", ""), ("", "a", "[0]"),
            ("try ", "1;", " catch 1;"),
        ] {
            assert!(!ok(&format!("{}{m}{};", a.repeat(5000), b.repeat(5000))), "{a}{m}{b}");
        }
        assert!(!ok(&format!("I64 {}a;", "*".repeat(5000))));
    }
}
