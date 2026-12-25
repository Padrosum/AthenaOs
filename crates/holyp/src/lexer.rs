#[allow(unused_imports)]
use std::prelude::*;
use crate::error::{Error, Result, Span};
use crate::token::{Token, TokenKind};

pub struct Lexer<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    line: u32,
    col: u32,
    file: String,
}

impl<'a> Lexer<'a> {
    pub fn new(src: &'a str, file: impl Into<String>) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
            line: 1,
            col: 1,
            file: file.into(),
        }
    }

    pub fn tokenize(mut self) -> Result<Vec<Token>> {
        crate::memory::room(self.src.len() * 16)?;
        let mut tokens = Vec::new();
        loop {
            if tokens.len() == tokens.capacity() {
                crate::memory::room(tokens.len() * 4 * size_of::<Token>())?;
            }
            let tok = self.next_token()?;
            let eof = matches!(tok.kind, TokenKind::Eof);
            tokens.push(tok);
            if eof {
                break;
            }
        }
        Ok(tokens)
    }

    fn span_at(&self, line: u32, col: u32) -> Span {
        Span::new(self.file.clone(), line, col)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn peek_n(&self, n: usize) -> Option<u8> {
        self.bytes.get(self.pos + n).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let c = self.peek()?;
        self.pos += 1;
        if c == b'\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    fn skip_ws_and_comments(&mut self) -> Result<()> {
        loop {
            match self.peek() {
                Some(b' ') | Some(b'\t') | Some(b'\r') | Some(b'\n') => {
                    self.bump();
                }
                Some(b'/') if self.peek_n(1) == Some(b'/') => {
                    self.bump();
                    self.bump();
                    while let Some(c) = self.peek() {
                        if c == b'\n' {
                            break;
                        }
                        self.bump();
                    }
                }
                Some(b'/') if self.peek_n(1) == Some(b'*') => {
                    let line = self.line;
                    let col = self.col;
                    self.bump();
                    self.bump();
                    loop {
                        match self.peek() {
                            None => {
                                return Err(Error::at(
                                    self.span_at(line, col),
                                    "unterminated block comment",
                                ));
                            }
                            Some(b'*') if self.peek_n(1) == Some(b'/') => {
                                self.bump();
                                self.bump();
                                break;
                            }
                            _ => {
                                self.bump();
                            }
                        }
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    fn next_token(&mut self) -> Result<Token> {
        self.skip_ws_and_comments()?;
        let line = self.line;
        let col = self.col;
        let span = self.span_at(line, col);

        let Some(c) = self.peek() else {
            return Ok(Token::new(TokenKind::Eof, span));
        };

        match c {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => Ok(Token::new(self.ident(), span)),
            b'0'..=b'9' => self.number(span),
            b'.' if matches!(self.peek_n(1), Some(b'0'..=b'9')) => self.number(span),
            b'"' => self.string(span),
            b'\'' => self.char_lit(span),
            b'#' => {
                self.bump();
                self.skip_ws_and_comments()?;
                if matches!(self.peek(), Some(b'a'..=b'z' | b'A'..=b'Z' | b'_')) {
                    let kind = self.ident();
                    match kind {
                        TokenKind::Ident(s) if s == "include" => {
                            Ok(Token::new(TokenKind::Include, span))
                        }
                        TokenKind::Ident(s) if s == "define" => {
                            Ok(Token::new(TokenKind::Define, span))
                        }
                        TokenKind::Ident(s) if s == "exe" => Ok(Token::new(TokenKind::Exe, span)),
                        TokenKind::Ident(s) if s == "assert" => {
                            Ok(Token::new(TokenKind::Assert, span))
                        }
                        TokenKind::Ident(s) if s == "help_index" => {
                            Ok(Token::new(TokenKind::HelpIndex, span))
                        }
                        TokenKind::Ident(s) if s == "help_file" => {
                            Ok(Token::new(TokenKind::HelpFile, span))
                        }
                        other => {
                            // Put back as Hash then ident is awkward; treat unknown as hash+ident
                            // We already consumed the ident. Surface as Include-like error later.
                            Ok(Token::new(other, span))
                        }
                    }
                } else {
                    Ok(Token::new(TokenKind::Hash, span))
                }
            }
            b'+' => Ok(self.op3(
                span,
                b'+',
                TokenKind::Plus,
                TokenKind::PlusPlus,
                TokenKind::PlusEq,
            )),
            b'-' => {
                self.bump();
                match self.peek() {
                    Some(b'-') => {
                        self.bump();
                        Ok(Token::new(TokenKind::MinusMinus, span))
                    }
                    Some(b'=') => {
                        self.bump();
                        Ok(Token::new(TokenKind::MinusEq, span))
                    }
                    Some(b'>') => {
                        self.bump();
                        Ok(Token::new(TokenKind::Arrow, span))
                    }
                    _ => Ok(Token::new(TokenKind::Minus, span)),
                }
            }
            b'*' => Ok(self.op2(span, TokenKind::Star, TokenKind::StarEq)),
            b'/' => Ok(self.op2(span, TokenKind::Slash, TokenKind::SlashEq)),
            b'%' => Ok(self.op2(span, TokenKind::Percent, TokenKind::PercentEq)),
            b'`' => {
                self.bump();
                Ok(Token::new(TokenKind::Backtick, span))
            }
            b'=' => Ok(self.op2(span, TokenKind::Eq, TokenKind::EqEq)),
            b'!' => Ok(self.op2(span, TokenKind::Bang, TokenKind::BangEq)),
            b'<' => {
                self.bump();
                match self.peek() {
                    Some(b'<') => {
                        self.bump();
                        if self.peek() == Some(b'=') {
                            self.bump();
                            Ok(Token::new(TokenKind::ShlEq, span))
                        } else {
                            Ok(Token::new(TokenKind::Shl, span))
                        }
                    }
                    Some(b'=') => {
                        self.bump();
                        Ok(Token::new(TokenKind::Le, span))
                    }
                    _ => Ok(Token::new(TokenKind::Lt, span)),
                }
            }
            b'>' => {
                self.bump();
                match self.peek() {
                    Some(b'>') => {
                        self.bump();
                        if self.peek() == Some(b'=') {
                            self.bump();
                            Ok(Token::new(TokenKind::ShrEq, span))
                        } else {
                            Ok(Token::new(TokenKind::Shr, span))
                        }
                    }
                    Some(b'=') => {
                        self.bump();
                        Ok(Token::new(TokenKind::Ge, span))
                    }
                    _ => Ok(Token::new(TokenKind::Gt, span)),
                }
            }
            b'&' => Ok(self.op3(
                span,
                b'&',
                TokenKind::Amp,
                TokenKind::AmpAmp,
                TokenKind::AmpEq,
            )),
            b'|' => Ok(self.op3(
                span,
                b'|',
                TokenKind::Pipe,
                TokenKind::PipePipe,
                TokenKind::PipeEq,
            )),
            b'^' => Ok(self.op3(
                span,
                b'^',
                TokenKind::Caret,
                TokenKind::CaretCaret,
                TokenKind::CaretEq,
            )),
            b'~' => {
                self.bump();
                Ok(Token::new(TokenKind::Tilde, span))
            }
            b'.' => {
                self.bump();
                if self.peek() == Some(b'.') && self.peek_n(1) == Some(b'.') {
                    self.bump();
                    self.bump();
                    Ok(Token::new(TokenKind::Ellipsis, span))
                } else {
                    Ok(Token::new(TokenKind::Dot, span))
                }
            }
            b',' => {
                self.bump();
                Ok(Token::new(TokenKind::Comma, span))
            }
            b';' => {
                self.bump();
                Ok(Token::new(TokenKind::Semicolon, span))
            }
            b':' => {
                self.bump();
                Ok(Token::new(TokenKind::Colon, span))
            }
            b'?' => {
                self.bump();
                Ok(Token::new(TokenKind::Question, span))
            }
            b'(' => {
                self.bump();
                Ok(Token::new(TokenKind::LParen, span))
            }
            b')' => {
                self.bump();
                Ok(Token::new(TokenKind::RParen, span))
            }
            b'{' => {
                self.bump();
                Ok(Token::new(TokenKind::LBrace, span))
            }
            b'}' => {
                self.bump();
                Ok(Token::new(TokenKind::RBrace, span))
            }
            b'[' => {
                self.bump();
                Ok(Token::new(TokenKind::LBracket, span))
            }
            b']' => {
                self.bump();
                Ok(Token::new(TokenKind::RBracket, span))
            }
            other => Err(Error::at(
                span,
                format!("unexpected character '{}'", other as char),
            )),
        }
    }

    fn op2(&mut self, span: Span, alone: TokenKind, eq: TokenKind) -> Token {
        self.bump();
        if self.peek() == Some(b'=') {
            self.bump();
            Token::new(eq, span)
        } else {
            Token::new(alone, span)
        }
    }

    fn op3(
        &mut self,
        span: Span,
        doubled: u8,
        alone: TokenKind,
        twice: TokenKind,
        eq: TokenKind,
    ) -> Token {
        self.bump();
        if self.peek() == Some(doubled) {
            self.bump();
            Token::new(twice, span)
        } else if self.peek() == Some(b'=') {
            self.bump();
            Token::new(eq, span)
        } else {
            Token::new(alone, span)
        }
    }

    fn ident(&mut self) -> TokenKind {
        let start = self.pos;
        while matches!(
            self.peek(),
            Some(b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_')
        ) {
            self.bump();
        }
        let s = &self.src[start..self.pos];
        keyword(s)
    }

    fn number(&mut self, span: Span) -> Result<Token> {
        let start = self.pos;

        if self.peek() == Some(b'0') {
            match self.peek_n(1) {
                Some(b'x') | Some(b'X') => {
                    self.bump();
                    self.bump();
                    let hex_start = self.pos;
                    while matches!(self.peek(), Some(b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F')) {
                        self.bump();
                    }
                    let digits = &self.src[hex_start..self.pos];
                    if digits.is_empty() {
                        return Err(Error::at(span, "invalid hex literal"));
                    }
                    let n = u64::from_str_radix(digits, 16)
                        .map_err(|_| Error::at(span.clone(), "hex literal out of range"))?;
                    return Ok(Token::new(TokenKind::Int(n as i64), span));
                }
                Some(b'b') | Some(b'B') => {
                    self.bump();
                    self.bump();
                    let bin_start = self.pos;
                    while matches!(self.peek(), Some(b'0' | b'1')) {
                        self.bump();
                    }
                    let digits = &self.src[bin_start..self.pos];
                    if digits.is_empty() {
                        return Err(Error::at(span, "invalid binary literal"));
                    }
                    let n = u64::from_str_radix(digits, 2)
                        .map_err(|_| Error::at(span.clone(), "binary literal out of range"))?;
                    return Ok(Token::new(TokenKind::Int(n as i64), span));
                }
                _ => {}
            }
        }

        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.bump();
        }

        let mut is_float = false;
        if self.peek() == Some(b'.') && matches!(self.peek_n(1), Some(b'0'..=b'9')) {
            is_float = true;
            self.bump();
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.bump();
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            is_float = true;
            self.bump();
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.bump();
            }
            let exp_start = self.pos;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.bump();
            }
            if self.pos == exp_start {
                return Err(Error::at(span, "invalid exponent"));
            }
        }

        let text = &self.src[start..self.pos];
        if is_float {
            let n: f64 = text
                .parse()
                .map_err(|_| Error::at(span.clone(), "invalid float literal"))?;
            Ok(Token::new(TokenKind::Float(n), span))
        } else {
            let n: u64 = text
                .parse()
                .map_err(|_| Error::at(span.clone(), "integer literal out of range"))?;
            Ok(Token::new(TokenKind::Int(n as i64), span))
        }
    }

    fn string(&mut self, span: Span) -> Result<Token> {
        self.bump(); // "
        let mut out = String::new();
        loop {
            match self.peek() {
                None => return Err(Error::at(span, "unterminated string")),
                Some(b'"') => {
                    self.bump();
                    break;
                }
                Some(b'\\') => {
                    self.bump();
                    out.push(self.escape(span.clone())?);
                }
                Some(b'$') if self.peek_n(1) == Some(b'$') => {
                    self.bump();
                    self.bump();
                    out.push('$');
                }
                Some(_) => {
                    let ch = self.bump_char();
                    out.push(ch);
                }
            }
        }
        Ok(Token::new(TokenKind::String(out), span))
    }

    fn char_lit(&mut self, span: Span) -> Result<Token> {
        self.bump(); // '
        let mut bytes: Vec<u8> = Vec::new();
        loop {
            match self.peek() {
                None => return Err(Error::at(span, "unterminated character literal")),
                Some(b'\'') => {
                    self.bump();
                    break;
                }
                Some(b'\\') => {
                    self.bump();
                    let ch = self.escape(span.clone())?;
                    let mut buf = [0u8; 4];
                    let s = ch.encode_utf8(&mut buf);
                    bytes.extend_from_slice(s.as_bytes());
                }
                Some(_) => {
                    let ch = self.bump_char();
                    let mut buf = [0u8; 4];
                    let s = ch.encode_utf8(&mut buf);
                    bytes.extend_from_slice(s.as_bytes());
                }
            }
        }
        if bytes.is_empty() {
            return Err(Error::at(span, "empty character literal"));
        }
        // HolyC packs little-endian: 'ABC' == 0x434241
        let mut val: u64 = 0;
        for (i, b) in bytes.iter().take(8).enumerate() {
            val |= (*b as u64) << (8 * i);
        }
        Ok(Token::new(TokenKind::Char(val as i64), span))
    }

    fn escape(&mut self, span: Span) -> Result<char> {
        // Take a multi-byte character whole; half of one would split the source.
        if self.peek().is_some_and(|c| !c.is_ascii()) {
            return Ok(self.bump_char());
        }
        match self.bump() {
            Some(b'n') => Ok('\n'),
            Some(b't') => Ok('\t'),
            Some(b'r') => Ok('\r'),
            Some(b'0') => Ok('\0'),
            Some(b'\\') => Ok('\\'),
            Some(b'"') => Ok('"'),
            Some(b'\'') => Ok('\''),
            Some(b'a') => Ok('\u{0007}'),
            Some(b'b') => Ok('\u{0008}'),
            Some(b'f') => Ok('\u{000c}'),
            Some(b'v') => Ok('\u{000b}'),
            Some(b'x') => {
                let h1 = self.bump();
                let h2 = self.bump();
                let (Some(h1), Some(h2)) = (h1, h2) else {
                    return Err(Error::at(span, "invalid \\x escape"));
                };
                let s = format!("{}{}", h1 as char, h2 as char);
                let n = u8::from_str_radix(&s, 16)
                    .map_err(|_| Error::at(span, "invalid \\x escape"))?;
                Ok(n as char)
            }
            Some(c) => Ok(c as char),
            None => Err(Error::at(span, "unterminated escape sequence")),
        }
    }

    fn bump_char(&mut self) -> char {
        let start = self.pos;
        let ch = self.src[start..].chars().next().unwrap_or('\0');
        let len = ch.len_utf8();
        for _ in 0..len {
            self.bump();
        }
        ch
    }
}

fn keyword(s: &str) -> TokenKind {
    match s {
        "U0" => TokenKind::U0,
        "I0" => TokenKind::I0,
        "I8" => TokenKind::I8,
        "U8" => TokenKind::U8,
        "I16" => TokenKind::I16,
        "U16" => TokenKind::U16,
        "I32" => TokenKind::I32,
        "U32" => TokenKind::U32,
        "I64" => TokenKind::I64,
        "U64" => TokenKind::U64,
        "F64" => TokenKind::F64,
        "Bool" | "bool" => TokenKind::Bool,
        "char" => TokenKind::CharKw,
        "TRUE" | "true" => TokenKind::True,
        "FALSE" | "false" => TokenKind::False,
        "if" => TokenKind::If,
        "else" => TokenKind::Else,
        "while" => TokenKind::While,
        "for" => TokenKind::For,
        "do" => TokenKind::Do,
        "switch" => TokenKind::Switch,
        "case" => TokenKind::Case,
        "default" => TokenKind::Default,
        "break" => TokenKind::Break,
        "return" => TokenKind::Return,
        "goto" => TokenKind::Goto,
        "class" => TokenKind::Class,
        "union" => TokenKind::Union,
        "public" => TokenKind::Public,
        "extern" => TokenKind::Extern,
        "sizeof" => TokenKind::Sizeof,
        "offset" => TokenKind::Offset,
        "start" => TokenKind::Start,
        "end" => TokenKind::End,
        "try" => TokenKind::Try,
        "catch" => TokenKind::Catch,
        "throw" => TokenKind::Throw,
        "lastclass" => TokenKind::LastClass,
        "no_warn" => TokenKind::NoWarn,
        _ => TokenKind::Ident(s.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<TokenKind> {
        let toks = Lexer::new(src, "t.HC").tokenize().unwrap();
        toks.into_iter()
            .filter(|t| !matches!(t.kind, TokenKind::Eof))
            .map(|t| t.kind)
            .collect()
    }

    #[test]
    fn lex_hello() {
        let k = kinds(r#""Hello\n";"#);
        assert!(matches!(k[0], TokenKind::String(ref s) if s == "Hello\n"));
        assert_eq!(k[1], TokenKind::Semicolon);
    }

    #[test]
    fn lex_hex_and_pack() {
        let k = kinds("0xFF 'AB'");
        assert_eq!(k[0], TokenKind::Int(0xFF));
        assert_eq!(k[1], TokenKind::Char(0x4241));
    }

    #[test]
    fn escape_before_multibyte_char() {
        let k = kinds("\"a\\ş\\€b\"");
        assert!(matches!(k[0], TokenKind::String(ref s) if s == "aş€b"));
    }
}
