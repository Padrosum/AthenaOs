#[allow(unused_imports)]
use std::prelude::*;
use crate::error::Span;

#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    U0,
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
    Ptr(Box<Ty>),
    Array(Box<Ty>, Option<i64>),
    Class(String),
}

impl Ty {
    pub fn pointee(&self) -> Option<&Ty> {
        match self {
            Ty::Ptr(t) => Some(t),
            Ty::Array(t, _) => Some(t),
            _ => None,
        }
    }

    pub fn is_aggregate(&self) -> bool {
        matches!(self, Ty::Class(_) | Ty::Array(_, Some(_)))
    }
}

impl std::fmt::Display for Ty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Ty::U0 => write!(f, "U0"),
            Ty::I8 => write!(f, "I8"),
            Ty::U8 => write!(f, "U8"),
            Ty::I16 => write!(f, "I16"),
            Ty::U16 => write!(f, "U16"),
            Ty::I32 => write!(f, "I32"),
            Ty::U32 => write!(f, "U32"),
            Ty::I64 => write!(f, "I64"),
            Ty::U64 => write!(f, "U64"),
            Ty::F64 => write!(f, "F64"),
            Ty::Bool => write!(f, "Bool"),
            Ty::Ptr(t) => write!(f, "{t}*"),
            Ty::Array(t, Some(n)) => write!(f, "{t}[{n}]"),
            Ty::Array(t, None) => write!(f, "{t}[]"),
            Ty::Class(n) => write!(f, "{n}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Xor,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
    BitNot,
    Deref,
    Addr,
    PreInc,
    PreDec,
    PostInc,
    PostDec,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignOp {
    Assign,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

#[derive(Clone, Debug)]
pub struct Program {
    pub items: Vec<Item>,
}

#[derive(Clone, Debug)]
pub enum Item {
    Include { path: String, span: Span },
    Function(FnDecl),
    Class(ClassDecl),
    Exe { items: Vec<Item>, span: Span },
    Stmt(Stmt),
}

#[derive(Clone, Debug)]
pub struct FnDecl {
    pub name: String,
    pub ret: Ty,
    pub params: Vec<Param>,
    pub variadic: bool,
    pub body: Option<Vec<Stmt>>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub ty: Ty,
    pub name: String,
    pub default: Option<Expr>,
}

#[derive(Clone, Debug)]
pub struct ClassDecl {
    pub name: String,
    pub fields: Vec<Field>,
    pub methods: Vec<FnDecl>,
    pub is_union: bool,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub ty: Ty,
    pub name: String,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Block(Vec<Stmt>),
    Var(VarDecl),
    If {
        cond: Expr,
        then_b: Box<Stmt>,
        else_b: Option<Box<Stmt>>,
    },
    While {
        cond: Expr,
        body: Box<Stmt>,
    },
    DoWhile {
        body: Box<Stmt>,
        cond: Expr,
    },
    For {
        init: Option<Box<Stmt>>,
        cond: Option<Expr>,
        incr: Option<Expr>,
        body: Box<Stmt>,
    },
    Switch {
        expr: Expr,
        unchecked: bool,
        cases: Vec<SwitchArm>,
        span: Span,
    },
    Return(Option<Expr>),
    Break,
    Goto(String),
    Label(String),
    Print {
        fmt: Option<Expr>,
        args: Vec<Expr>,
        span: Span,
    },
    PutChars(Expr),
    Expr(Expr),
    Try {
        body: Box<Stmt>,
        catch_b: Box<Stmt>,
    },
    Throw(Option<Expr>),
    Function(FnDecl),
    Empty,
    Assert {
        expr: Expr,
        span: Span,
    },
}

#[derive(Clone, Debug)]
pub struct VarDecl {
    pub vars: Vec<VarItem>,
}

#[derive(Clone, Debug)]
pub struct VarItem {
    pub ty: Ty,
    pub name: String,
    pub array_len: Option<Expr>,
    pub init: Option<Expr>,
}

#[derive(Clone, Debug)]
pub enum SwitchArm {
    Case {
        from: Option<Expr>,
        to: Option<Expr>,
        body: Vec<Stmt>,
    },
    Default {
        body: Vec<Stmt>,
    },
    Start {
        prologue: Vec<Stmt>,
        arms: Vec<SwitchArm>,
        epilogue: Vec<Stmt>,
    },
}

#[derive(Clone, Debug)]
#[allow(clippy::enum_variant_names)]
pub enum Expr {
    Int(i64, Span),
    Float(f64, Span),
    Str(String, Span),
    Char(i64, Span),
    Bool(bool, Span),
    Ident(String, Span),
    Unary {
        op: UnOp,
        expr: Box<Expr>,
        span: Span,
    },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
        span: Span,
    },
    CmpChain {
        operands: Vec<Expr>,
        ops: Vec<BinOp>,
        span: Span,
    },
    Assign {
        op: AssignOp,
        target: Box<Expr>,
        value: Box<Expr>,
        span: Span,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Option<Expr>>,
        span: Span,
    },
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
        span: Span,
    },
    Field {
        base: Box<Expr>,
        name: String,
        span: Span,
    },
    SizeofType(Ty, Span),
    SizeofExpr(Box<Expr>, Span),
    Offset {
        class: String,
        member: String,
        span: Span,
    },
    LastClass(Span),
    Cast {
        ty: Ty,
        expr: Box<Expr>,
        span: Span,
    },
    Ternary {
        cond: Box<Expr>,
        then_e: Box<Expr>,
        else_e: Box<Expr>,
        span: Span,
    },
}

impl Expr {
    pub fn span(&self) -> Span {
        match self {
            Expr::Int(_, s)
            | Expr::Float(_, s)
            | Expr::Str(_, s)
            | Expr::Char(_, s)
            | Expr::Bool(_, s)
            | Expr::Ident(_, s)
            | Expr::Unary { span: s, .. }
            | Expr::Binary { span: s, .. }
            | Expr::CmpChain { span: s, .. }
            | Expr::Assign { span: s, .. }
            | Expr::Call { span: s, .. }
            | Expr::Index { span: s, .. }
            | Expr::Field { span: s, .. }
            | Expr::SizeofType(_, s)
            | Expr::SizeofExpr(_, s)
            | Expr::Offset { span: s, .. }
            | Expr::LastClass(s)
            | Expr::Cast { span: s, .. }
            | Expr::Ternary { span: s, .. } => s.clone(),
        }
    }
}
