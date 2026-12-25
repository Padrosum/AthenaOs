#[allow(unused_imports)]
use std::prelude::*;
use std::fmt;
use std::fs;
use std::io;

#[derive(Clone, Debug)]
pub struct Span {
    pub file: String,
    pub line: u32,
    pub col: u32,
}

impl Span {
    pub fn new(file: impl Into<String>, line: u32, col: u32) -> Self {
        Self {
            file: file.into(),
            line,
            col,
        }
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.file, self.line, self.col)
    }
}

#[derive(Debug)]
pub struct Error {
    pub span: Option<Span>,
    pub message: String,
    pub source_line: Option<String>,
}

impl Error {
    pub fn new(span: Option<Span>, message: impl Into<String>) -> Self {
        Self {
            span,
            message: message.into(),
            source_line: None,
        }
    }

    pub fn at(span: Span, message: impl Into<String>) -> Self {
        Self::new(Some(span), message)
    }

    pub fn msg(message: impl Into<String>) -> Self {
        Self::new(None, message)
    }

    pub fn with_source(mut self, src: &str) -> Self {
        if self.source_line.is_none()
            && let Some(span) = &self.span
        {
            self.source_line = line_at(src, span.line);
        }
        self
    }

    pub fn render(&self) -> String {
        let Some(span) = &self.span else {
            return format!("error: {}", self.message);
        };
        let line = self
            .source_line
            .clone()
            .or_else(|| load_line(&span.file, span.line));
        let mut out = format!("error: {}\n --> {span}", self.message);
        if let Some(text) = line {
            let num = span.line;
            let gutter = format!("{num}").len().max(1);
            out.push('\n');
            out.push_str(&format!("{:>gutter$} |\n", ""));
            out.push_str(&format!("{num:>gutter$} | {text}\n"));
            let col = span.col.max(1) as usize;
            let caret_pad = col.saturating_sub(1);
            out.push_str(&format!("{:>gutter$} | {}^", "", " ".repeat(caret_pad)));
        }
        out
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.render())
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::msg(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn line_at(src: &str, line: u32) -> Option<String> {
    src.lines()
        .nth(line.saturating_sub(1) as usize)
        .map(|s| s.to_string())
}

fn load_line(file: &str, line: u32) -> Option<String> {
    if file.is_empty() || file.starts_with('<') {
        return None;
    }
    let src = fs::read_to_string(file).ok()?;
    line_at(&src, line)
}
