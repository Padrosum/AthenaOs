#[allow(unused_imports)]
use std::prelude::*;
use crate::error::Span;

#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    Ident(String),
    Int(i64),
    Float(f64),
    String(String),
    Char(i64),

    // Types / keywords
    U0,
    I0,
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    F64,
    Bool,
    CharKw,
    True,
    False,
    If,
    Else,
    While,
    For,
    Do,
    Switch,
    Case,
    Default,
    Break,
    Return,
    Goto,
    Class,
    Union,
    Public,
    Extern,
    Sizeof,
    Offset,
    Start,
    End,
    Try,
    Catch,
    Throw,
    LastClass,
    Include,
    Define,
    Exe,
    Assert,
    HelpIndex,
    HelpFile,
    NoWarn,

    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Backtick,
    Eq,
    EqEq,
    Bang,
    BangEq,
    Lt,
    Gt,
    Le,
    Ge,
    Amp,
    AmpAmp,
    Pipe,
    PipePipe,
    Caret,
    CaretCaret,
    Tilde,
    Shl,
    Shr,
    PlusPlus,
    MinusMinus,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    PercentEq,
    AmpEq,
    PipeEq,
    CaretEq,
    ShlEq,
    ShrEq,
    Dot,
    Arrow,
    Ellipsis,
    Comma,
    Semicolon,
    Colon,
    Hash,
    Question,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,

    Eof,
}

impl TokenKind {
    pub fn is_type_kw(&self) -> bool {
        matches!(
            self,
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
                | TokenKind::CharKw
        )
    }
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

impl Token {
    pub fn new(kind: TokenKind, span: Span) -> Self {
        Self { kind, span }
    }
}
