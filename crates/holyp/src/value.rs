#[allow(unused_imports)]
use std::prelude::*;
use std::cell::Cell;
use std::fmt;
use std::rc::Rc;

use crate::ast::Ty;
use crate::error::Span;
use crate::memory::Ptr;

#[derive(Clone, Debug)]
pub enum Value {
    I64(i64),
    U64(u64),
    F64(f64),
    Bool(bool),
    Nil,
    Str(Rc<str>),
    Fun(Rc<Function>),
    Native(NativeId),
    Ptr(Ptr),
}

#[derive(Clone, Copy, Debug)]
pub struct SlotInfo {
    pub offset: u32,
    pub size: u32,
    pub stride: u32,
    pub tag: TypeTag,
    pub form: SlotForm,
    pub signed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotForm {
    Scalar,
    Ptr,
    Array,
    Aggr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeId {
    Host(u16),
    Print,
    PutChars,
    PutS,
    ToI64,
    ToF64,
    ToBool,
    MAlloc,
    CAlloc,
    Free,
    MSize,
    StrLen,
    StrCmp,
    StrCpy,
    StrNew,
    Abs,
    Sqrt,
    Sin,
    Cos,
    Tan,
    Floor,
    Ceil,
    Round,
    Rand,
    Seed,
    Sleep,
    Exit,
    MemSet,
    MemCpy,
    SysOpen,
    SysClose,
    SysRead,
    SysWrite,
    FileRead,
    FileWrite,
    FileExists,
    Now,
    GetEnv,
    StrPrint,
    StreamPrint,
    GetChar,
    GetS,
    Dir,
    IsDir,
    MkDir,
    Del,
    Copy,
    Move,
    RmDir,
    FileSize,
}

#[derive(Clone, Debug)]
pub struct Function {
    pub name: String,
    pub arity: u8,
    pub variadic: bool,
    pub chunk: Chunk,
    pub frame_size: u32,
    pub slots: Vec<SlotInfo>,
    pub local_names: Vec<String>,
    pub enclosing: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Chunk {
    pub ops: Vec<Op>,
    pub constants: Vec<Value>,
    pub spans: Vec<Span>,
    /// Global slot last resolved for the name in `constants[i]`, tagged with
    /// the load epoch it is valid for (see `Vm::global_slot`).
    pub slot_cache: Vec<Cell<Option<(u64, SlotInfo)>>>,
    /// Heap block last allocated for a string literal in `constants[i]`,
    /// tagged with `(vm_id, block, generation)` (see `Vm::load_const`).
    pub lit_cache: Vec<Cell<Option<(u64, u32, u64)>>>,
}

impl Chunk {
    pub fn new() -> Self {
        Self {
            ops: Vec::new(),
            constants: Vec::new(),
            spans: Vec::new(),
            slot_cache: Vec::new(),
            lit_cache: Vec::new(),
        }
    }

    pub fn emit(&mut self, op: Op, span: Span) {
        self.ops.push(op);
        self.spans.push(span);
    }

    pub fn add_const(&mut self, v: Value) -> u16 {
        for (i, c) in self.constants.iter().enumerate() {
            if c.strict_eq(&v) {
                return i as u16;
            }
        }
        let i = self.constants.len();
        self.constants.push(v);
        self.slot_cache.push(Cell::new(None));
        self.lit_cache.push(Cell::new(None));
        i as u16
    }

    pub fn len(&self) -> usize {
        self.ops.len()
    }

    pub fn patch_jump(&mut self, at: usize, target: usize) {
        match &mut self.ops[at] {
            Op::Jump(t)
            | Op::JumpIfFalse(t)
            | Op::JumpIfTrue(t)
            | Op::JumpIfEq(t)
            | Op::JumpIfRange(t)
            | Op::TryPush(t) => *t = target as u16,
            other => panic!("not a jump: {other:?}"),
        }
    }
}

impl Default for Chunk {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Op {
    Const(u16),
    Nil,
    True,
    False,
    Pop,
    Dup,
    GetLocal(u16),
    SetLocal(u16),
    GetUpvalue {
        depth: u8,
        slot: u16,
    },
    SetUpvalue {
        depth: u8,
        slot: u16,
    },
    GetGlobal(u16),
    SetGlobal(u16),
    DefineGlobal(u16),
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Neg,
    Not,
    BitNot,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Jump(u16),
    JumpIfFalse(u16),
    JumpIfTrue(u16),
    JumpIfEq(u16),
    JumpIfRange(u16),
    LogXor,
    CallName {
        name: u16,
        argc: u8,
    },
    Call(u8),
    Return,
    Print(u8),
    PutChars,
    Truncate(TypeTag),
    AddrLocal(u16),
    AddrUpvalue {
        depth: u8,
        slot: u16,
    },
    AddrGlobal(u16),
    Load,
    Store,
    /// Reinterpret the 8 bytes just loaded as an F64.
    AsF64,
    PtrIdx,
    PtrOff(u16),
    SetWidth {
        width: u8,
        signed: bool,
        packed: bool,
    },
    Swap,
    TryPush(u16),
    TryPop,
    Throw,
    GetExcept,
    SetExcept,
    GetCatchExcept,
    SetCatchExcept,
    AddrFun(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeTag {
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
    None,
}

impl TypeTag {
    pub fn from_ty(ty: &Ty) -> Self {
        match ty {
            Ty::I8 => TypeTag::I8,
            Ty::U8 => TypeTag::U8,
            Ty::I16 => TypeTag::I16,
            Ty::U16 => TypeTag::U16,
            Ty::I32 => TypeTag::I32,
            Ty::U32 => TypeTag::U32,
            Ty::I64 => TypeTag::I64,
            Ty::U64 => TypeTag::U64,
            Ty::F64 => TypeTag::F64,
            Ty::Bool => TypeTag::Bool,
            Ty::Ptr(_) => TypeTag::None,
            _ => TypeTag::None,
        }
    }
}

impl Value {
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Nil => false,
            Value::Bool(b) => *b,
            Value::I64(0) | Value::U64(0) => false,
            Value::Ptr(p) if p.is_null() => false,
            Value::F64(f) if *f == 0.0 => false,
            _ => true,
        }
    }

    pub fn as_i64(&self) -> i64 {
        match self {
            Value::I64(n) => *n,
            Value::U64(n) => *n as i64,
            Value::F64(n) => *n as i64,
            Value::Bool(b) => {
                if *b {
                    1
                } else {
                    0
                }
            }
            Value::Nil => 0,
            Value::Ptr(p) => p.pack() as i64,
            _ => 0,
        }
    }

    pub fn as_u64(&self) -> u64 {
        match self {
            Value::U64(n) => *n,
            Value::I64(n) => *n as u64,
            Value::F64(n) => *n as u64,
            Value::Bool(b) => {
                if *b {
                    1
                } else {
                    0
                }
            }
            Value::Nil => 0,
            _ => self.as_i64() as u64,
        }
    }

    pub fn as_f64(&self) -> f64 {
        match self {
            Value::F64(n) => *n,
            Value::I64(n) => *n as f64,
            Value::U64(n) => *n as f64,
            Value::Bool(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            _ => self.as_i64() as f64,
        }
    }

    pub fn as_str(&self) -> Option<Rc<str>> {
        match self {
            Value::Str(s) => Some(s.clone()),
            _ => None,
        }
    }

    pub fn is_float(&self) -> bool {
        matches!(self, Value::F64(_))
    }

    pub fn is_unsigned(&self) -> bool {
        matches!(self, Value::U64(_))
    }

    fn strict_eq(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::I64(a), Value::I64(b)) => a == b,
            (Value::U64(a), Value::U64(b)) => a == b,
            (Value::F64(a), Value::F64(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Nil, Value::Nil) => true,
            (Value::Str(a), Value::Str(b)) => a == b,
            _ => false,
        }
    }

    pub fn truncate(&self, tag: TypeTag) -> Value {
        match tag {
            TypeTag::I8 => Value::I64(self.as_i64() as i8 as i64),
            TypeTag::U8 => Value::I64(self.as_i64() as u8 as i64),
            TypeTag::I16 => Value::I64(self.as_i64() as i16 as i64),
            TypeTag::U16 => Value::I64(self.as_i64() as u16 as i64),
            TypeTag::I32 => Value::I64(self.as_i64() as i32 as i64),
            TypeTag::U32 => Value::I64(self.as_i64() as u32 as i64),
            TypeTag::I64 => match self {
                Value::Fun(_) | Value::Native(_) => self.clone(),
                _ => Value::I64(self.as_i64()),
            },
            TypeTag::U64 => match self {
                Value::Fun(_) | Value::Native(_) => self.clone(),
                _ => Value::U64(self.as_u64()),
            },
            TypeTag::F64 => Value::F64(self.as_f64()),
            TypeTag::Bool => Value::Bool(self.is_truthy()),
            TypeTag::None => self.clone(),
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::F64(a), _) | (_, Value::F64(a)) if matches!(self, Value::F64(_)) => {
                *a == other.as_f64()
            }
            (_, Value::F64(b)) if self.is_float() => self.as_f64() == *b,
            (Value::F64(a), _) => *a == other.as_f64(),
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Nil, Value::Nil) => true,
            (Value::Ptr(a), Value::Ptr(b)) => a.loc == b.loc,
            (Value::Ptr(a), Value::Nil) | (Value::Nil, Value::Ptr(a)) => a.is_null(),
            _ => self.as_i64() == other.as_i64(),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::I64(n) => write!(f, "{n}"),
            Value::U64(n) => write!(f, "{n}"),
            Value::F64(n) => write!(f, "{n}"),
            Value::Bool(b) => write!(f, "{}", if *b { "TRUE" } else { "FALSE" }),
            Value::Nil => write!(f, "NULL"),
            Value::Str(s) => write!(f, "{s}"),
            Value::Fun(fun) => write!(f, "<fn {}>", fun.name),
            Value::Native(n) => write!(f, "<native {n:?}>"),
            Value::Ptr(p) => {
                if p.is_null() {
                    write!(f, "NULL")
                } else {
                    write!(f, "0x{:X}", p.pack())
                }
            }
        }
    }
}

pub fn cmp_ord(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    if a.is_float() || b.is_float() {
        return a.as_f64().partial_cmp(&b.as_f64());
    }
    if a.is_unsigned() || b.is_unsigned() {
        return a.as_u64().partial_cmp(&b.as_u64());
    }
    a.as_i64().partial_cmp(&b.as_i64())
}

impl Function {
    pub fn disassemble(&self) -> String {
        let mut out = format!(
            "== {} arity={} frame={} ==\n",
            self.name, self.arity, self.frame_size
        );
        for (i, op) in self.chunk.ops.iter().enumerate() {
            let span = &self.chunk.spans[i];
            out.push_str(&format!("{i:04}  {span}  {op:?}\n"));
        }
        out
    }
}
