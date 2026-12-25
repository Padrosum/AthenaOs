#[allow(unused_imports)]
use std::prelude::*;
use crate::compiler::Compiled;
use crate::error::{Error, Result, Span};
use crate::memory::{self, Heap, Loc, Ptr};
use crate::value::{Function, NativeId, Op, SlotForm, SlotInfo, TypeTag, Value, cmp_ord};
use std::cell::Cell;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

/// Distinct for every program load in the process, so a slot cached by one
/// load (or one VM) is never used by another.
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);
/// Distinct for every VM instance in the process, so a cached string literal
/// block from one VM is never reused by another sharing the same `Chunk`.
static NEXT_VM_ID: AtomicU64 = AtomicU64::new(1);

pub struct Vm {
    pub stack: Vec<Value>,
    frames: Vec<CallFrame>,
    pub globals: HashMap<String, Value>,
    global_mem: Vec<u8>,
    global_slots: HashMap<String, SlotInfo>,
    slot_epoch: u64,
    vm_id: u64,
    /// Memory of returned frames, reused by later calls.
    spare_mem: Vec<Vec<u8>>,
    heap: Heap,
    next_frame: u32,
    rng: u64,
    out: Box<dyn Write>,
    capture: bool,
    pub captured: String,
    handlers: Vec<TryHandler>,
    except_ch: i64,
    catch_except: bool,
    fun_intern: Vec<Value>,
    files: HashMap<i64, File>,
    next_fd: i64,
    stdin: Box<dyn Read>,
    pub exe_mode: bool,
    pub stream_buf: String,
}

#[derive(Clone)]
struct TryHandler {
    catch_ip: usize,
    frame_i: usize,
    stack_len: usize,
}

const FUN_HANDLE_TAG: u64 = 0xF0C0_0000_0000_0000;

fn pack_handle(i: usize) -> i64 {
    (FUN_HANDLE_TAG | (i as u64 & 0xFFFF_FFFF_FFFF)) as i64
}

fn unpack_handle(n: i64) -> Option<usize> {
    let u = n as u64;
    if u & 0xFFFF_0000_0000_0000 == FUN_HANDLE_TAG {
        Some((u & 0xFFFF_FFFF_FFFF) as usize)
    } else {
        None
    }
}

/// Read a scalar slot. `None` leaves the case to the general path.
#[inline(always)]
fn fast_load(mem: &[u8], off: usize, width: u8, signed: bool, float: bool) -> Option<Value> {
    let bits = match width {
        8 => u64::from_le_bytes(mem.get(off..off + 8)?.try_into().ok()?),
        4 => u32::from_le_bytes(mem.get(off..off + 4)?.try_into().ok()?) as u64,
        2 => u16::from_le_bytes(mem.get(off..off + 2)?.try_into().ok()?) as u64,
        1 => *mem.get(off)? as u64,
        _ => return None,
    };
    if float {
        return (width == 8).then(|| Value::F64(f64::from_bits(bits)));
    }
    let v = memory::value_from_bits(bits, width, signed);
    // Function handles are resolved by the general path.
    if let Value::I64(n) = v
        && unpack_handle(n).is_some()
    {
        return None;
    }
    Some(v)
}

/// Write a plain number. `None` (nothing written) leaves it to the general path.
#[inline(always)]
fn fast_store(mem: &mut [u8], off: usize, width: u8, v: &Value) -> Option<()> {
    if !matches!(
        v,
        Value::I64(_) | Value::U64(_) | Value::F64(_) | Value::Bool(_)
    ) {
        return None;
    }
    let bits = memory::bits_from_value(v, width).ok()?;
    match width {
        8 => mem
            .get_mut(off..off + 8)?
            .copy_from_slice(&bits.to_le_bytes()),
        4 => mem
            .get_mut(off..off + 4)?
            .copy_from_slice(&(bits as u32).to_le_bytes()),
        2 => mem
            .get_mut(off..off + 2)?
            .copy_from_slice(&(bits as u16).to_le_bytes()),
        1 => *mem.get_mut(off)? = bits as u8,
        _ => return None,
    }
    Some(())
}

#[inline(always)]
fn fast_binary(op: Op, a: &Value, b: &Value) -> Option<Value> {
    use std::cmp::Ordering::{Greater, Less};
    Some(match (a, b) {
        (&Value::I64(a), &Value::I64(b)) => match op {
            Op::Add => Value::I64(a.wrapping_add(b)),
            Op::Sub => Value::I64(a.wrapping_sub(b)),
            Op::Mul => Value::I64(a.wrapping_mul(b)),
            Op::Div if b != 0 => Value::I64(a.wrapping_div(b)),
            Op::Mod if b != 0 => Value::I64(a.wrapping_rem(b)),
            Op::BitAnd => Value::I64(a & b),
            Op::BitOr => Value::I64(a | b),
            Op::BitXor => Value::I64(a ^ b),
            Op::Shl => Value::I64(a.wrapping_shl(b as u32)),
            Op::Shr => Value::I64(a.wrapping_shr(b as u32)),
            Op::Eq => Value::Bool(a == b),
            Op::Ne => Value::Bool(a != b),
            Op::Lt => Value::Bool(a < b),
            Op::Le => Value::Bool(a <= b),
            Op::Gt => Value::Bool(a > b),
            Op::Ge => Value::Bool(a >= b),
            _ => return None,
        },
        (Value::F64(_), Value::F64(_) | Value::I64(_)) | (Value::I64(_), Value::F64(_)) => {
            let (a, b) = (a.as_f64(), b.as_f64());
            match op {
                Op::Add => Value::F64(a + b),
                Op::Sub => Value::F64(a - b),
                Op::Mul => Value::F64(a * b),
                Op::Div if b != 0.0 => Value::F64(a / b),
                // NaN compares as equal, like the general path.
                Op::Lt => Value::Bool(a.partial_cmp(&b) == Some(Less)),
                Op::Le => Value::Bool(a.partial_cmp(&b) != Some(Greater)),
                Op::Gt => Value::Bool(a.partial_cmp(&b) == Some(Greater)),
                Op::Ge => Value::Bool(a.partial_cmp(&b) != Some(Less)),
                _ => return None,
            }
        }
        _ => return None,
    })
}

struct CallFrame {
    func: Rc<Function>,
    ip: usize,
    base: usize,
    mem: Vec<u8>,
    frame_id: u32,
    parent_frame_id: Option<u32>,
}

impl Vm {
    pub fn new_stdout() -> Self {
        Self::with_writer(Box::new(std::io::stdout()), false)
    }

    pub fn new_capture() -> Self {
        Self::with_writer(Box::new(std::io::sink()), true)
    }

    fn with_writer(out: Box<dyn Write>, capture: bool) -> Self {
        let mut vm = Self {
            stack: Vec::with_capacity(256),
            frames: Vec::new(),
            globals: HashMap::new(),
            global_mem: Vec::new(),
            global_slots: HashMap::new(),
            slot_epoch: 0,
            vm_id: NEXT_VM_ID.fetch_add(1, Ordering::Relaxed),
            spare_mem: Vec::new(),
            heap: Heap::new(),
            next_frame: 1,
            rng: 0x00C0_FFEE_5EED_u64,
            out,
            capture,
            captured: String::new(),
            handlers: Vec::new(),
            except_ch: 0,
            catch_except: false,
            fun_intern: Vec::new(),
            files: HashMap::new(),
            next_fd: 3,
            stdin: if capture {
                Box::new(std::io::Cursor::new(Vec::<u8>::new()))
            } else {
                Box::new(std::io::stdin())
            },
            exe_mode: false,
            stream_buf: String::new(),
        };
        crate::runtime::register_natives(&mut vm);
        vm
    }

    pub fn write_str(&mut self, s: &str) -> Result<()> {
        if self.capture {
            memory::room((self.captured.len() + s.len()) * 2)?;
            self.captured.push_str(s);
        }
        let _ = write!(self.out, "{s}");
        let _ = self.out.flush();
        Ok(())
    }

    pub fn load_compiled(&mut self, compiled: &Compiled) -> Result<()> {
        self.reload_compiled(compiled, false)
    }

    pub fn reload_compiled(&mut self, compiled: &Compiled, keep_globals: bool) -> Result<()> {
        memory::room(compiled.global_size as usize)?;
        let old = if keep_globals {
            Some((
                std::mem::take(&mut self.global_mem),
                self.global_slots.clone(),
            ))
        } else {
            None
        };
        self.global_mem = vec![0u8; compiled.global_size as usize];
        self.global_slots = compiled.global_slots.clone();
        self.slot_epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
        if let Some((old_mem, old_slots)) = old {
            for (name, old_slot) in old_slots {
                let Some(new_slot) = self.global_slots.get(&name).cloned() else {
                    continue;
                };
                let n = old_slot.size.min(new_slot.size) as usize;
                let os = old_slot.offset as usize;
                let ns = new_slot.offset as usize;
                if os + n <= old_mem.len() && ns + n <= self.global_mem.len() {
                    self.global_mem[ns..ns + n].copy_from_slice(&old_mem[os..os + n]);
                }
            }
        }
        for (name, fun) in &compiled.functions {
            self.globals
                .insert(name.clone(), Value::Fun(Rc::clone(fun)));
        }
        Ok(())
    }

    pub fn run_function(&mut self, func: Rc<Function>) -> Result<Value> {
        self.stack.clear();
        self.frames.clear();
        self.handlers.clear();
        memory::room(func.frame_size as usize)?;
        self.prepare_function(func);
        let start = self.heap.now();
        let r = self.run();
        // Belleği tüketen program bıraktığı yerde durursa öbür pencereler de çalışamaz.
        if r.as_ref().is_err_and(|e| e.message == memory::NO_MEM) {
            self.frames.clear();
            self.spare_mem.clear();
            self.heap.free_since(start);
        }
        r
    }

    pub fn prepare_function(&mut self, func: Rc<Function>) {
        self.stack.clear();
        self.frames.clear();
        let frame_id = self.next_frame;
        self.next_frame = self.next_frame.wrapping_add(1);
        let mem = vec![0u8; func.frame_size as usize];
        self.frames.push(CallFrame {
            func,
            ip: 0,
            base: 0,
            mem,
            frame_id,
            parent_frame_id: None,
        });
    }

    pub fn peek_span(&self) -> Option<Span> {
        let f = self.frames.last()?;
        f.func.chunk.spans.get(f.ip).cloned()
    }

    pub fn call_stack(&self) -> Vec<(String, Span, usize)> {
        self.frames
            .iter()
            .rev()
            .map(|f| {
                let span = f
                    .func
                    .chunk
                    .spans
                    .get(f.ip)
                    .cloned()
                    .unwrap_or_else(|| Span::new(&f.func.name, 1, 1));
                (f.func.name.clone(), span, f.ip)
            })
            .collect()
    }

    pub fn inspect(&self, name: &str) -> Result<Value> {
        if let Some(f) = self.frames.last()
            && let Some(i) = f.func.local_names.iter().position(|n| n == name)
        {
            return self.get_local(i as u16);
        }
        self.get_global(name)
    }

    pub fn current_locals(&self) -> Vec<(String, String)> {
        let Some(f) = self.frames.last() else {
            return Vec::new();
        };
        f.func
            .local_names
            .iter()
            .enumerate()
            .filter_map(|(i, n)| {
                if n.is_empty() {
                    return None;
                }
                let v = self.get_local(i as u16).ok()?;
                Some((n.clone(), v.to_string()))
            })
            .collect()
    }

    /// Run the simple ops of the current frame without the per-op cost of
    /// `exec_current_op`. Stops, with nothing of that op done, at the first one
    /// it does not handle: calls, errors and unusual operands all go through
    /// the general path, so behavior and messages have a single source.
    fn run_fast(&mut self) {
        let Some(CallFrame {
            func,
            ip: frame_ip,
            mem,
            frame_id,
            ..
        }) = self.frames.last_mut()
        else {
            return;
        };
        let stack = &mut self.stack;
        let global_mem = &mut self.global_mem;
        let heap = &mut self.heap;
        let epoch = self.slot_epoch;
        let vm_id = self.vm_id;
        let chunk = &func.chunk;
        let mut ip = *frame_ip;
        // Bounded so the caller's loop keeps turning even in `while (1);`.
        for _ in 0..1024 {
            let Some(&op) = chunk.ops.get(ip) else { break };
            let mut next = ip + 1;
            let done = (|| {
                match op {
                    Op::Const(i) => {
                        let v = match chunk.constants.get(i as usize)? {
                            Value::I64(n) => Value::I64(*n),
                            Value::F64(n) => Value::F64(*n),
                            Value::U64(n) => Value::U64(*n),
                            Value::Bool(b) => Value::Bool(*b),
                            Value::Str(_) => {
                                let (id, block, generation) =
                                    chunk.lit_cache.get(i as usize)?.get()?;
                                if id != vm_id || !heap.is_live_gen(block, generation) {
                                    return None;
                                }
                                Value::Ptr(Ptr {
                                    loc: Loc::Heap { block, offset: 0 },
                                    width: 1,
                                    signed: false,
                                    packed: false,
                                })
                            }
                            _ => return None,
                        };
                        stack.push(v);
                    }
                    Op::Nil => stack.push(Value::Nil),
                    Op::True => stack.push(Value::Bool(true)),
                    Op::False => stack.push(Value::Bool(false)),
                    Op::Pop => {
                        stack.pop()?;
                    }
                    Op::Dup => {
                        let v = stack.last()?.clone();
                        stack.push(v);
                    }
                    Op::Swap => {
                        let n = stack.len();
                        if n < 2 {
                            return None;
                        }
                        stack.swap(n - 1, n - 2);
                    }
                    Op::GetLocal(i) => {
                        let s = func.slots.get(i as usize)?;
                        let v = match s.form {
                            SlotForm::Scalar => fast_load(
                                mem,
                                s.offset as usize,
                                s.size as u8,
                                s.signed,
                                s.tag == TypeTag::F64,
                            )?,
                            SlotForm::Array | SlotForm::Aggr => Value::Ptr(Ptr {
                                loc: Loc::Frame {
                                    frame_id: *frame_id,
                                    offset: s.offset,
                                },
                                width: s.stride.max(1) as u8,
                                signed: s.signed,
                                packed: false,
                            }),
                            SlotForm::Ptr => return None,
                        };
                        stack.push(v);
                    }
                    Op::SetLocal(i) => {
                        let s = func.slots.get(i as usize)?;
                        if s.form != SlotForm::Scalar {
                            return None;
                        }
                        fast_store(mem, s.offset as usize, s.size as u8, stack.last()?)?;
                    }
                    Op::GetGlobal(i) => {
                        let (e, s) = chunk.slot_cache.get(i as usize)?.get()?;
                        if e != epoch || s.form != SlotForm::Scalar {
                            return None;
                        }
                        stack.push(fast_load(
                            global_mem,
                            s.offset as usize,
                            s.size as u8,
                            s.signed,
                            s.tag == TypeTag::F64,
                        )?);
                    }
                    Op::SetGlobal(i) => {
                        let (e, s) = chunk.slot_cache.get(i as usize)?.get()?;
                        if e != epoch || s.form != SlotForm::Scalar {
                            return None;
                        }
                        fast_store(global_mem, s.offset as usize, s.size as u8, stack.last()?)?;
                    }
                    Op::Truncate(tag) => {
                        let top = stack.last_mut()?;
                        if !matches!((tag, &*top), (TypeTag::I64, Value::I64(_))) {
                            *top = top.truncate(tag);
                        }
                    }
                    Op::Jump(t) => next = t as usize,
                    Op::JumpIfFalse(t) => {
                        if !stack.last()?.is_truthy() {
                            next = t as usize;
                        }
                    }
                    Op::JumpIfTrue(t) => {
                        if stack.last()?.is_truthy() {
                            next = t as usize;
                        }
                    }
                    Op::AsF64 => {
                        let top = stack.last_mut()?;
                        *top = Value::F64(f64::from_bits(top.as_u64()));
                    }
                    Op::PtrIdx => {
                        let [.., p, n] = stack.as_mut_slice() else {
                            return None;
                        };
                        let (Value::Ptr(p), Value::I64(n)) = (p, n) else {
                            return None;
                        };
                        *p = p.add_index(*n);
                        stack.pop();
                    }
                    Op::PtrOff(off) => {
                        let Value::Ptr(p) = stack.last_mut()? else {
                            return None;
                        };
                        *p = p.add_bytes(off as i64);
                    }
                    Op::SetWidth {
                        width,
                        signed,
                        packed,
                    } => {
                        let Value::Ptr(p) = stack.last_mut()? else {
                            return None;
                        };
                        *p = p.with_meta(width, signed, packed);
                    }
                    Op::Load => {
                        let top = stack.last_mut()?;
                        let Value::Ptr(p) = *top else { return None };
                        if p.packed {
                            return None;
                        }
                        let (m, off): (&[u8], u32) = match p.loc {
                            Loc::Frame {
                                frame_id: id,
                                offset,
                            } if id == *frame_id => (mem, offset),
                            Loc::Global { offset } => (global_mem, offset),
                            Loc::Heap { block, offset } => (heap.get(block).ok()?, offset),
                            _ => return None,
                        };
                        *top = fast_load(m, off as usize, p.width, p.signed, false)?;
                    }
                    Op::Store => {
                        let [.., p, v] = stack.as_mut_slice() else {
                            return None;
                        };
                        let Value::Ptr(q) = *p else { return None };
                        if q.packed {
                            return None;
                        }
                        let (m, off): (&mut [u8], u32) = match q.loc {
                            Loc::Frame {
                                frame_id: id,
                                offset,
                            } if id == *frame_id => (mem, offset),
                            Loc::Global { offset } => (global_mem, offset),
                            Loc::Heap { block, offset } => (heap.get_mut(block).ok()?, offset),
                            _ => return None,
                        };
                        fast_store(m, off as usize, q.width, v)?;
                        std::mem::swap(p, v);
                        stack.pop();
                    }
                    _ => {
                        let [.., a, b] = stack.as_mut_slice() else {
                            return None;
                        };
                        *a = fast_binary(op, a, b)?;
                        stack.pop();
                    }
                }
                Some(())
            })();
            if done.is_none() {
                break;
            }
            ip = next;
        }
        *frame_ip = ip;
    }

    fn run(&mut self) -> Result<Value> {
        let mut n = 0u32;
        loop {
            n = n.wrapping_add(1);
            if n & 0x1F == 0 && (std::hal::get().interrupted)() {
                return Err(self.err("interrupted (Ctrl+Alt+C)"));
            }
            // `room`a sormayan küçük sızıntılar (açık dosyalar vb.) da burada durur.
            if n & 0x1F == 0 && (std::hal::get().mem)().low() {
                return Err(self.err(memory::NO_MEM));
            }
            self.run_fast();
            match self.exec_current_op() {
                Ok(None) => {}
                Ok(Some(v)) => return Ok(v),
                Err(e) if e.message == memory::NO_MEM => {
                    let e = self.err(memory::NO_MEM);
                    self.do_throw(i64::from_le_bytes(*b"OutMem\0\0")).map_err(|_| e)?;
                }
                Err(e) => return Err(e),
            }
        }
    }

    fn frame_span(&self) -> Span {
        let f = self.frames.last().unwrap();
        let i = f.ip.saturating_sub(1);
        f.func
            .chunk
            .spans
            .get(i)
            .cloned()
            .unwrap_or_else(|| Span::new(&f.func.name, 1, 1))
    }

    fn err(&self, msg: impl Into<String>) -> Error {
        Error::at(self.frame_span(), msg)
    }

    fn push(&mut self, v: Value) {
        self.stack.push(v);
    }

    fn pop(&mut self) -> Result<Value> {
        self.stack.pop().ok_or_else(|| self.err("stack underflow"))
    }

    fn peek(&self) -> Result<&Value> {
        self.stack.last().ok_or_else(|| self.err("stack underflow"))
    }

    /// Load constant `i`, allocating and caching a NUL-terminated heap buffer
    /// on first use (or after `Free`) when the constant is a string literal.
    fn load_const(&mut self, i: u16) -> Result<Value> {
        let idx = i as usize;
        let f = self.frames.last().unwrap();
        let v = f
            .func
            .chunk
            .constants
            .get(idx)
            .ok_or_else(|| self.err("bad constant index"))?;
        let Value::Str(s) = v else {
            return Ok(v.clone());
        };
        if let Some((vm_id, block, generation)) =
            f.func.chunk.lit_cache.get(idx).and_then(Cell::get)
            && vm_id == self.vm_id
            && self.heap.is_live_gen(block, generation)
        {
            return Ok(Value::Ptr(Ptr {
                loc: Loc::Heap { block, offset: 0 },
                width: 1,
                signed: false,
                packed: false,
            }));
        }
        let s = Rc::clone(s);
        let ptr = self.intern_str(&s)?;
        if let Value::Ptr(Ptr {
            loc: Loc::Heap { block, .. },
            ..
        }) = ptr
        {
            let generation = self.heap.gen_of(block);
            if let Some(cell) = self.frames.last().unwrap().func.chunk.lit_cache.get(idx) {
                cell.set(Some((self.vm_id, block, generation)));
            }
        }
        Ok(ptr)
    }

    fn name_at(&self, i: u16) -> Result<Rc<str>> {
        let f = self.frames.last().unwrap();
        match f.func.chunk.constants.get(i as usize) {
            Some(Value::Str(s)) => Ok(Rc::clone(s)),
            Some(other) => Err(self.err(format!("expected name, got {other}"))),
            None => Err(self.err("bad constant index")),
        }
    }

    #[inline]
    pub fn exec_current_op(&mut self) -> Result<Option<Value>> {
        let Some(frame_i) = self.frames.len().checked_sub(1) else {
            return Ok(Some(Value::Nil));
        };
        if self.frames[frame_i].ip >= self.frames[frame_i].func.chunk.ops.len() {
            return Err(self.err("fell off end of function without return"));
        }
        let op = self.frames[frame_i].func.chunk.ops[self.frames[frame_i].ip];
        self.frames[frame_i].ip += 1;
        match op {
            Op::Const(i) => {
                let v = self.load_const(i)?;
                self.push(v);
            }
            Op::Nil => self.push(Value::Nil),
            Op::True => self.push(Value::Bool(true)),
            Op::False => self.push(Value::Bool(false)),
            Op::Pop => {
                self.pop()?;
            }
            Op::Dup => {
                let v = self.peek()?.clone();
                self.push(v);
            }
            Op::GetLocal(i) => {
                let v = self.get_local(i)?;
                self.push(v);
            }
            Op::SetLocal(i) => {
                let v = self.peek()?.clone();
                self.set_local(i, &v)?;
            }
            Op::GetUpvalue { depth, slot } => {
                let v = self.get_upvalue(depth, slot)?;
                self.push(v);
            }
            Op::SetUpvalue { depth, slot } => {
                let v = self.peek()?.clone();
                self.set_upvalue(depth, slot, &v)?;
            }
            Op::GetGlobal(i) => {
                let v = match self.global_slot(i) {
                    Some(slot) => self.load_slot(
                        Loc::Global {
                            offset: slot.offset,
                        },
                        &slot,
                    )?,
                    None => {
                        let name = self.name_at(i)?;
                        self.get_global(&name)?
                    }
                };
                self.push(v);
            }
            Op::SetGlobal(i) => {
                let v = self.peek()?.clone();
                match self.global_slot(i) {
                    Some(slot) => self.store_slot(
                        Loc::Global {
                            offset: slot.offset,
                        },
                        &slot,
                        &v,
                    )?,
                    None => {
                        let name = self.name_at(i)?;
                        self.set_global(&name, &v)?;
                    }
                }
            }
            Op::DefineGlobal(i) => {
                let name = self.name_at(i)?;
                let v = self.pop()?;
                if self.global_slots.contains_key(name.as_ref()) {
                    self.set_global(&name, &v)?;
                } else {
                    self.globals.insert(name.to_string(), v);
                }
            }
            Op::Add => self.add_sub_fast(false)?,
            Op::Sub => self.add_sub_fast(true)?,
            Op::Mul => self.mul_fast()?,
            Op::Div => {
                let b = self.pop()?;
                let a = self.pop()?;
                if a.is_float() || b.is_float() {
                    let d = b.as_f64();
                    if d == 0.0 {
                        return Err(self.err("division by zero"));
                    }
                    self.push(Value::F64(a.as_f64() / d));
                } else if a.is_unsigned() || b.is_unsigned() {
                    let d = b.as_u64();
                    if d == 0 {
                        return Err(self.err("division by zero"));
                    }
                    self.push(Value::U64(a.as_u64() / d));
                } else {
                    let d = b.as_i64();
                    if d == 0 {
                        return Err(self.err("division by zero"));
                    }
                    self.push(Value::I64(a.as_i64().wrapping_div(d)));
                }
            }
            Op::Mod => {
                let b = self.pop()?;
                let a = self.pop()?;
                if a.is_float() || b.is_float() {
                    self.push(Value::F64(a.as_f64() % b.as_f64()));
                } else {
                    let d = b.as_i64();
                    if d == 0 {
                        return Err(self.err("modulo by zero"));
                    }
                    self.push(Value::I64(a.as_i64().wrapping_rem(d)));
                }
            }
            Op::Pow => {
                let b = self.pop()?;
                let a = self.pop()?;
                if a.is_float() || b.is_float() {
                    self.push(Value::F64(a.as_f64().powf(b.as_f64())));
                } else {
                    let exp = b.as_i64();
                    if exp < 0 {
                        self.push(Value::F64((a.as_i64() as f64).powf(exp as f64)));
                    } else {
                        self.push(Value::I64(a.as_i64().wrapping_pow(exp as u32)));
                    }
                }
            }
            Op::Neg => {
                let a = self.pop()?;
                if a.is_float() {
                    self.push(Value::F64(-a.as_f64()));
                } else {
                    self.push(Value::I64(a.as_i64().wrapping_neg()));
                }
            }
            Op::Not => {
                let a = self.pop()?;
                self.push(Value::Bool(!a.is_truthy()));
            }
            Op::BitNot => {
                let a = self.pop()?;
                self.push(Value::I64(!a.as_i64()));
            }
            Op::BitAnd => self.bin_int(|a, b| a & b)?,
            Op::BitOr => self.bin_int(|a, b| a | b)?,
            Op::BitXor => self.bin_int(|a, b| a ^ b)?,
            Op::Shl => {
                let b = self.pop()?;
                let a = self.pop()?;
                if a.is_unsigned() {
                    self.push(Value::U64(a.as_u64().wrapping_shl(b.as_u64() as u32)));
                } else {
                    self.push(Value::I64(a.as_i64().wrapping_shl(b.as_u64() as u32)));
                }
            }
            Op::Shr => {
                let b = self.pop()?;
                let a = self.pop()?;
                if a.is_unsigned() {
                    self.push(Value::U64(a.as_u64().wrapping_shr(b.as_u64() as u32)));
                } else {
                    self.push(Value::I64(a.as_i64().wrapping_shr(b.as_u64() as u32)));
                }
            }
            Op::Eq => {
                let b = self.pop()?;
                let a = self.pop()?;
                self.push(Value::Bool(a == b));
            }
            Op::Ne => {
                let b = self.pop()?;
                let a = self.pop()?;
                self.push(Value::Bool(a != b));
            }
            Op::Lt => self.cmp(std::cmp::Ordering::Less, false)?,
            Op::Le => self.cmp(std::cmp::Ordering::Greater, true)?,
            Op::Gt => self.cmp(std::cmp::Ordering::Greater, false)?,
            Op::Ge => self.cmp(std::cmp::Ordering::Less, true)?,
            Op::LogXor => {
                let b = self.pop()?;
                let a = self.pop()?;
                self.push(Value::Bool(a.is_truthy() != b.is_truthy()));
            }
            Op::Jump(t) => self.frames.last_mut().unwrap().ip = t as usize,
            Op::JumpIfFalse(t) => {
                if !self.peek()?.is_truthy() {
                    self.frames.last_mut().unwrap().ip = t as usize;
                }
            }
            Op::JumpIfTrue(t) => {
                if self.peek()?.is_truthy() {
                    self.frames.last_mut().unwrap().ip = t as usize;
                }
            }
            Op::JumpIfEq(t) => {
                let val = self.pop()?;
                let expr = self.peek()?;
                if *expr == val {
                    self.frames.last_mut().unwrap().ip = t as usize;
                }
            }
            Op::JumpIfRange(t) => {
                let hi = self.pop()?;
                let lo = self.pop()?;
                let expr = self.peek()?;
                let n = expr.as_i64();
                if n >= lo.as_i64() && n <= hi.as_i64() {
                    self.frames.last_mut().unwrap().ip = t as usize;
                }
            }
            Op::CallName { name, argc } => {
                let n = self.name_at(name)?;
                self.call_named(&n, argc)?;
            }
            Op::Call(argc) => {
                let argc = argc as usize;
                if self.stack.len() < argc + 1 {
                    return Err(self.err("call stack underflow"));
                }
                let fun_i = self.stack.len() - argc - 1;
                let fun = self.stack[fun_i].clone();
                self.call_value(fun, argc as u8, true)?;
            }
            Op::Return => {
                let result = self.pop().unwrap_or(Value::Nil);
                let frame = self.frames.pop().unwrap();
                self.stack.truncate(frame.base);
                while self.handlers.last().is_some_and(|h| h.frame_i >= self.frames.len()) {
                    self.handlers.pop();
                }
                if self.spare_mem.len() < 64 && frame.mem.capacity() <= 1 << 16 {
                    self.spare_mem.push(frame.mem);
                }
                if self.frames.is_empty() {
                    return Ok(Some(result));
                }
                self.push(result);
            }
            Op::Print(n) => {
                let mut args = Vec::with_capacity(n as usize);
                for _ in 0..n {
                    args.push(self.pop()?);
                }
                args.reverse();
                let fmtv = self.pop()?;
                let fmt = self.stringify(&fmtv);
                let args = self.str_args(&args)?;
                let s = crate::runtime::format_print(&fmt, &args)?;
                self.write_str(&s)?;
            }
            Op::PutChars => {
                let v = self.pop()?;
                self.write_str(&put_chars(v.as_i64()))?;
            }
            Op::Truncate(tag) => {
                if tag == TypeTag::I64 && matches!(self.stack.last(), Some(Value::I64(_))) {
                    return Ok(None);
                }
                let v = self.pop()?.truncate(tag);
                self.push(v);
            }
            Op::AddrLocal(i) => {
                let p = self.addr_local(i)?;
                self.push(Value::Ptr(p));
            }
            Op::AddrUpvalue { depth, slot } => {
                let p = self.addr_upvalue(depth, slot)?;
                self.push(Value::Ptr(p));
            }
            Op::AddrGlobal(i) => {
                let name = self.name_at(i)?;
                let p = self.addr_global(&name)?;
                self.push(Value::Ptr(p));
            }
            Op::Load => {
                let p = self.pop_ptr()?;
                let v = self.load_ptr(&p)?;
                self.push(v);
            }
            Op::Store => {
                let val = self.pop()?;
                let p = self.pop_ptr()?;
                self.store_ptr(&p, &val)?;
                self.push(val);
            }
            Op::AsF64 => {
                let bits = self.pop()?.as_u64();
                self.push(Value::F64(f64::from_bits(bits)));
            }
            Op::PtrIdx => {
                let n = self.pop()?.as_i64();
                let p = self.pop_ptr()?;
                self.push(Value::Ptr(p.add_index(n)));
            }
            Op::PtrOff(off) => {
                let p = self.pop_ptr()?;
                self.push(Value::Ptr(p.add_bytes(off as i64)));
            }
            Op::SetWidth {
                width,
                signed,
                packed,
            } => {
                let p = self.pop_ptr()?.with_meta(width, signed, packed);
                self.push(Value::Ptr(p));
            }
            Op::Swap => {
                let a = self.pop()?;
                let b = self.pop()?;
                self.push(a);
                self.push(b);
            }
            Op::TryPush(ip) => {
                let (catch_ip, frame_i) = (ip as usize, self.frames.len() - 1);
                let same = |h: &TryHandler| h.frame_i == frame_i && h.catch_ip == catch_ip;
                if let Some(i) = self.handlers.iter().rposition(same) {
                    self.handlers.truncate(i);
                }
                self.handlers.push(TryHandler {
                    catch_ip,
                    frame_i,
                    stack_len: self.stack.len(),
                });
            }
            Op::TryPop => {
                self.handlers.pop();
            }
            Op::Throw => {
                let code = self.pop()?.as_i64();
                self.do_throw(code)?;
            }
            Op::GetExcept => self.push(Value::I64(self.except_ch)),
            Op::SetExcept => {
                self.except_ch = self.peek()?.as_i64();
            }
            Op::GetCatchExcept => {
                self.push(Value::I64(if self.catch_except { 1 } else { 0 }));
            }
            Op::SetCatchExcept => {
                self.catch_except = self.peek()?.is_truthy();
            }
            Op::AddrFun(i) => {
                let name = self.name_at(i)?;
                let fun = self
                    .globals
                    .get(name.as_ref())
                    .cloned()
                    .ok_or_else(|| self.err(format!("undefined function `{name}`")))?;
                self.push(fun);
            }
        }
        Ok(None)
    }

    fn add_sub_fast(&mut self, sub: bool) -> Result<()> {
        let n = self.stack.len();
        if n >= 2
            && let (Value::I64(a), Value::I64(b)) = (&self.stack[n - 2], &self.stack[n - 1])
        {
            let r = if sub {
                a.wrapping_sub(*b)
            } else {
                a.wrapping_add(*b)
            };
            self.stack.pop();
            self.stack[n - 2] = Value::I64(r);
            return Ok(());
        }
        let b = self.pop()?;
        let a = self.pop()?;
        self.push(self.ptr_add(a, b, sub)?);
        Ok(())
    }

    fn mul_fast(&mut self) -> Result<()> {
        let n = self.stack.len();
        if n >= 2
            && let (Value::I64(a), Value::I64(b)) = (&self.stack[n - 2], &self.stack[n - 1])
        {
            let r = a.wrapping_mul(*b);
            self.stack.pop();
            self.stack[n - 2] = Value::I64(r);
            return Ok(());
        }
        self.bin_num(|a, b, f| {
            if f {
                Value::F64(a.as_f64() * b.as_f64())
            } else if a.is_unsigned() || b.is_unsigned() {
                Value::U64(a.as_u64().wrapping_mul(b.as_u64()))
            } else {
                Value::I64(a.as_i64().wrapping_mul(b.as_i64()))
            }
        })
    }

    fn bin_num(&mut self, f: impl Fn(&Value, &Value, bool) -> Value) -> Result<()> {
        let b = self.pop()?;
        let a = self.pop()?;
        let fl = a.is_float() || b.is_float();
        self.push(f(&a, &b, fl));
        Ok(())
    }

    fn bin_int(&mut self, f: impl Fn(i64, i64) -> i64) -> Result<()> {
        let b = self.pop()?;
        let a = self.pop()?;
        self.push(Value::I64(f(a.as_i64(), b.as_i64())));
        Ok(())
    }

    #[inline]
    fn cmp(&mut self, want: std::cmp::Ordering, invert: bool) -> Result<()> {
        let n = self.stack.len();
        if n >= 2
            && let (Value::I64(a), Value::I64(b)) = (&self.stack[n - 2], &self.stack[n - 1])
        {
            let ok = (a.cmp(b) == want) != invert;
            self.stack.pop();
            self.stack[n - 2] = Value::Bool(ok);
            return Ok(());
        }
        let b = self.pop()?;
        let a = self.pop()?;
        let ord = cmp_ord(&a, &b).unwrap_or(std::cmp::Ordering::Equal);
        let mut ok = ord == want;
        if invert {
            ok = !ok;
        }
        // Le: invert Greater → not greater = less or equal. Good.
        // Ge: invert Less → not less = greater or equal. Good.
        self.push(Value::Bool(ok));
        Ok(())
    }

    fn call_named(&mut self, name: &str, argc: u8) -> Result<()> {
        let fun = self
            .globals
            .get(name)
            .cloned()
            .ok_or_else(|| self.err(format!("undefined function `{name}`")))?;
        self.call_value(fun, argc, false)
    }

    fn call_value(&mut self, fun: Value, argc: u8, fun_on_stack: bool) -> Result<()> {
        if let Value::I64(n) = fun
            && let Some(v) = self.resolve_handle(n)
        {
            return self.call_value(v, argc, fun_on_stack);
        }
        match fun {
            Value::Native(id) => {
                let mut args = Vec::with_capacity(argc as usize);
                for _ in 0..argc {
                    args.push(self.pop()?);
                }
                args.reverse();
                if fun_on_stack {
                    let _ = self.pop()?;
                }
                let result = self.dispatch_native(id, &args)?;
                self.push(result);
                Ok(())
            }
            Value::Fun(func) => {
                if self.frames.len() >= 1024 {
                    return Err(self.err("call stack overflow"));
                }
                let argc = argc as usize;
                // The callee value, when present, sits right below the arguments.
                let below = argc + usize::from(fun_on_stack);
                if self.stack.len() < below {
                    return Err(self.err("not enough arguments on stack"));
                }
                let base = self.stack.len() - below;
                let args = self.stack.len() - argc;
                let arity = func.arity as usize;
                let frame_id = self.next_frame;
                self.next_frame = self.next_frame.wrapping_add(1);
                let parent_frame_id = match &func.enclosing {
                    Some(name) => {
                        let id = self
                            .frames
                            .iter()
                            .rev()
                            .find(|f| f.func.name == *name)
                            .map(|f| f.frame_id);
                        Some(id.ok_or_else(|| {
                            self.err(format!(
                                "nested function `{}` called without enclosing `{name}`",
                                func.name
                            ))
                        })?)
                    }
                    None => None,
                };
                if func.frame_size > 4096 {
                    memory::room(func.frame_size as usize)?;
                }
                let mut mem = self.spare_mem.pop().unwrap_or_default();
                mem.clear();
                mem.resize(func.frame_size as usize, 0);
                let variadic = func.variadic;
                self.frames.push(CallFrame {
                    func,
                    ip: 0,
                    base,
                    mem,
                    frame_id,
                    parent_frame_id,
                });
                // Missing arguments stay zero, which is how NULL is stored.
                for i in 0..argc.min(arity) {
                    let arg = std::mem::replace(&mut self.stack[args + i], Value::Nil);
                    self.set_local(i as u16, &arg)?;
                }
                if variadic {
                    let extras = self.stack.split_off(args + argc.min(arity));
                    self.set_local(arity as u16, &Value::I64(extras.len() as i64))?;
                    let argv = self.pack_frame_argv(&extras);
                    self.set_local(arity as u16 + 1, &argv)?;
                }
                self.stack.truncate(base);
                Ok(())
            }
            other => Err(self.err(format!("cannot call {other}"))),
        }
    }

    fn do_throw(&mut self, code: i64) -> Result<()> {
        self.except_ch = code;
        self.catch_except = true;
        loop {
            let Some(h) = self.handlers.last().cloned() else {
                return Err(self.err(format!("uncaught exception {code}")));
            };
            if h.frame_i >= self.frames.len() {
                self.handlers.pop();
                continue;
            }
            while self.frames.len() - 1 > h.frame_i {
                let frame = self.frames.pop().unwrap();
                self.stack.truncate(frame.base);
            }
            self.stack.truncate(h.stack_len);
            self.frames[h.frame_i].ip = h.catch_ip;
            self.handlers.pop();
            return Ok(());
        }
    }

    fn intern_fun(&mut self, v: &Value) -> i64 {
        for (i, existing) in self.fun_intern.iter().enumerate() {
            match (existing, v) {
                (Value::Fun(a), Value::Fun(b)) if Rc::ptr_eq(a, b) || a.name == b.name => {
                    return pack_handle(i);
                }
                (Value::Native(a), Value::Native(b)) if a == b => return pack_handle(i),
                _ => {}
            }
        }
        let i = self.fun_intern.len();
        self.fun_intern.push(v.clone());
        pack_handle(i)
    }

    fn resolve_handle(&self, n: i64) -> Option<Value> {
        unpack_handle(n).and_then(|i| self.fun_intern.get(i).cloned())
    }

    pub fn dispatch_native(&mut self, id: NativeId, args: &[Value]) -> Result<Value> {
        crate::runtime::dispatch(self, id, args)
    }

    pub fn malloc(&mut self, size: usize) -> Result<Value> {
        let id = self.heap.alloc_zero(size)?;
        Ok(Value::Ptr(Ptr {
            loc: Loc::Heap {
                block: id,
                offset: 0,
            },
            width: 1,
            signed: false,
            packed: false,
        }))
    }

    pub fn free_ptr(&mut self, v: &Value) -> Result<Value> {
        if let Value::Ptr(Ptr {
            loc: Loc::Heap { block, .. },
            ..
        }) = v
        {
            self.heap.free(*block);
        }
        Ok(Value::Nil)
    }

    pub fn msize(&self, v: &Value) -> i64 {
        match v {
            Value::Ptr(Ptr {
                loc: Loc::Heap { block, .. },
                ..
            }) => self.heap.size(*block) as i64,
            Value::Str(s) => s.len() as i64,
            _ => 0,
        }
    }

    pub fn heap_live_blocks(&self) -> usize {
        self.heap.live_blocks()
    }

    pub fn heap_live_bytes(&self) -> usize {
        self.heap.live_bytes()
    }

    pub fn heap_total_slots(&self) -> usize {
        self.heap.total_slots()
    }

    pub fn intern_str(&mut self, s: &str) -> Result<Value> {
        let id = self.heap.alloc_copy(s.as_bytes(), &[0])?;
        Ok(Value::Ptr(Ptr {
            loc: Loc::Heap {
                block: id,
                offset: 0,
            },
            width: 1,
            signed: false,
            packed: false,
        }))
    }

    pub fn set_stdin_bytes(&mut self, data: &[u8]) {
        self.stdin = Box::new(std::io::Cursor::new(data.to_vec()));
    }

    pub fn set_script_args(&mut self, args: &[String]) -> Result<()> {
        self.globals
            .insert("argc".into(), Value::I64(args.len() as i64));
        let mut ptrs = Vec::new();
        for a in args {
            ptrs.push(self.intern_str(a)?);
        }
        let mut argv = self.pack_argv(&ptrs)?;
        if let Value::Ptr(ref mut p) = argv {
            p.packed = true;
            p.width = 8;
        }
        self.globals.insert("argv".into(), argv);
        Ok(())
    }

    pub fn read_stdin(&mut self, n: usize) -> Result<Vec<u8>> {
        memory::room(n)?;
        let mut buf = vec![0u8; n];
        let k = self.stdin.read(&mut buf).unwrap_or(0);
        buf.truncate(k);
        Ok(buf)
    }

    pub fn read_stdin_line(&mut self) -> Result<Option<String>> {
        let mut buf = Vec::new();
        let mut saw = false;
        loop {
            let mut b = [0u8; 1];
            match self.stdin.read(&mut b) {
                Ok(0) if !saw => return Ok(None),
                Ok(0) => break,
                Ok(_) => {
                    saw = true;
                    if b[0] == b'\n' {
                        break;
                    }
                    if b[0] != b'\r' {
                        buf.push(b[0]);
                    }
                }
                Err(_) if !saw => return Ok(None),
                Err(_) => break,
            }
        }
        Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
    }

    pub fn alloc_bytes(&mut self, data: &[u8]) -> Result<Value> {
        let end: &[u8] = if data.last() == Some(&0) { &[] } else { &[0] };
        let id = self.heap.alloc_copy(data, end)?;
        Ok(Value::Ptr(Ptr {
            loc: Loc::Heap {
                block: id,
                offset: 0,
            },
            width: 1,
            signed: false,
            packed: false,
        }))
    }

    pub fn copy_from(&self, v: &Value, n: usize) -> Result<Vec<u8>> {
        match v {
            Value::Ptr(p) if !p.is_null() => self.read_bytes(p.loc, p.loc, n),
            Value::Str(s) => {
                let b = s.as_bytes();
                Ok(b[..n.min(b.len())].to_vec())
            }
            _ => Err(self.err("expected pointer")),
        }
    }

    pub fn copy_into(&mut self, v: &Value, data: &[u8]) -> Result<()> {
        match v {
            Value::Ptr(p) if !p.is_null() => self.write_bytes(p.loc, data),
            _ => Err(self.err("expected pointer")),
        }
    }

    pub fn sys_open(&mut self, path: &str, mode: i64) -> Result<Value> {
        use std::fs::OpenOptions;
        if self.files.len() == self.files.capacity() {
            memory::room((self.files.len() + 1) * 128)?;
        }
        let mut o = OpenOptions::new();
        match mode {
            0 => {
                o.read(true);
            }
            1 => {
                o.write(true).create(true).truncate(true);
            }
            2 => {
                o.write(true).create(true).append(true);
            }
            _ => {
                o.read(true).write(true).create(true);
            }
        }
        match o.open(path) {
            Ok(f) => {
                let fd = self.next_fd;
                self.next_fd += 1;
                self.files.insert(fd, f);
                Ok(Value::I64(fd))
            }
            Err(_) => Ok(Value::I64(-1)),
        }
    }

    pub fn sys_close(&mut self, fd: i64) -> Value {
        self.files.remove(&fd);
        Value::Nil
    }

    pub fn sys_read(&mut self, fd: i64, dst: &Value, n: usize) -> Result<Value> {
        if fd == 0 {
            let buf = self.read_stdin(n)?;
            let k = buf.len();
            self.copy_into(dst, &buf)?;
            return Ok(Value::I64(k as i64));
        }
        use std::io::Read;
        memory::room(n)?;
        let mut buf = vec![0u8; n];
        let k = {
            let Some(f) = self.files.get_mut(&fd) else {
                return Ok(Value::I64(-1));
            };
            match f.read(&mut buf) {
                Ok(k) => k,
                Err(_) => return Ok(Value::I64(-1)),
            }
        };
        buf.truncate(k);
        self.copy_into(dst, &buf)?;
        Ok(Value::I64(k as i64))
    }

    pub fn sys_write(&mut self, fd: i64, src: &Value, n: usize) -> Result<Value> {
        let buf = self.copy_from(src, n)?;
        if fd == 1 || fd == 2 {
            self.write_str(&String::from_utf8_lossy(&buf))?;
            return Ok(Value::I64(buf.len() as i64));
        }
        use std::io::Write;
        let Some(f) = self.files.get_mut(&fd) else {
            return Ok(Value::I64(-1));
        };
        match f.write(&buf) {
            Ok(k) => Ok(Value::I64(k as i64)),
            Err(_) => Ok(Value::I64(-1)),
        }
    }

    fn pop_ptr(&mut self) -> Result<Ptr> {
        match self.pop()? {
            Value::Ptr(p) => Ok(p),
            Value::Nil => Ok(Ptr::null()),
            Value::Str(s) => {
                let v = self.intern_str(&s)?;
                match v {
                    Value::Ptr(p) => Ok(p),
                    _ => unreachable!(),
                }
            }
            other => Err(self.err(format!("expected pointer, got {other}"))),
        }
    }

    fn ptr_add(&self, a: Value, b: Value, sub: bool) -> Result<Value> {
        match (a, b) {
            (Value::Ptr(p), Value::Ptr(q)) if sub => {
                let pa = offset_of(&p);
                let pb = offset_of(&q);
                let w = p.width.max(1) as i64;
                Ok(Value::I64((pa as i64 - pb as i64) / w))
            }
            (Value::Ptr(p), v) => {
                let n = if sub { -v.as_i64() } else { v.as_i64() };
                Ok(Value::Ptr(p.add_index(n)))
            }
            (v, Value::Ptr(p)) if !sub => Ok(Value::Ptr(p.add_index(v.as_i64()))),
            (a, b) if sub => {
                if a.is_float() || b.is_float() {
                    Ok(Value::F64(a.as_f64() - b.as_f64()))
                } else if a.is_unsigned() || b.is_unsigned() {
                    Ok(Value::U64(a.as_u64().wrapping_sub(b.as_u64())))
                } else {
                    Ok(Value::I64(a.as_i64().wrapping_sub(b.as_i64())))
                }
            }
            (a, b) => {
                if a.is_float() || b.is_float() {
                    Ok(Value::F64(a.as_f64() + b.as_f64()))
                } else if a.is_unsigned() || b.is_unsigned() {
                    Ok(Value::U64(a.as_u64().wrapping_add(b.as_u64())))
                } else {
                    Ok(Value::I64(a.as_i64().wrapping_add(b.as_i64())))
                }
            }
        }
    }

    fn current_slot(&self, i: u16) -> Result<(SlotInfo, u32)> {
        let f = self.frames.last().ok_or_else(|| self.err("no frame"))?;
        let slot = f
            .func
            .slots
            .get(i as usize)
            .copied()
            .ok_or_else(|| self.err("bad local slot"))?;
        Ok((slot, f.frame_id))
    }

    fn upvalue_target(&self, depth: u8, slot: u16) -> Result<(SlotInfo, u32)> {
        let mut fid = self
            .frames
            .last()
            .ok_or_else(|| self.err("no frame"))?
            .parent_frame_id;
        let mut left = depth.max(1);
        while left > 1 {
            let id = fid.ok_or_else(|| self.err("no enclosing frame"))?;
            let f = self
                .frames
                .iter()
                .find(|f| f.frame_id == id)
                .ok_or_else(|| self.err("missing frame"))?;
            fid = f.parent_frame_id;
            left -= 1;
        }
        let id = fid.ok_or_else(|| self.err("no enclosing frame"))?;
        let f = self
            .frames
            .iter()
            .find(|f| f.frame_id == id)
            .ok_or_else(|| self.err("missing frame"))?;
        let info = f
            .func
            .slots
            .get(slot as usize)
            .cloned()
            .ok_or_else(|| self.err("bad upvalue slot"))?;
        Ok((info, f.frame_id))
    }

    fn get_upvalue(&self, depth: u8, slot: u16) -> Result<Value> {
        let (info, frame_id) = self.upvalue_target(depth, slot)?;
        self.load_slot(
            Loc::Frame {
                frame_id,
                offset: info.offset,
            },
            &info,
        )
    }

    fn set_upvalue(&mut self, depth: u8, slot: u16, v: &Value) -> Result<()> {
        let (info, frame_id) = self.upvalue_target(depth, slot)?;
        self.store_slot(
            Loc::Frame {
                frame_id,
                offset: info.offset,
            },
            &info,
            v,
        )
    }

    fn addr_upvalue(&self, depth: u8, slot: u16) -> Result<Ptr> {
        let (info, frame_id) = self.upvalue_target(depth, slot)?;
        Ok(Ptr {
            loc: Loc::Frame {
                frame_id,
                offset: info.offset,
            },
            width: info.stride.max(1) as u8,
            signed: info.signed,
            packed: false,
        })
    }

    fn get_local(&self, i: u16) -> Result<Value> {
        let (slot, frame_id) = self.current_slot(i)?;
        self.load_slot(
            Loc::Frame {
                frame_id,
                offset: slot.offset,
            },
            &slot,
        )
    }

    fn set_local(&mut self, i: u16, v: &Value) -> Result<()> {
        let (slot, frame_id) = self.current_slot(i)?;
        self.store_slot(
            Loc::Frame {
                frame_id,
                offset: slot.offset,
            },
            &slot,
            v,
        )
    }

    /// Slot of the global named by constant `i`, if it lives in global memory.
    #[inline]
    fn global_slot(&self, i: u16) -> Option<SlotInfo> {
        let chunk = &self.frames.last()?.func.chunk;
        let cache = chunk.slot_cache.get(i as usize)?;
        if let Some((epoch, slot)) = cache.get()
            && epoch == self.slot_epoch
        {
            return Some(slot);
        }
        let Some(Value::Str(name)) = chunk.constants.get(i as usize) else {
            return None;
        };
        let slot = *self.global_slots.get(name.as_ref())?;
        cache.set(Some((self.slot_epoch, slot)));
        Some(slot)
    }

    fn get_global(&self, name: &str) -> Result<Value> {
        if let Some(slot) = self.global_slots.get(name).cloned() {
            return self.load_slot(
                Loc::Global {
                    offset: slot.offset,
                },
                &slot,
            );
        }
        self.globals
            .get(name)
            .cloned()
            .ok_or_else(|| self.err(format!("undefined `{name}`")))
    }

    fn set_global(&mut self, name: &str, v: &Value) -> Result<()> {
        if let Some(slot) = self.global_slots.get(name).cloned() {
            return self.store_slot(
                Loc::Global {
                    offset: slot.offset,
                },
                &slot,
                v,
            );
        }
        if self.globals.contains_key(name) {
            self.globals.insert(name.to_string(), v.clone());
            return Ok(());
        }
        Err(self.err(format!("undefined `{name}`")))
    }

    fn addr_local(&self, i: u16) -> Result<Ptr> {
        let (slot, frame_id) = self.current_slot(i)?;
        Ok(Ptr {
            loc: Loc::Frame {
                frame_id,
                offset: slot.offset,
            },
            width: slot.stride.max(1) as u8,
            signed: slot.signed,
            packed: false,
        })
    }

    fn addr_global(&self, name: &str) -> Result<Ptr> {
        let slot = self
            .global_slots
            .get(name)
            .cloned()
            .ok_or_else(|| self.err(format!("undefined `{name}`")))?;
        Ok(Ptr {
            loc: Loc::Global {
                offset: slot.offset,
            },
            width: slot.stride.max(1) as u8,
            signed: slot.signed,
            packed: false,
        })
    }

    fn load_slot(&self, loc: Loc, slot: &SlotInfo) -> Result<Value> {
        match slot.form {
            SlotForm::Array | SlotForm::Aggr => Ok(Value::Ptr(Ptr {
                loc,
                width: slot.stride.max(1) as u8,
                signed: slot.signed,
                packed: false,
            })),
            SlotForm::Ptr => {
                let bits = self.read_u64(loc)?;
                let mut p = Ptr::unpack(bits);
                if p.width < 2 {
                    p.width = slot.stride.max(1) as u8;
                    p.signed = slot.signed;
                }
                Ok(if p.is_null() {
                    Value::Nil
                } else {
                    Value::Ptr(p)
                })
            }
            SlotForm::Scalar => {
                let p = Ptr {
                    loc,
                    width: slot.size.max(1) as u8,
                    signed: slot.signed,
                    packed: false,
                };
                if slot.tag == TypeTag::F64 {
                    let bits = self.read_u64(loc)?;
                    Ok(Value::F64(f64::from_le_bytes(bits.to_le_bytes())))
                } else {
                    self.load_ptr(&p)
                }
            }
        }
    }

    fn store_slot(&mut self, loc: Loc, slot: &SlotInfo, v: &Value) -> Result<()> {
        match slot.form {
            SlotForm::Array | SlotForm::Aggr => {
                if let Value::Ptr(src) = v {
                    let n = slot.size as usize;
                    let bytes = self.read_bytes(src.loc, src.loc, n)?;
                    self.write_bytes(loc, &bytes)?;
                }
                Ok(())
            }
            SlotForm::Ptr => {
                let packed = match v {
                    Value::Ptr(p) => {
                        let mut p = *p;
                        p.width = slot.stride.max(1) as u8;
                        p.signed = slot.signed;
                        p.pack()
                    }
                    Value::Nil => 0,
                    Value::Str(s) => {
                        let Value::Ptr(p) = self.intern_str(s)? else {
                            unreachable!()
                        };
                        let mut p = p;
                        p.width = slot.stride.max(1) as u8;
                        p.pack()
                    }
                    other => other.as_u64(),
                };
                self.write_u64(loc, packed)
            }
            SlotForm::Scalar => {
                let p = Ptr {
                    loc,
                    width: slot.size.max(1) as u8,
                    signed: slot.signed,
                    packed: false,
                };
                self.store_ptr(&p, v)
            }
        }
    }

    #[inline]
    fn read_u64(&self, loc: Loc) -> Result<u64> {
        self.read_bits(loc, 8)
    }

    /// Zero-extended little-endian load of `n` bytes (1 to 8).
    #[inline]
    fn read_bits(&self, loc: Loc, n: usize) -> Result<u64> {
        let (slice, off) = self.region(loc)?;
        let start = off as usize;
        if let Some(b) = slice.get(start..start + 8) {
            let bits = u64::from_le_bytes(b.try_into().unwrap());
            return Ok(if n == 8 {
                bits
            } else {
                bits & ((1 << (n * 8)) - 1)
            });
        }
        let Some(b) = slice.get(start..start + n) else {
            return Err(self.err("pointer load out of bounds"));
        };
        let mut tmp = [0u8; 8];
        tmp[..n].copy_from_slice(b);
        Ok(u64::from_le_bytes(tmp))
    }

    fn write_u64(&mut self, loc: Loc, v: u64) -> Result<()> {
        self.write_bytes(loc, &v.to_le_bytes())
    }

    fn region(&self, loc: Loc) -> Result<(&[u8], u32)> {
        match loc {
            Loc::Null => Err(self.err("null pointer dereference")),
            Loc::Heap { block, offset } => Ok((self.heap.get(block)?, offset)),
            Loc::Global { offset } => Ok((self.global_mem.as_slice(), offset)),
            Loc::Frame { frame_id, offset } => {
                let mem = self
                    .frames
                    .iter()
                    .rev()
                    .find(|f| f.frame_id == frame_id)
                    .map(|f| f.mem.as_slice())
                    .ok_or_else(|| self.err("dangling stack pointer"))?;
                Ok((mem, offset))
            }
        }
    }

    fn read_bytes(&self, loc: Loc, _same: Loc, n: usize) -> Result<Vec<u8>> {
        let (slice, off) = self.region(loc)?;
        let start = off as usize;
        let end = start.checked_add(n).ok_or_else(|| self.err("overflow"))?;
        if end > slice.len() {
            return Err(self.err("pointer load out of bounds"));
        }
        if n > 4096 {
            memory::room(n)?;
        }
        Ok(slice[start..end].to_vec())
    }

    fn write_bytes(&mut self, loc: Loc, data: &[u8]) -> Result<()> {
        match loc {
            Loc::Null => Err(self.err("null pointer dereference")),
            Loc::Heap { block, offset } => {
                let buf = self.heap.get_mut(block)?;
                let start = offset as usize;
                let end = start + data.len();
                if end > buf.len() {
                    return Err(self.err("pointer store out of bounds"));
                }
                buf[start..end].copy_from_slice(data);
                Ok(())
            }
            Loc::Global { offset } => {
                let start = offset as usize;
                let end = start + data.len();
                if end > self.global_mem.len() {
                    return Err(self.err("pointer store out of bounds"));
                }
                self.global_mem[start..end].copy_from_slice(data);
                Ok(())
            }
            Loc::Frame { frame_id, offset } => {
                let idx = self
                    .frames
                    .iter()
                    .rposition(|f| f.frame_id == frame_id)
                    .ok_or_else(|| Error::msg("dangling stack pointer"))?;
                let buf = self.frames[idx].mem.as_mut_slice();
                let start = offset as usize;
                let end = start + data.len();
                if end > buf.len() {
                    return Err(self.err("pointer store out of bounds"));
                }
                buf[start..end].copy_from_slice(data);
                Ok(())
            }
        }
    }

    fn load_ptr(&self, p: &Ptr) -> Result<Value> {
        if p.is_null() {
            return Err(self.err("null pointer dereference"));
        }
        if p.packed {
            let bits = self.read_u64(p.loc)?;
            if bits == 0 {
                return Ok(Value::Nil);
            }
            if let Some(fun) = self.resolve_handle(bits as i64) {
                return Ok(fun);
            }
            let mut q = Ptr::unpack(bits);
            q.width = p.width;
            q.signed = p.signed;
            q.packed = false;
            return Ok(if q.is_null() {
                Value::Nil
            } else {
                Value::Ptr(q)
            });
        }
        let width = p.width.max(1);
        if width > 8 {
            return Err(self.err("invalid load width"));
        }
        let v = memory::value_from_bits(self.read_bits(p.loc, width as usize)?, width, p.signed);
        if let Value::I64(n) = v
            && let Some(fun) = self.resolve_handle(n)
        {
            return Ok(fun);
        }
        Ok(v)
    }

    fn store_ptr(&mut self, p: &Ptr, v: &Value) -> Result<()> {
        if p.is_null() {
            return Err(self.err("null pointer dereference"));
        }
        let handle;
        let stored = match v {
            Value::Fun(_) | Value::Native(_) => {
                handle = Value::I64(self.intern_fun(v));
                &handle
            }
            _ => v,
        };
        if p.packed {
            let bits = match stored {
                Value::Ptr(q) => {
                    let mut q = *q;
                    q.width = p.width;
                    q.signed = p.signed;
                    q.packed = false;
                    q.pack()
                }
                Value::Nil => 0,
                Value::Str(s) => {
                    let Value::Ptr(q) = self.intern_str(s)? else {
                        unreachable!()
                    };
                    let mut q = q;
                    q.width = p.width;
                    q.signed = p.signed;
                    q.pack()
                }
                other => other.as_u64(),
            };
            return self.write_bytes(p.loc, &bits.to_le_bytes());
        }
        let width = p.width.max(1);
        let bits = memory::bits_from_value(stored, width)?;
        self.write_bytes(p.loc, &bits.to_le_bytes()[..width as usize])
    }

    pub fn stringify(&self, v: &Value) -> String {
        match v {
            Value::Str(s) => s.to_string(),
            Value::Ptr(p) if !p.is_null() => self.read_cstr(p).unwrap_or_default(),
            other => other.to_string(),
        }
    }

    /// `%s` için işaretçilerin gösterdiği metinler; her biri en çok 1 MB (`read_cstr`).
    pub fn str_args(&self, args: &[Value]) -> Result<Vec<Value>> {
        let text = |a: &Value| match a {
            Value::Ptr(_) => {
                memory::room(1 << 16)?;
                Ok(Value::Str(self.stringify(a).into()))
            }
            _ => Ok(a.clone()),
        };
        args.iter().map(text).collect()
    }

    pub fn read_cstr(&self, p: &Ptr) -> Result<String> {
        let mut bytes = Vec::new();
        let mut off = 0u32;
        loop {
            let loc = match p.loc {
                Loc::Heap { block, offset } => Loc::Heap {
                    block,
                    offset: offset + off,
                },
                Loc::Global { offset } => Loc::Global {
                    offset: offset + off,
                },
                Loc::Frame { frame_id, offset } => Loc::Frame {
                    frame_id,
                    offset: offset + off,
                },
                Loc::Null => return Ok(String::new()),
            };
            let b = self.read_bytes(loc, loc, 1)?;
            if b[0] == 0 {
                break;
            }
            bytes.push(b[0]);
            off += 1;
            if off > 1 << 20 {
                break;
            }
        }
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    pub fn memcpy(&mut self, dst: &Value, src: &Value, n: usize) -> Result<Value> {
        let d = match dst {
            Value::Ptr(p) => *p,
            _ => return Err(self.err("MemCpy dst is not a pointer")),
        };
        let bytes = match src {
            Value::Ptr(p) => self.read_bytes(p.loc, p.loc, n)?,
            Value::Str(st) => {
                let raw = st.as_bytes();
                if n > raw.len() + 1 {
                    return Err(self.err("pointer load out of bounds"));
                }
                let mut buf = Vec::with_capacity(n);
                let take = n.min(raw.len());
                buf.extend_from_slice(&raw[..take]);
                if n > raw.len() {
                    buf.push(0);
                }
                buf
            }
            _ => return Err(self.err("MemCpy src is not a pointer")),
        };
        self.write_bytes(d.loc, &bytes)?;
        Ok(dst.clone())
    }

    pub fn memset(&mut self, dst: &Value, val: u8, n: usize) -> Result<Value> {
        let d = match dst {
            Value::Ptr(p) => *p,
            _ => return Err(self.err("MemSet dst is not a pointer")),
        };
        memory::room(n)?;
        let bytes = vec![val; n];
        self.write_bytes(d.loc, &bytes)?;
        Ok(dst.clone())
    }

    fn pack_frame_argv(&mut self, extras: &[Value]) -> Value {
        let frame = self.frames.last_mut().unwrap();
        let off = (frame.mem.len() + 7) & !7;
        frame.mem.resize(off + extras.len() * 8, 0);
        for (i, v) in extras.iter().enumerate() {
            let bits = match v {
                Value::Ptr(p) => p.pack(),
                other => other.as_u64(),
            };
            let pos = off + i * 8;
            frame.mem[pos..pos + 8].copy_from_slice(&bits.to_le_bytes());
        }
        Value::Ptr(Ptr {
            loc: Loc::Frame {
                frame_id: frame.frame_id,
                offset: off as u32,
            },
            width: 8,
            signed: true,
            packed: false,
        })
    }

    fn pack_argv(&mut self, extras: &[Value]) -> Result<Value> {
        let mut buf = vec![0u8; extras.len() * 8];
        for (i, v) in extras.iter().enumerate() {
            let bits = match v {
                Value::Ptr(p) => p.pack(),
                other => other.as_u64(),
            };
            buf[i * 8..i * 8 + 8].copy_from_slice(&bits.to_le_bytes());
        }
        let id = self.heap.alloc_copy(&buf, &[])?;
        Ok(Value::Ptr(Ptr {
            loc: Loc::Heap {
                block: id,
                offset: 0,
            },
            width: 8,
            signed: true,
            packed: false,
        }))
    }

    pub fn rng_next(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x
    }

    pub fn seed(&mut self, s: u64) {
        self.rng = s | 1;
    }

    pub fn sleep_ms(&self, ms: u64) {
        thread::sleep(Duration::from_millis(ms));
    }
}

fn offset_of(p: &Ptr) -> u32 {
    match p.loc {
        Loc::Null => 0,
        Loc::Heap { offset, .. } | Loc::Frame { offset, .. } | Loc::Global { offset } => offset,
    }
}

fn put_chars(n: i64) -> String {
    let mut bytes = Vec::new();
    let mut x = n as u64;
    while x != 0 {
        bytes.push((x & 0xFF) as u8);
        x >>= 8;
    }
    if bytes.is_empty() {
        bytes.push(0);
    }
    String::from_utf8_lossy(&bytes)
        .trim_end_matches('\0')
        .to_string()
}
