#[allow(unused_imports)]
use std::prelude::*;
use crate::ast::*;
use crate::error::{Error, Result, Span};
use crate::layout::{self, Layout};
use crate::value::{Chunk, Function, Op, SlotForm, SlotInfo, TypeTag, Value};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

struct Local {
    name: String,
    depth: i32,
    ty: Ty,
    slot: u16,
}

#[derive(Clone)]
struct ParentSlot {
    name: String,
    slot: u16,
    ty: Ty,
    depth: u8,
}

struct LoopCtx {
    break_jumps: Vec<usize>,
}

#[derive(Clone)]
struct FnInfo {
    arity: u8,
    variadic: bool,
    defaults: Vec<Option<Expr>>,
}

pub struct Compiler {
    chunk: Chunk,
    locals: Vec<Local>,
    scope_depth: i32,
    loops: Vec<LoopCtx>,
    labels: HashMap<String, usize>,
    pending_gotos: Vec<(String, usize, Span)>,
    functions: HashMap<String, FnInfo>,
    natives: HashMap<String, FnInfo>,
    layouts: HashMap<String, Layout>,
    compiled_fns: HashMap<String, Rc<Function>>,
    defined_fns: HashSet<String>,
    global_slots: HashMap<String, SlotInfo>,
    global_types: HashMap<String, Ty>,
    global_size: u32,
    slots: Vec<SlotInfo>,
    frame_top: u32,
    frame_size: u32,
    last_class: Option<String>,
    local_names: Vec<String>,
    fn_name: String,
    parent_slots: Vec<ParentSlot>,
    class_methods: HashMap<String, HashMap<String, String>>,
    this_class: Option<String>,
}

pub struct Compiled {
    pub script: Rc<Function>,
    pub functions: HashMap<String, Rc<Function>>,
    pub global_slots: HashMap<String, SlotInfo>,
    pub global_size: u32,
    pub exe_stdout: String,
}

impl Compiler {
    fn new_fn() -> Self {
        let mut natives = HashMap::new();
        for (n, a, v) in native_sigs() {
            natives.insert(
                n.to_string(),
                FnInfo {
                    arity: a,
                    variadic: v,
                    defaults: vec![],
                },
            );
        }
        Self {
            chunk: Chunk::new(),
            locals: Vec::new(),
            scope_depth: 0,
            loops: Vec::new(),
            labels: HashMap::new(),
            pending_gotos: Vec::new(),
            functions: HashMap::new(),
            natives,
            layouts: HashMap::new(),
            compiled_fns: HashMap::new(),
            defined_fns: HashSet::new(),
            global_slots: HashMap::new(),
            global_types: HashMap::new(),
            global_size: 0,
            slots: Vec::new(),
            frame_top: 0,
            frame_size: 0,
            last_class: None,
            local_names: Vec::new(),
            fn_name: "<script>".into(),
            parent_slots: Vec::new(),
            class_methods: HashMap::new(),
            this_class: None,
        }
    }

    pub fn compile(program: &Program) -> Result<Compiled> {
        let mut c = Self::new_fn();

        for item in &program.items {
            match item {
                Item::Class(cl) => {
                    let layout = layout::layout_from_decl(cl, &c.layouts);
                    c.layouts.insert(cl.name.clone(), layout);
                    let mut mm = HashMap::new();
                    for m in &cl.methods {
                        let short = m.name.rsplit('.').next().unwrap_or(&m.name).to_string();
                        mm.insert(short, m.name.clone());
                        if m.body.is_some() || !c.functions.contains_key(&m.name) {
                            c.functions.insert(
                                m.name.clone(),
                                FnInfo {
                                    arity: m.params.len() as u8,
                                    variadic: m.variadic,
                                    defaults: m.params.iter().map(|p| p.default.clone()).collect(),
                                },
                            );
                        }
                        if m.body.is_some() {
                            c.defined_fns.insert(m.name.clone());
                        }
                    }
                    c.class_methods.insert(cl.name.clone(), mm);
                }
                Item::Function(f) => {
                    if f.body.is_some() || !c.functions.contains_key(&f.name) {
                        c.functions.insert(
                            f.name.clone(),
                            FnInfo {
                                arity: f.params.len() as u8,
                                variadic: f.variadic,
                                defaults: f.params.iter().map(|p| p.default.clone()).collect(),
                            },
                        );
                    }
                    if f.body.is_some() {
                        c.defined_fns.insert(f.name.clone());
                    }
                }
                _ => {}
            }
        }

        for item in &program.items {
            if let Item::Stmt(Stmt::Var(decl)) = item {
                for v in &decl.vars {
                    let ty = global_var_ty(v);
                    c.add_global(v.name.clone(), ty);
                }
            }
        }
        c.global_types.entry("argc".into()).or_insert(Ty::I64);
        c.global_types
            .entry("argv".into())
            .or_insert(Ty::Ptr(Box::new(Ty::Ptr(Box::new(Ty::U8)))));

        for item in &program.items {
            match item {
                Item::Function(f) if f.body.is_some() => {
                    let (compiled, nested) = compile_function(
                        f,
                        &c.functions,
                        &c.natives,
                        &c.defined_fns,
                        &c.layouts,
                        &c.global_slots,
                        &c.global_types,
                        Vec::new(),
                        None,
                        c.class_methods.clone(),
                        None,
                    )?;
                    c.compiled_fns.insert(f.name.clone(), compiled);
                    c.compiled_fns.extend(nested);
                }
                Item::Class(cl) => {
                    for m in &cl.methods {
                        if m.body.is_none() {
                            continue;
                        }
                        let (compiled, nested) = compile_function(
                            m,
                            &c.functions,
                            &c.natives,
                            &c.defined_fns,
                            &c.layouts,
                            &c.global_slots,
                            &c.global_types,
                            Vec::new(),
                            None,
                            c.class_methods.clone(),
                            Some(cl.name.clone()),
                        )?;
                        c.compiled_fns.insert(m.name.clone(), compiled);
                        c.compiled_fns.extend(nested);
                    }
                }
                _ => {}
            }
        }

        for item in &program.items {
            match item {
                Item::Stmt(s) => c.compile_stmt(s)?,
                Item::Function(_) | Item::Class(_) | Item::Include { .. } | Item::Exe { .. } => {}
            }
        }

        let span = Span::new("<script>", 1, 1);
        c.chunk.emit(Op::Nil, span.clone());
        c.chunk.emit(Op::Return, span);
        c.patch_gotos()?;

        let script = Rc::new(Function {
            name: "<script>".into(),
            arity: 0,
            variadic: false,
            chunk: c.chunk,
            frame_size: c.frame_size,
            slots: c.slots,
            local_names: c.local_names,
            enclosing: None,
        });

        Ok(Compiled {
            script,
            functions: c.compiled_fns,
            global_slots: c.global_slots,
            global_size: c.global_size,
            exe_stdout: String::new(),
        })
    }

    fn emit(&mut self, op: Op, span: Span) {
        self.chunk.emit(op, span);
    }

    fn emit_const(&mut self, v: Value, span: Span) {
        let i = self.chunk.add_const(v);
        self.emit(Op::Const(i), span);
    }

    fn begin_scope(&mut self) {
        self.scope_depth += 1;
    }

    fn end_scope(&mut self, _span: &Span) {
        self.scope_depth -= 1;
        while self
            .locals
            .last()
            .is_some_and(|l| l.depth > self.scope_depth)
        {
            self.locals.pop();
        }
    }

    fn add_local(&mut self, name: String, ty: Ty) -> u16 {
        let (size, stride, form, tag, signed) = self.slot_parts(&ty);
        let align = size.clamp(1, 8);
        self.frame_top = layout::align_up(self.frame_top, align);
        let offset = self.frame_top;
        self.frame_top = self.frame_top.saturating_add(size.max(1));
        self.frame_size = self.frame_size.max(self.frame_top);
        let slot = self.slots.len() as u16;
        self.slots.push(SlotInfo {
            offset,
            size: size.max(1),
            stride,
            tag,
            form,
            signed,
        });
        self.locals.push(Local {
            name: name.clone(),
            depth: self.scope_depth,
            ty,
            slot,
        });
        if self.local_names.len() <= slot as usize {
            self.local_names.resize(slot as usize + 1, String::new());
        }
        self.local_names[slot as usize] = name;
        slot
    }

    fn add_global(&mut self, name: String, ty: Ty) {
        if self.global_slots.contains_key(&name) {
            return;
        }
        let (size, stride, form, tag, signed) = self.slot_parts(&ty);
        let align = size.clamp(1, 8);
        self.global_size = layout::align_up(self.global_size, align);
        let offset = self.global_size;
        self.global_size = self.global_size.saturating_add(size.max(1));
        self.global_slots.insert(
            name.clone(),
            SlotInfo {
                offset,
                size: size.max(1),
                stride,
                tag,
                form,
                signed,
            },
        );
        self.global_types.insert(name, ty);
    }

    fn slot_parts(&self, ty: &Ty) -> (u32, u32, SlotForm, TypeTag, bool) {
        let size = layout::ty_size(ty, &self.layouts);
        let stride = layout::ty_stride(ty, &self.layouts);
        let signed = layout::ty_signed(ty);
        let tag = TypeTag::from_ty(ty);
        let form = match ty {
            Ty::Ptr(_) | Ty::Array(_, None) => SlotForm::Ptr,
            Ty::Array(_, Some(_)) => SlotForm::Array,
            Ty::Class(_) => SlotForm::Aggr,
            _ => SlotForm::Scalar,
        };
        (size, stride, form, tag, signed)
    }

    fn resolve_local(&self, name: &str) -> Option<u16> {
        for loc in self.locals.iter().rev() {
            if loc.name == name {
                return Some(loc.slot);
            }
        }
        None
    }

    fn local_ty(&self, slot: u16) -> Option<&Ty> {
        self.locals.iter().find(|l| l.slot == slot).map(|l| &l.ty)
    }

    fn resolve_upvalue(&self, name: &str) -> Option<(u8, u16, Ty)> {
        self.parent_slots
            .iter()
            .rev()
            .find(|p| p.name == name)
            .map(|p| (p.depth, p.slot, p.ty.clone()))
    }

    fn compile_nested_fn(&mut self, f: &FnDecl) -> Result<()> {
        if f.body.is_none() {
            return Err(Error::at(
                f.span.clone(),
                format!("nested function `{}` needs a body", f.name),
            ));
        }
        let mut parent_slots = self.parent_slots.clone();
        for p in &mut parent_slots {
            p.depth = p.depth.saturating_add(1);
        }
        for loc in &self.locals {
            parent_slots.push(ParentSlot {
                name: loc.name.clone(),
                slot: loc.slot,
                ty: loc.ty.clone(),
                depth: 1,
            });
        }
        self.functions.insert(
            f.name.clone(),
            FnInfo {
                arity: f.params.len() as u8,
                variadic: f.variadic,
                defaults: f.params.iter().map(|p| p.default.clone()).collect(),
            },
        );
        self.defined_fns.insert(f.name.clone());
        let (compiled, nested) = compile_function(
            f,
            &self.functions,
            &self.natives,
            &self.defined_fns,
            &self.layouts,
            &self.global_slots,
            &self.global_types,
            parent_slots,
            Some(self.fn_name.clone()),
            self.class_methods.clone(),
            self.this_class.clone(),
        )?;
        self.compiled_fns.insert(f.name.clone(), compiled);
        self.compiled_fns.extend(nested);
        Ok(())
    }

    fn compile_stmt(&mut self, stmt: &Stmt) -> Result<()> {
        match stmt {
            Stmt::Empty => Ok(()),
            Stmt::Block(ss) => {
                let span = Span::new("<block>", 1, 1);
                self.begin_scope();
                for s in ss {
                    self.compile_stmt(s)?;
                }
                self.end_scope(&span);
                Ok(())
            }
            Stmt::Var(decl) => self.compile_var_decl(decl),
            Stmt::Expr(e) => {
                self.compile_expr(e, false)?;
                self.emit(Op::Pop, e.span());
                Ok(())
            }
            Stmt::Print { fmt, args, span } => {
                if let Some(f) = fmt {
                    self.compile_expr(f, false)?;
                } else {
                    self.emit_const(Value::Str("".into()), span.clone());
                }
                for a in args {
                    self.compile_expr(a, false)?;
                }
                self.emit(Op::Print(args.len() as u8), span.clone());
                Ok(())
            }
            Stmt::PutChars(e) => {
                self.compile_expr(e, false)?;
                self.emit(Op::PutChars, e.span());
                Ok(())
            }
            Stmt::If {
                cond,
                then_b,
                else_b,
            } => self.compile_if(cond, then_b, else_b.as_deref()),
            Stmt::While { cond, body } => self.compile_while(cond, body),
            Stmt::DoWhile { body, cond } => self.compile_do_while(body, cond),
            Stmt::For {
                init,
                cond,
                incr,
                body,
            } => self.compile_for(init.as_deref(), cond.as_ref(), incr.as_ref(), body),
            Stmt::Switch {
                expr, cases, span, ..
            } => self.compile_switch(expr, cases, span),
            Stmt::Return(e) => {
                let span = Span::new("<return>", 1, 1);
                if let Some(e) = e {
                    self.compile_expr(e, false)?;
                    self.emit(Op::Return, e.span());
                } else {
                    self.emit(Op::Nil, span.clone());
                    self.emit(Op::Return, span);
                }
                Ok(())
            }
            Stmt::Break => {
                let span = Span::new("<break>", 1, 1);
                let Some(loop_ctx) = self.loops.last_mut() else {
                    return Err(Error::msg("`break` outside loop/switch"));
                };
                let at = self.chunk.len();
                self.chunk.emit(Op::Jump(0xFFFF), span);
                loop_ctx.break_jumps.push(at);
                Ok(())
            }
            Stmt::Goto(name) => {
                let span = Span::new("<goto>", 1, 1);
                if let Some(&ip) = self.labels.get(name) {
                    self.emit(Op::Jump(ip as u16), span);
                } else {
                    let at = self.chunk.len();
                    self.emit(Op::Jump(0xFFFF), span.clone());
                    self.pending_gotos.push((name.clone(), at, span));
                }
                Ok(())
            }
            Stmt::Label(name) => {
                self.labels.insert(name.clone(), self.chunk.len());
                Ok(())
            }
            Stmt::Try { body, catch_b } => self.compile_try(body, catch_b),
            Stmt::Throw(e) => self.compile_throw(e.as_ref()),
            Stmt::Function(f) => self.compile_nested_fn(f),
            Stmt::Assert { expr, span } => self.compile_assert(expr, span),
        }
    }

    fn compile_var_decl(&mut self, decl: &VarDecl) -> Result<()> {
        for v in &decl.vars {
            let span = Span::new("<var>", 1, 1);
            let mut ty = v.ty.clone();
            if let Some(len) = &v.array_len {
                let (n, at) = match len {
                    Expr::Int(n, at) => (*n, at),
                    _ => {
                        return Err(Error::msg(format!(
                            "array size for `{}` must be a constant",
                            v.name
                        )));
                    }
                };
                let elem = match &ty {
                    Ty::Array(e, _) => e.as_ref().clone(),
                    other => other.clone(),
                };
                ty = Ty::Array(Box::new(elem), Some(n));
                if layout::ty_size(&ty, &self.layouts) > 1 << 30 {
                    return Err(Error::at(at.clone(), format!("`{}` dizisi çok büyük", v.name)));
                }
            }

            if self.scope_depth == 0 {
                self.add_global(v.name.clone(), ty.clone());
                if let Some(init) = &v.init {
                    self.compile_expr(init, false)?;
                    self.emit(Op::Truncate(TypeTag::from_ty(&ty)), span.clone());
                    let i = self.chunk.add_const(Value::Str(v.name.clone().into()));
                    self.emit(Op::SetGlobal(i), span.clone());
                    self.emit(Op::Pop, span);
                }
            } else {
                if self
                    .locals
                    .iter()
                    .any(|l| l.name == v.name && l.depth == self.scope_depth)
                {
                    return Err(Error::msg(format!("duplicate local `{}`", v.name)));
                }
                let slot = self.add_local(v.name.clone(), ty.clone());
                if let Some(init) = &v.init {
                    self.compile_expr(init, false)?;
                    self.emit(Op::Truncate(TypeTag::from_ty(&ty)), span.clone());
                    self.emit(Op::SetLocal(slot), span.clone());
                    self.emit(Op::Pop, span);
                }
            }
        }
        Ok(())
    }

    fn compile_assert(&mut self, expr: &Expr, span: &Span) -> Result<()> {
        if let Some(v) = const_i64(expr) {
            if v == 0 {
                return Err(Error::at(span.clone(), "#assert failed"));
            }
            return Ok(());
        }
        self.compile_expr(expr, false)?;
        let ok = self.chunk.len();
        self.emit(Op::JumpIfTrue(0xFFFF), span.clone());
        self.emit(Op::Pop, span.clone());
        self.compile_throw(Some(&Expr::Int(b'A' as i64, span.clone())))?;
        self.chunk.patch_jump(ok, self.chunk.len());
        self.emit(Op::Pop, span.clone());
        Ok(())
    }

    fn compile_ternary(
        &mut self,
        cond: &Expr,
        then_e: &Expr,
        else_e: &Expr,
        span: &Span,
    ) -> Result<()> {
        self.compile_expr(cond, false)?;
        let else_j = self.chunk.len();
        self.emit(Op::JumpIfFalse(0xFFFF), span.clone());
        self.emit(Op::Pop, span.clone());
        self.compile_expr(then_e, false)?;
        let end_j = self.chunk.len();
        self.emit(Op::Jump(0xFFFF), span.clone());
        self.chunk.patch_jump(else_j, self.chunk.len());
        self.emit(Op::Pop, span.clone());
        self.compile_expr(else_e, false)?;
        self.chunk.patch_jump(end_j, self.chunk.len());
        Ok(())
    }

    fn compile_if(&mut self, cond: &Expr, then_b: &Stmt, else_b: Option<&Stmt>) -> Result<()> {
        self.compile_expr(cond, false)?;
        let then_jump = self.chunk.len();
        self.emit(Op::JumpIfFalse(0xFFFF), cond.span());
        self.emit(Op::Pop, cond.span());
        self.compile_stmt(then_b)?;
        let else_jump = self.chunk.len();
        self.emit(Op::Jump(0xFFFF), cond.span());
        self.chunk.patch_jump(then_jump, self.chunk.len());
        self.emit(Op::Pop, cond.span());
        if let Some(e) = else_b {
            self.compile_stmt(e)?;
        }
        self.chunk.patch_jump(else_jump, self.chunk.len());
        Ok(())
    }

    fn compile_while(&mut self, cond: &Expr, body: &Stmt) -> Result<()> {
        let start = self.chunk.len();
        self.loops.push(LoopCtx {
            break_jumps: Vec::new(),
        });
        self.compile_expr(cond, false)?;
        let exit = self.chunk.len();
        self.emit(Op::JumpIfFalse(0xFFFF), cond.span());
        self.emit(Op::Pop, cond.span());
        self.compile_stmt(body)?;
        self.emit(Op::Jump(start as u16), cond.span());
        self.chunk.patch_jump(exit, self.chunk.len());
        self.emit(Op::Pop, cond.span());
        self.patch_breaks();
        Ok(())
    }

    fn compile_do_while(&mut self, body: &Stmt, cond: &Expr) -> Result<()> {
        let start = self.chunk.len();
        self.loops.push(LoopCtx {
            break_jumps: Vec::new(),
        });
        self.compile_stmt(body)?;
        self.compile_expr(cond, false)?;
        let exit = self.chunk.len();
        self.emit(Op::JumpIfFalse(0xFFFF), cond.span());
        self.emit(Op::Pop, cond.span());
        self.emit(Op::Jump(start as u16), cond.span());
        self.chunk.patch_jump(exit, self.chunk.len());
        self.emit(Op::Pop, cond.span());
        self.patch_breaks();
        Ok(())
    }

    fn compile_for(
        &mut self,
        init: Option<&Stmt>,
        cond: Option<&Expr>,
        incr: Option<&Expr>,
        body: &Stmt,
    ) -> Result<()> {
        let span = Span::new("<for>", 1, 1);
        self.begin_scope();
        self.loops.push(LoopCtx {
            break_jumps: Vec::new(),
        });
        if let Some(i) = init {
            self.compile_stmt(i)?;
        }
        let start = self.chunk.len();
        let mut exit = None;
        if let Some(c) = cond {
            self.compile_expr(c, false)?;
            exit = Some(self.chunk.len());
            self.emit(Op::JumpIfFalse(0xFFFF), c.span());
            self.emit(Op::Pop, c.span());
        }
        self.compile_stmt(body)?;
        if let Some(i) = incr {
            self.compile_expr(i, false)?;
            self.emit(Op::Pop, i.span());
        }
        self.emit(Op::Jump(start as u16), span.clone());
        if let Some(e) = exit {
            self.chunk.patch_jump(e, self.chunk.len());
            self.emit(Op::Pop, span.clone());
        }
        self.patch_breaks();
        self.end_scope(&span);
        Ok(())
    }

    fn patch_breaks(&mut self) {
        let ctx = self.loops.pop().unwrap();
        let target = self.chunk.len();
        for at in ctx.break_jumps {
            self.chunk.patch_jump(at, target);
        }
    }

    fn compile_try(&mut self, body: &Stmt, catch_b: &Stmt) -> Result<()> {
        let span = Span::new("<try>", 1, 1);
        let push_at = self.chunk.len();
        self.emit(Op::TryPush(0xFFFF), span.clone());
        self.compile_stmt(body)?;
        self.emit(Op::TryPop, span.clone());
        let skip_catch = self.chunk.len();
        self.emit(Op::Jump(0xFFFF), span.clone());
        let catch_ip = self.chunk.len();
        self.chunk.patch_jump(push_at, catch_ip);
        self.emit(Op::True, span.clone());
        self.emit(Op::SetCatchExcept, span.clone());
        self.emit(Op::Pop, span.clone());
        self.compile_stmt(catch_b)?;
        self.emit(Op::GetCatchExcept, span.clone());
        let swallowed = self.chunk.len();
        self.emit(Op::JumpIfTrue(0xFFFF), span.clone());
        self.emit(Op::Pop, span.clone());
        self.emit(Op::GetExcept, span.clone());
        self.emit(Op::Throw, span.clone());
        self.chunk.patch_jump(swallowed, self.chunk.len());
        self.emit(Op::Pop, span.clone());
        self.chunk.patch_jump(skip_catch, self.chunk.len());
        Ok(())
    }

    fn compile_throw(&mut self, e: Option<&Expr>) -> Result<()> {
        let span = Span::new("<throw>", 1, 1);
        if let Some(e) = e {
            self.compile_expr(e, false)?;
            self.emit(Op::Throw, e.span());
        } else {
            self.emit_const(Value::I64(0), span.clone());
            self.emit(Op::Throw, span);
        }
        Ok(())
    }

    fn compile_switch(&mut self, expr: &Expr, cases: &[SwitchArm], span: &Span) -> Result<()> {
        self.loops.push(LoopCtx {
            break_jumps: Vec::new(),
        });
        self.compile_expr(expr, false)?;
        self.compile_switch_arms(cases, span, &mut 0)?;
        self.patch_breaks();
        self.emit(Op::Pop, span.clone()); // switch expr
        Ok(())
    }

    fn compile_switch_arms(
        &mut self,
        cases: &[SwitchArm],
        span: &Span,
        next_case: &mut i64,
    ) -> Result<()> {
        #[derive(Clone)]
        struct CaseRec {
            lo: Option<i64>,
            hi: Option<i64>,
            is_default: bool,
            body: Vec<Stmt>,
            group: Option<usize>,
        }
        struct GroupRec {
            prologue: Vec<Stmt>,
            epilogue: Vec<Stmt>,
            ids: Vec<usize>,
        }

        let mut recs: Vec<CaseRec> = Vec::new();
        let mut groups: Vec<GroupRec> = Vec::new();

        fn case_bounds(
            from: &Option<Expr>,
            to: &Option<Expr>,
            next_case: &mut i64,
        ) -> (Option<i64>, Option<i64>) {
            let lo = match from {
                None => {
                    let v = *next_case;
                    *next_case += 1;
                    Some(v)
                }
                Some(Expr::Int(n, _)) => {
                    *next_case = *n + 1;
                    Some(*n)
                }
                Some(_) => None,
            };
            let hi = match to {
                Some(Expr::Int(n, _)) => {
                    *next_case = *n + 1;
                    Some(*n)
                }
                Some(_) => None,
                None => lo,
            };
            (lo, hi)
        }

        fn walk(
            arms: &[SwitchArm],
            next_case: &mut i64,
            recs: &mut Vec<CaseRec>,
            groups: &mut Vec<GroupRec>,
            group: Option<usize>,
        ) {
            for arm in arms {
                match arm {
                    SwitchArm::Case { from, to, body } => {
                        let (lo, hi) = case_bounds(from, to, next_case);
                        recs.push(CaseRec {
                            lo,
                            hi,
                            is_default: false,
                            body: body.clone(),
                            group,
                        });
                        if let Some(g) = group {
                            groups[g].ids.push(recs.len() - 1);
                        }
                    }
                    SwitchArm::Default { body } => {
                        recs.push(CaseRec {
                            lo: None,
                            hi: None,
                            is_default: true,
                            body: body.clone(),
                            group,
                        });
                        if let Some(g) = group {
                            groups[g].ids.push(recs.len() - 1);
                        }
                    }
                    SwitchArm::Start {
                        prologue,
                        arms,
                        epilogue,
                    } => {
                        let g = groups.len();
                        groups.push(GroupRec {
                            prologue: prologue.clone(),
                            epilogue: epilogue.clone(),
                            ids: Vec::new(),
                        });
                        walk(arms, next_case, recs, groups, Some(g));
                    }
                }
            }
        }
        walk(cases, next_case, &mut recs, &mut groups, None);

        let mut test_jumps: Vec<(usize, usize)> = Vec::new();
        let mut default_rec: Option<usize> = None;
        for (i, rec) in recs.iter().enumerate() {
            if rec.is_default {
                default_rec = Some(i);
                continue;
            }
            match (rec.lo, rec.hi) {
                (Some(lo), Some(hi)) if lo == hi => {
                    self.emit(Op::Dup, span.clone());
                    self.emit_const(Value::I64(lo), span.clone());
                    let at = self.chunk.len();
                    self.emit(Op::JumpIfEq(0xFFFF), span.clone());
                    test_jumps.push((at, i));
                }
                (Some(lo), Some(hi)) => {
                    self.emit(Op::Dup, span.clone());
                    self.emit_const(Value::I64(lo), span.clone());
                    self.emit_const(Value::I64(hi), span.clone());
                    let at = self.chunk.len();
                    self.emit(Op::JumpIfRange(0xFFFF), span.clone());
                    test_jumps.push((at, i));
                }
                _ => {
                    return Err(Error::at(
                        span.clone(),
                        "switch cases must be integer constants",
                    ));
                }
            }
        }

        let after_tests = self.chunk.len();
        self.emit(Op::Jump(0xFFFF), span.clone());

        let mut target_ips = vec![0usize; recs.len()];
        let mut entry_to_body: Vec<(usize, usize)> = Vec::new();
        for g in &groups {
            for &id in &g.ids {
                target_ips[id] = self.chunk.len();
                for s in &g.prologue {
                    self.compile_stmt(s)?;
                }
                let at = self.chunk.len();
                self.emit(Op::Jump(0xFFFF), span.clone());
                entry_to_body.push((at, id));
            }
        }

        let mut body_ips = vec![0usize; recs.len()];
        let mut compiled_group = vec![false; groups.len()];
        let mut after_group_jumps = Vec::new();
        for i in 0..recs.len() {
            if let Some(g) = recs[i].group {
                if compiled_group[g] {
                    continue;
                }
                compiled_group[g] = true;
                self.loops.push(LoopCtx {
                    break_jumps: Vec::new(),
                });
                for &id in &groups[g].ids {
                    body_ips[id] = self.chunk.len();
                    for s in &recs[id].body {
                        self.compile_stmt(s)?;
                    }
                }
                self.patch_breaks();
                for s in &groups[g].epilogue {
                    self.compile_stmt(s)?;
                }
                let at = self.chunk.len();
                self.emit(Op::Jump(0xFFFF), span.clone());
                after_group_jumps.push(at);
            } else {
                body_ips[i] = self.chunk.len();
                target_ips[i] = body_ips[i];
                for s in &recs[i].body {
                    self.compile_stmt(s)?;
                }
            }
        }

        let end_ip = self.chunk.len();
        for at in after_group_jumps {
            self.chunk.patch_jump(at, end_ip);
        }
        for (at, id) in entry_to_body {
            self.chunk.patch_jump(at, body_ips[id]);
        }
        for (at, i) in test_jumps {
            self.chunk.patch_jump(at, target_ips[i]);
        }
        if let Some(di) = default_rec {
            self.chunk.patch_jump(after_tests, target_ips[di]);
        } else {
            self.chunk.patch_jump(after_tests, end_ip);
        }
        Ok(())
    }

    fn compile_expr(&mut self, expr: &Expr, as_callee: bool) -> Result<()> {
        match expr {
            Expr::Int(n, s) => {
                self.emit_const(Value::I64(*n), s.clone());
                Ok(())
            }
            Expr::Float(n, s) => {
                self.emit_const(Value::F64(*n), s.clone());
                Ok(())
            }
            Expr::Str(st, s) => {
                self.emit_const(Value::Str(st.clone().into()), s.clone());
                Ok(())
            }
            Expr::Char(n, s) => {
                self.emit_const(Value::I64(*n), s.clone());
                Ok(())
            }
            Expr::Bool(b, s) => {
                self.emit(if *b { Op::True } else { Op::False }, s.clone());
                Ok(())
            }
            Expr::Ident(name, s) => self.compile_ident(name, s, as_callee),
            Expr::Unary { op, expr, span } => self.compile_unary(*op, expr, span),
            Expr::Binary {
                op,
                left,
                right,
                span,
            } => self.compile_binary(*op, left, right, span),
            Expr::CmpChain {
                operands,
                ops,
                span,
            } => self.compile_cmp_chain(operands, ops, span),
            Expr::Assign {
                op,
                target,
                value,
                span,
            } => self.compile_assign(*op, target, value, span),
            Expr::Call { callee, args, span } => self.compile_call(callee, args, span),
            Expr::Index { base, index, span } => {
                self.compile_index_addr(base, index, span)?;
                let ty = self.known_ty(expr);
                self.mark_ptr_target(ty.as_ref(), span);
                self.emit_load(ty.as_ref(), span);
                Ok(())
            }
            Expr::Field { base, name, span } => {
                if let Some(reg) = fs_special(base, name) {
                    self.emit(
                        match reg {
                            FsReg::Except => Op::GetExcept,
                            FsReg::CatchExcept => Op::GetCatchExcept,
                        },
                        span.clone(),
                    );
                    return Ok(());
                }
                if let Some(mangled) = self.lookup_method(base, name) {
                    return self.compile_method_call(base, &mangled, &[], span);
                }
                let ty = self.compile_field_addr(base, name, span)?;
                let overlay_only =
                    layout::overlay(name).is_some() && self.class_member_ty(base, name).is_none();
                if overlay_only || ty.is_aggregate() {
                    Ok(())
                } else {
                    self.emit_load(Some(&ty), span);
                    Ok(())
                }
            }
            Expr::SizeofType(ty, span) => {
                self.emit_const(
                    Value::I64(layout::ty_size(ty, &self.layouts) as i64),
                    span.clone(),
                );
                Ok(())
            }
            Expr::SizeofExpr(e, span) => {
                let ty = self.expr_ty(e);
                self.emit_const(
                    Value::I64(layout::ty_size(&ty, &self.layouts) as i64),
                    span.clone(),
                );
                Ok(())
            }
            Expr::Offset {
                class,
                member,
                span,
            } => {
                let Some(layout) = self.layouts.get(class) else {
                    return Err(Error::at(span.clone(), format!("unknown class `{class}`")));
                };
                let Some(f) = layout::find_field(layout, member) else {
                    return Err(Error::at(
                        span.clone(),
                        format!("no member `{member}` on `{class}`"),
                    ));
                };
                self.emit_const(Value::I64(f.offset as i64), span.clone());
                Ok(())
            }
            Expr::Cast { expr, span, .. } => self.compile_expr(expr, false).map(|_| {
                let _ = span;
            }),
            Expr::LastClass(span) => {
                let name = self.last_class.clone().unwrap_or_default();
                self.emit_const(Value::Str(name.into()), span.clone());
                Ok(())
            }
            Expr::Ternary {
                cond,
                then_e,
                else_e,
                span,
            } => self.compile_ternary(cond, then_e, else_e, span),
        }
    }

    fn compile_ident(&mut self, name: &str, span: &Span, as_callee: bool) -> Result<()> {
        match name {
            "TRUE" | "ON" | "true" => {
                self.emit(Op::True, span.clone());
                return Ok(());
            }
            "FALSE" | "OFF" | "false" => {
                self.emit(Op::False, span.clone());
                return Ok(());
            }
            "NULL" | "null" => {
                self.emit(Op::Nil, span.clone());
                return Ok(());
            }
            _ => {}
        }
        if let Some(slot) = self.resolve_local(name) {
            self.emit(Op::GetLocal(slot), span.clone());
            return Ok(());
        }
        if let Some((depth, slot, _)) = self.resolve_upvalue(name) {
            self.emit(Op::GetUpvalue { depth, slot }, span.clone());
            return Ok(());
        }
        if self.this_field_ty(name).is_some() {
            return self.compile_this_field(name, span, true);
        }
        match name {
            "except_ch" => {
                self.emit(Op::GetExcept, span.clone());
                return Ok(());
            }
            "catch_except" => {
                self.emit(Op::GetCatchExcept, span.clone());
                return Ok(());
            }
            _ => {}
        }
        if !as_callee && (self.functions.contains_key(name) || self.natives.contains_key(name)) {
            return self.compile_call_named(name, &[], span);
        }
        let i = self.chunk.add_const(Value::Str(name.to_string().into()));
        self.emit(Op::GetGlobal(i), span.clone());
        Ok(())
    }

    fn compile_unary(&mut self, op: UnOp, expr: &Expr, span: &Span) -> Result<()> {
        match op {
            UnOp::Neg => {
                self.compile_expr(expr, false)?;
                self.emit(Op::Neg, span.clone());
            }
            UnOp::Not => {
                self.compile_expr(expr, false)?;
                self.emit(Op::Not, span.clone());
            }
            UnOp::BitNot => {
                self.compile_expr(expr, false)?;
                self.emit(Op::BitNot, span.clone());
            }
            UnOp::Deref => {
                self.compile_expr(expr, false)?;
                let ty = self.known_ty(expr).and_then(|t| t.pointee().cloned());
                self.mark_ptr_target(ty.as_ref(), span);
                self.emit_load(ty.as_ref(), span);
            }
            UnOp::Addr => {
                if let Expr::Ident(name, _) = expr
                    && (self.functions.contains_key(name) || self.natives.contains_key(name))
                {
                    let i = self.chunk.add_const(Value::Str(name.clone().into()));
                    self.emit(Op::AddrFun(i), span.clone());
                    return Ok(());
                }
                // The address of a pointer steps over whole pointers, not over
                // what they point to.
                if let Ty::Ptr(_) = self.compile_lvalue(expr)? {
                    self.emit(
                        Op::SetWidth {
                            width: 8,
                            signed: false,
                            packed: false,
                        },
                        span.clone(),
                    );
                }
            }
            UnOp::PreInc | UnOp::PreDec => {
                let delta: i64 = if op == UnOp::PreInc { 1 } else { -1 };
                self.compile_delta_assign(expr, delta, false, span)?;
            }
            UnOp::PostInc | UnOp::PostDec => {
                let delta: i64 = if op == UnOp::PostInc { 1 } else { -1 };
                self.compile_delta_assign(expr, delta, true, span)?;
            }
        }
        Ok(())
    }

    fn compile_delta_assign(
        &mut self,
        target: &Expr,
        delta: i64,
        postfix: bool,
        span: &Span,
    ) -> Result<()> {
        match target {
            Expr::Ident(name, _) => {
                if let Some(slot) = self.resolve_local(name) {
                    self.emit(Op::GetLocal(slot), span.clone());
                    if postfix {
                        self.emit(Op::Dup, span.clone());
                    }
                    self.emit_const(Value::I64(delta), span.clone());
                    self.emit(Op::Add, span.clone());
                    if let Some(ty) = self.local_ty(slot) {
                        self.emit(Op::Truncate(TypeTag::from_ty(ty)), span.clone());
                    }
                    self.emit(Op::SetLocal(slot), span.clone());
                    if postfix {
                        self.emit(Op::Pop, span.clone());
                    }
                    return Ok(());
                }
                if let Some((depth, slot, ty)) = self.resolve_upvalue(name) {
                    self.emit(Op::GetUpvalue { depth, slot }, span.clone());
                    if postfix {
                        self.emit(Op::Dup, span.clone());
                    }
                    self.emit_const(Value::I64(delta), span.clone());
                    self.emit(Op::Add, span.clone());
                    self.emit(Op::Truncate(TypeTag::from_ty(&ty)), span.clone());
                    self.emit(Op::SetUpvalue { depth, slot }, span.clone());
                    if postfix {
                        self.emit(Op::Pop, span.clone());
                    }
                    return Ok(());
                }
                let i = self.chunk.add_const(Value::Str(name.clone().into()));
                self.emit(Op::GetGlobal(i), span.clone());
                if postfix {
                    self.emit(Op::Dup, span.clone());
                }
                self.emit_const(Value::I64(delta), span.clone());
                self.emit(Op::Add, span.clone());
                self.emit(Op::SetGlobal(i), span.clone());
                if postfix {
                    self.emit(Op::Pop, span.clone());
                }
                Ok(())
            }
            Expr::Index { .. }
            | Expr::Field { .. }
            | Expr::Unary {
                op: UnOp::Deref, ..
            } => {
                self.compile_lvalue(target)?;
                let ty = self.known_ty(target);
                self.emit(Op::Dup, span.clone());
                self.emit_load(ty.as_ref(), span);
                if postfix {
                    self.emit(Op::Swap, span.clone());
                    self.emit(Op::Dup, span.clone());
                    self.emit_load(ty.as_ref(), span);
                    self.emit_const(Value::I64(delta), span.clone());
                    self.emit(Op::Add, span.clone());
                    self.emit_store(ty.as_ref(), span);
                    self.emit(Op::Pop, span.clone());
                } else {
                    self.emit_const(Value::I64(delta), span.clone());
                    self.emit(Op::Add, span.clone());
                    self.emit_store(ty.as_ref(), span);
                }
                Ok(())
            }
            _ => Err(Error::at(span.clone(), "invalid increment target")),
        }
    }

    fn compile_binary(&mut self, op: BinOp, left: &Expr, right: &Expr, span: &Span) -> Result<()> {
        match op {
            BinOp::And => {
                self.compile_expr(left, false)?;
                let jump = self.chunk.len();
                self.emit(Op::JumpIfFalse(0xFFFF), span.clone());
                self.emit(Op::Pop, span.clone());
                self.compile_expr(right, false)?;
                self.chunk.patch_jump(jump, self.chunk.len());
                return Ok(());
            }
            BinOp::Or => {
                self.compile_expr(left, false)?;
                let jump = self.chunk.len();
                self.emit(Op::JumpIfTrue(0xFFFF), span.clone());
                self.emit(Op::Pop, span.clone());
                self.compile_expr(right, false)?;
                self.chunk.patch_jump(jump, self.chunk.len());
                return Ok(());
            }
            BinOp::Xor => {
                self.compile_expr(left, false)?;
                self.compile_expr(right, false)?;
                self.emit(Op::LogXor, span.clone());
                return Ok(());
            }
            _ => {}
        }
        self.compile_expr(left, false)?;
        self.compile_expr(right, false)?;
        let cop = match op {
            BinOp::Add => Op::Add,
            BinOp::Sub => Op::Sub,
            BinOp::Mul => Op::Mul,
            BinOp::Div => Op::Div,
            BinOp::Mod => Op::Mod,
            BinOp::Pow => Op::Pow,
            BinOp::Eq => Op::Eq,
            BinOp::Ne => Op::Ne,
            BinOp::Lt => Op::Lt,
            BinOp::Le => Op::Le,
            BinOp::Gt => Op::Gt,
            BinOp::Ge => Op::Ge,
            BinOp::BitAnd => Op::BitAnd,
            BinOp::BitOr => Op::BitOr,
            BinOp::BitXor => Op::BitXor,
            BinOp::Shl => Op::Shl,
            BinOp::Shr => Op::Shr,
            BinOp::And | BinOp::Or | BinOp::Xor => unreachable!(),
        };
        self.emit(cop, span.clone());
        Ok(())
    }

    fn compile_cmp_chain(&mut self, operands: &[Expr], ops: &[BinOp], span: &Span) -> Result<()> {
        // a < b < c  =>  (a < b) && (b < c)  with re-eval of middle
        let mut acc: Option<Expr> = None;
        for (i, op) in ops.iter().enumerate() {
            let cmp = Expr::Binary {
                op: *op,
                left: Box::new(operands[i].clone()),
                right: Box::new(operands[i + 1].clone()),
                span: span.clone(),
            };
            acc = Some(match acc {
                None => cmp,
                Some(left) => Expr::Binary {
                    op: BinOp::And,
                    left: Box::new(left),
                    right: Box::new(cmp),
                    span: span.clone(),
                },
            });
        }
        self.compile_expr(&acc.unwrap(), false)
    }

    fn compile_assign(
        &mut self,
        op: AssignOp,
        target: &Expr,
        value: &Expr,
        span: &Span,
    ) -> Result<()> {
        let rhs = if op == AssignOp::Assign {
            value.clone()
        } else {
            let bop = match op {
                AssignOp::Add => BinOp::Add,
                AssignOp::Sub => BinOp::Sub,
                AssignOp::Mul => BinOp::Mul,
                AssignOp::Div => BinOp::Div,
                AssignOp::Mod => BinOp::Mod,
                AssignOp::BitAnd => BinOp::BitAnd,
                AssignOp::BitOr => BinOp::BitOr,
                AssignOp::BitXor => BinOp::BitXor,
                AssignOp::Shl => BinOp::Shl,
                AssignOp::Shr => BinOp::Shr,
                AssignOp::Assign => unreachable!(),
            };
            Expr::Binary {
                op: bop,
                left: Box::new(target.clone()),
                right: Box::new(value.clone()),
                span: span.clone(),
            }
        };

        match target {
            Expr::Ident(name, _) => {
                self.compile_expr(&rhs, false)?;
                if let Some(slot) = self.resolve_local(name) {
                    if let Some(ty) = self.local_ty(slot).cloned() {
                        self.emit(Op::Truncate(TypeTag::from_ty(&ty)), span.clone());
                    }
                    self.emit(Op::SetLocal(slot), span.clone());
                } else if let Some((depth, slot, ty)) = self.resolve_upvalue(name) {
                    self.emit(Op::Truncate(TypeTag::from_ty(&ty)), span.clone());
                    self.emit(Op::SetUpvalue { depth, slot }, span.clone());
                } else if name == "except_ch" {
                    self.emit(Op::SetExcept, span.clone());
                } else if name == "catch_except" {
                    self.emit(Op::SetCatchExcept, span.clone());
                } else {
                    if let Some(ty) = self.global_types.get(name).cloned() {
                        self.emit(Op::Truncate(TypeTag::from_ty(&ty)), span.clone());
                    }
                    let i = self.chunk.add_const(Value::Str(name.clone().into()));
                    self.emit(Op::SetGlobal(i), span.clone());
                }
                Ok(())
            }
            Expr::Field { base, name, .. } if fs_special(base, name).is_some() => {
                self.compile_expr(&rhs, false)?;
                match fs_special(base, name).unwrap() {
                    FsReg::Except => self.emit(Op::SetExcept, span.clone()),
                    FsReg::CatchExcept => self.emit(Op::SetCatchExcept, span.clone()),
                }
                Ok(())
            }
            Expr::Index { .. }
            | Expr::Field { .. }
            | Expr::Unary {
                op: UnOp::Deref, ..
            } => {
                self.compile_lvalue(target)?;
                self.compile_expr(&rhs, false)?;
                self.emit_store(self.known_ty(target).as_ref(), span);
                Ok(())
            }
            _ => Err(Error::at(span.clone(), "invalid assignment target")),
        }
    }

    fn compile_call(&mut self, callee: &Expr, args: &[Option<Expr>], span: &Span) -> Result<()> {
        if let Expr::Field { base, name, .. } = callee
            && let Some(mangled) = self.lookup_method(base, name)
        {
            return self.compile_method_call(base, &mangled, args, span);
        }
        if let Expr::Ident(name, _) = callee {
            let through_ptr = self.resolve_local(name).is_some()
                || (self.global_slots.contains_key(name) && !self.functions.contains_key(name));
            if through_ptr {
                self.compile_ident(name, span, true)?;
                let mut n = 0u8;
                for e in args.iter().flatten() {
                    self.compile_expr(e, false)?;
                    n += 1;
                }
                self.emit(Op::Call(n), span.clone());
                return Ok(());
            }
            return self.compile_call_named(name, args, span);
        }
        self.compile_expr(callee, true)?;
        let mut n = 0u8;
        for e in args.iter().flatten() {
            self.compile_expr(e, false)?;
            n += 1;
        }
        self.emit(Op::Call(n), span.clone());
        Ok(())
    }

    fn compile_call_named(&mut self, name: &str, args: &[Option<Expr>], span: &Span) -> Result<()> {
        let info = self
            .functions
            .get(name)
            .or_else(|| self.natives.get(name))
            .cloned();

        if self.functions.contains_key(name)
            && !self.natives.contains_key(name)
            && !self.defined_fns.contains(name)
        {
            return Err(Error::at(
                span.clone(),
                format!("function `{name}` declared but not defined"),
            ));
        }

        if let Some(info) = info {
            let mut passed: Vec<Option<&Expr>> = args.iter().map(|a| a.as_ref()).collect();
            while passed.len() < info.arity as usize {
                passed.push(None);
            }
            for i in 0..info.arity as usize {
                if let Some(Some(e)) = passed.get(i) {
                    self.compile_expr(e, false)?;
                    self.last_class = Some(ty_lastclass_name(&self.expr_ty(e)));
                } else if let Some(Some(d)) = info.defaults.get(i) {
                    self.compile_expr(d, false)?;
                    if !matches!(d, Expr::LastClass(_)) {
                        self.last_class = Some(ty_lastclass_name(&self.expr_ty(d)));
                    }
                } else if passed.get(i).and_then(|x| *x).is_none()
                    && info.defaults.get(i).and_then(|d| d.as_ref()).is_none()
                {
                    // missing required
                    if i < args.len() && args[i].is_none() {
                        return Err(Error::at(
                            span.clone(),
                            format!("missing argument {i} in call to {name}"),
                        ));
                    }
                    if i >= args.len() {
                        return Err(Error::at(
                            span.clone(),
                            format!("too few arguments in call to {name}"),
                        ));
                    }
                    self.emit(Op::Nil, span.clone());
                } else {
                    self.emit(Op::Nil, span.clone());
                }
            }
            let mut extra = 0u8;
            if info.variadic {
                for e in passed.iter().skip(info.arity as usize).flatten() {
                    self.compile_expr(e, false)?;
                    extra += 1;
                }
            } else if passed.len() > info.arity as usize {
                // extra provided without variadic — still pass them if user wrote them
                for e in passed.iter().skip(info.arity as usize).flatten() {
                    self.compile_expr(e, false)?;
                    extra += 1;
                }
            }
            let argc = info.arity.saturating_add(extra);
            let i = self.chunk.add_const(Value::Str(name.to_string().into()));
            self.emit(Op::CallName { name: i, argc }, span.clone());
            Ok(())
        } else {
            // unknown: compile args then CallName (runtime lookup)
            let mut n = 0u8;
            for e in args.iter().flatten() {
                self.compile_expr(e, false)?;
                n += 1;
            }
            let i = self.chunk.add_const(Value::Str(name.to_string().into()));
            self.emit(Op::CallName { name: i, argc: n }, span.clone());
            Ok(())
        }
    }

    fn lookup_method(&self, base: &Expr, name: &str) -> Option<String> {
        let class = class_name_of(&self.expr_ty(base))?;
        self.class_methods.get(&class)?.get(name).cloned()
    }

    fn compile_method_call(
        &mut self,
        base: &Expr,
        mangled: &str,
        args: &[Option<Expr>],
        span: &Span,
    ) -> Result<()> {
        match self.expr_ty(base) {
            Ty::Ptr(_) => self.compile_expr(base, false)?,
            _ => {
                self.compile_lvalue(base)?;
            }
        }
        self.last_class = class_name_of(&self.expr_ty(base));
        let info = self.functions.get(mangled).cloned();
        if let Some(info) = info {
            let user_arity = info.arity.saturating_sub(1) as usize;
            let mut passed: Vec<Option<&Expr>> = args.iter().map(|a| a.as_ref()).collect();
            while passed.len() < user_arity {
                passed.push(None);
            }
            for i in 0..user_arity {
                let di = i + 1;
                if let Some(Some(e)) = passed.get(i) {
                    self.compile_expr(e, false)?;
                    self.last_class = Some(ty_lastclass_name(&self.expr_ty(e)));
                } else if let Some(Some(d)) = info.defaults.get(di) {
                    self.compile_expr(d, false)?;
                    if !matches!(d, Expr::LastClass(_)) {
                        self.last_class = Some(ty_lastclass_name(&self.expr_ty(d)));
                    }
                } else if i >= args.len() {
                    return Err(Error::at(
                        span.clone(),
                        format!("too few arguments in call to {mangled}"),
                    ));
                } else {
                    self.emit(Op::Nil, span.clone());
                }
            }
            let mut extra = 0u8;
            for e in passed.iter().skip(user_arity).flatten() {
                self.compile_expr(e, false)?;
                extra += 1;
            }
            let argc = info.arity.saturating_add(extra);
            let i = self.chunk.add_const(Value::Str(mangled.to_string().into()));
            self.emit(Op::CallName { name: i, argc }, span.clone());
            Ok(())
        } else {
            let mut n = 1u8;
            for e in args.iter().flatten() {
                self.compile_expr(e, false)?;
                n += 1;
            }
            let i = self.chunk.add_const(Value::Str(mangled.to_string().into()));
            self.emit(Op::CallName { name: i, argc: n }, span.clone());
            Ok(())
        }
    }

    fn patch_gotos(&mut self) -> Result<()> {
        for (name, at, span) in std::mem::take(&mut self.pending_gotos) {
            let Some(&ip) = self.labels.get(&name) else {
                return Err(Error::at(span, format!("unknown label `{name}`")));
            };
            self.chunk.patch_jump(at, ip);
        }
        Ok(())
    }

    fn compile_lvalue(&mut self, expr: &Expr) -> Result<Ty> {
        let span = expr.span();
        match expr {
            Expr::Ident(name, _) => self.compile_addr_named(name, &span),
            Expr::Unary {
                op: UnOp::Deref,
                expr,
                ..
            } => {
                self.compile_expr(expr, false)?;
                let ty = self.expr_ty(expr).pointee().cloned().unwrap_or(Ty::I64);
                self.mark_ptr_target(Some(&ty), &span);
                Ok(ty)
            }
            Expr::Index { base, index, span } => {
                self.compile_index_addr(base, index, span)?;
                let ty = self.expr_ty(expr);
                self.mark_ptr_target(Some(&ty), span);
                Ok(ty)
            }
            Expr::Field { base, name, span } => self.compile_field_addr(base, name, span),
            _ => Err(Error::at(span, "cannot take address of this expression")),
        }
    }

    fn compile_addr_named(&mut self, name: &str, span: &Span) -> Result<Ty> {
        if let Some(slot) = self.resolve_local(name) {
            self.emit(Op::AddrLocal(slot), span.clone());
            return Ok(self.local_ty(slot).cloned().unwrap_or(Ty::I64));
        }
        if let Some((depth, slot, ty)) = self.resolve_upvalue(name) {
            self.emit(Op::AddrUpvalue { depth, slot }, span.clone());
            return Ok(ty);
        }
        if let Some(ty) = self.this_field_ty(name) {
            let class = self.this_class.clone().unwrap();
            self.compile_this_ptr(span)?;
            self.apply_field(&Ty::Class(class), name, span)?;
            return Ok(ty);
        }
        if self.global_slots.contains_key(name) {
            let i = self.chunk.add_const(Value::Str(name.to_string().into()));
            self.emit(Op::AddrGlobal(i), span.clone());
            return Ok(self.global_types.get(name).cloned().unwrap_or(Ty::I64));
        }
        Err(Error::at(span.clone(), format!("undefined `{name}`")))
    }

    fn compile_index_addr(&mut self, base: &Expr, index: &Expr, span: &Span) -> Result<()> {
        let bty = self.expr_ty(base);
        match bty {
            Ty::Array(_, Some(_)) | Ty::Class(_) => {
                self.compile_lvalue(base)?;
            }
            _ => {
                self.compile_expr(base, false)?;
            }
        }
        self.compile_expr(index, false)?;
        self.emit(Op::PtrIdx, span.clone());
        Ok(())
    }

    fn compile_field_addr(&mut self, base: &Expr, name: &str, span: &Span) -> Result<Ty> {
        let bty = self.expr_ty(base);
        match &bty {
            Ty::Ptr(inner) => {
                self.compile_expr(base, false)?;
                self.apply_field(inner, name, span)
            }
            _ => {
                self.compile_lvalue(base)?;
                self.apply_field(&bty, name, span)
            }
        }
    }

    fn apply_field(&mut self, base_ty: &Ty, name: &str, span: &Span) -> Result<Ty> {
        let class = match base_ty {
            Ty::Class(n) => Some(n.clone()),
            Ty::Ptr(inner) => match inner.as_ref() {
                Ty::Class(n) => Some(n.clone()),
                _ => None,
            },
            _ => None,
        };
        if let Some(class) = class {
            match self.layouts.get(&class) {
                None => {
                    return Err(Error::at(span.clone(), format!("unknown class `{class}`")));
                }
                Some(layout) => {
                    if let Some(f) = layout::find_field(layout, name) {
                        let fty = f.ty.clone();
                        let off = f.offset as u16;
                        let (width, signed, packed) = match &fty {
                            Ty::Ptr(inner) | Ty::Array(inner, None) => (
                                layout::ty_stride(&fty, &self.layouts).clamp(1, 255) as u8,
                                layout::ty_signed(inner),
                                true,
                            ),
                            Ty::Array(elem, Some(_)) => (
                                layout::ty_size(elem, &self.layouts).clamp(1, 255) as u8,
                                layout::ty_signed(elem),
                                false,
                            ),
                            _ => (f.size.min(255) as u8, f.signed, false),
                        };
                        self.emit(Op::PtrOff(off), span.clone());
                        self.emit(
                            Op::SetWidth {
                                width: width.max(1),
                                signed,
                                packed,
                            },
                            span.clone(),
                        );
                        return Ok(fty);
                    }
                }
            }
        }
        if let Some(ov) = layout::overlay(name) {
            self.emit(
                Op::SetWidth {
                    width: ov.width,
                    signed: ov.signed,
                    packed: false,
                },
                span.clone(),
            );
            return Ok(Ty::Ptr(Box::new(ov.ty())));
        }
        Err(Error::at(
            span.clone(),
            format!("no field `{name}` on {base_ty}"),
        ))
    }

    /// The address on the stack holds a pointer: loads and stores through it
    /// must keep the type of what that pointer points to.
    fn mark_ptr_target(&mut self, ty: Option<&Ty>, span: &Span) {
        if let Some(ty @ Ty::Ptr(inner)) = ty {
            let op = Op::SetWidth {
                width: layout::ty_stride(ty, &self.layouts).clamp(1, 255) as u8,
                signed: layout::ty_signed(inner),
                packed: true,
            };
            self.emit(op, span.clone());
        }
    }

    fn emit_load(&mut self, ty: Option<&Ty>, span: &Span) {
        self.emit(Op::Load, span.clone());
        if ty == Some(&Ty::F64) {
            self.emit(Op::AsF64, span.clone());
        }
    }

    /// Store through a pointer, converting to the target's type like a plain
    /// variable does. Without a known scalar type the value goes in as it is.
    fn emit_store(&mut self, ty: Option<&Ty>, span: &Span) {
        let tag = ty.map_or(TypeTag::None, TypeTag::from_ty);
        if tag != TypeTag::None {
            self.emit(Op::Truncate(tag), span.clone());
        }
        self.emit(Op::Store, span.clone());
    }

    /// Type of an lvalue-like expression, or `None` where `expr_ty` would only
    /// be guessing `I64`.
    fn known_ty(&self, expr: &Expr) -> Option<Ty> {
        match expr {
            Expr::Ident(name, _) => {
                if let Some(slot) = self.resolve_local(name) {
                    return self.local_ty(slot).cloned();
                }
                self.resolve_upvalue(name)
                    .map(|(_, _, ty)| ty)
                    .or_else(|| self.this_field_ty(name))
                    .or_else(|| self.global_types.get(name).cloned())
            }
            Expr::Unary {
                op: UnOp::Addr,
                expr,
                ..
            } => Some(Ty::Ptr(Box::new(self.known_ty(expr)?))),
            Expr::Unary {
                op: UnOp::Deref,
                expr,
                ..
            } => self.known_ty(expr)?.pointee().cloned(),
            Expr::Unary {
                op: UnOp::PreInc | UnOp::PreDec | UnOp::PostInc | UnOp::PostDec,
                expr,
                ..
            } => self.known_ty(expr),
            Expr::Index { base, .. } => self.known_ty(base)?.pointee().cloned(),
            Expr::Field { base, name, .. } => self
                .class_member_ty(base, name)
                .or_else(|| layout::overlay(name).map(|ov| Ty::Ptr(Box::new(ov.ty())))),
            Expr::Binary {
                op: BinOp::Add | BinOp::Sub,
                left,
                right,
                ..
            } => [left, right]
                .into_iter()
                .filter_map(|e| self.known_ty(e))
                .find(|t| t.pointee().is_some()),
            _ => None,
        }
    }

    fn expr_ty(&self, expr: &Expr) -> Ty {
        match expr {
            Expr::Int(_, _) | Expr::Char(_, _) => Ty::I64,
            Expr::Float(_, _) => Ty::F64,
            Expr::Bool(_, _) => Ty::Bool,
            Expr::Str(_, _) => Ty::Ptr(Box::new(Ty::U8)),
            Expr::Ident(name, _) => {
                if let Some(slot) = self.resolve_local(name) {
                    return self.local_ty(slot).cloned().unwrap_or(Ty::I64);
                }
                if let Some((_, _, ty)) = self.resolve_upvalue(name) {
                    return ty;
                }
                if let Some(ty) = self.this_field_ty(name) {
                    return ty;
                }
                self.global_types.get(name).cloned().unwrap_or(Ty::I64)
            }
            Expr::Unary {
                op: UnOp::Addr,
                expr,
                ..
            } => Ty::Ptr(Box::new(self.expr_ty(expr))),
            Expr::Unary {
                op: UnOp::Deref,
                expr,
                ..
            } => self.expr_ty(expr).pointee().cloned().unwrap_or(Ty::I64),
            Expr::Index { base, .. } => self
                .expr_ty(base)
                .pointee()
                .cloned()
                .or_else(|| match self.expr_ty(base) {
                    Ty::Ptr(t) => Some(*t),
                    Ty::Array(t, _) => Some(*t),
                    _ => None,
                })
                .unwrap_or(Ty::I64),
            Expr::Field { base, name, .. } => {
                let bty = match self.expr_ty(base) {
                    Ty::Ptr(t) => *t,
                    other => other,
                };
                if let Ty::Class(n) = &bty
                    && let Some(l) = self.layouts.get(n)
                    && let Some(f) = layout::find_field(l, name)
                {
                    return f.ty.clone();
                }
                if let Some(ov) = layout::overlay(name) {
                    return Ty::Ptr(Box::new(ov.ty()));
                }
                Ty::I64
            }
            Expr::Assign { value, .. } => self.expr_ty(value),
            Expr::Cast { ty, .. } => ty.clone(),
            Expr::Ternary { then_e, else_e, .. } => {
                let t = self.expr_ty(then_e);
                if matches!(t, Ty::F64) {
                    t
                } else {
                    self.expr_ty(else_e)
                }
            }
            _ => Ty::I64,
        }
    }

    fn class_member_ty(&self, base: &Expr, name: &str) -> Option<Ty> {
        let bty = match self.expr_ty(base) {
            Ty::Ptr(t) => *t,
            other => other,
        };
        let Ty::Class(n) = bty else {
            return None;
        };
        layout::find_field(self.layouts.get(&n)?, name).map(|f| f.ty.clone())
    }

    fn this_field_ty(&self, name: &str) -> Option<Ty> {
        let class = self.this_class.as_ref()?;
        layout::find_field(self.layouts.get(class)?, name).map(|f| f.ty.clone())
    }

    fn compile_this_ptr(&mut self, span: &Span) -> Result<()> {
        if let Some(slot) = self.resolve_local("this") {
            self.emit(Op::GetLocal(slot), span.clone());
            return Ok(());
        }
        if let Some((depth, slot, _)) = self.resolve_upvalue("this") {
            self.emit(Op::GetUpvalue { depth, slot }, span.clone());
            return Ok(());
        }
        Err(Error::at(span.clone(), "undefined `this`"))
    }

    fn compile_this_field(&mut self, name: &str, span: &Span, load: bool) -> Result<()> {
        let class = self
            .this_class
            .clone()
            .ok_or_else(|| Error::at(span.clone(), format!("no field `{name}`")))?;
        self.compile_this_ptr(span)?;
        let ty = self.apply_field(&Ty::Class(class), name, span)?;
        if load && !ty.is_aggregate() {
            self.emit_load(Some(&ty), span);
        }
        Ok(())
    }
}

fn global_var_ty(v: &VarItem) -> Ty {
    if let Some(Expr::Int(n, _)) = &v.array_len {
        let elem = match &v.ty {
            Ty::Array(e, _) => e.as_ref().clone(),
            other => other.clone(),
        };
        Ty::Array(Box::new(elem), Some(*n))
    } else {
        v.ty.clone()
    }
}

fn ty_lastclass_name(ty: &Ty) -> String {
    match ty {
        Ty::Class(n) => n.clone(),
        Ty::Ptr(inner) | Ty::Array(inner, _) => ty_lastclass_name(inner),
        other => other.to_string(),
    }
}

enum FsReg {
    Except,
    CatchExcept,
}

fn fs_special(base: &Expr, name: &str) -> Option<FsReg> {
    let Expr::Ident(b, _) = base else {
        return None;
    };
    if b != "Fs" {
        return None;
    }
    match name {
        "except_ch" => Some(FsReg::Except),
        "catch_except" => Some(FsReg::CatchExcept),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn compile_function(
    f: &FnDecl,
    functions: &HashMap<String, FnInfo>,
    natives: &HashMap<String, FnInfo>,
    defined_fns: &HashSet<String>,
    layouts: &HashMap<String, Layout>,
    global_slots: &HashMap<String, SlotInfo>,
    global_types: &HashMap<String, Ty>,
    parent_slots: Vec<ParentSlot>,
    enclosing: Option<String>,
    class_methods: HashMap<String, HashMap<String, String>>,
    this_class: Option<String>,
) -> Result<(Rc<Function>, HashMap<String, Rc<Function>>)> {
    let Some(body) = &f.body else {
        return Err(Error::at(f.span.clone(), "function has no body"));
    };
    let mut c = Compiler::new_fn();
    c.functions = functions.clone();
    c.natives = natives.clone();
    c.defined_fns = defined_fns.clone();
    c.layouts = layouts.clone();
    c.global_slots = global_slots.clone();
    c.global_types = global_types.clone();
    c.fn_name = f.name.clone();
    c.parent_slots = parent_slots;
    c.class_methods = class_methods;
    c.this_class = this_class;
    c.scope_depth = 1;
    for p in &f.params {
        c.add_local(p.name.clone(), p.ty.clone());
    }
    if f.variadic {
        c.add_local("argc".into(), Ty::I64);
        c.add_local("argv".into(), Ty::Ptr(Box::new(Ty::I64)));
    }
    for s in body {
        c.compile_stmt(s)?;
    }
    c.chunk.emit(Op::Nil, f.span.clone());
    c.chunk.emit(Op::Return, f.span.clone());
    c.patch_gotos()?;
    let fun = Rc::new(Function {
        name: f.name.clone(),
        arity: f.params.len() as u8,
        variadic: f.variadic,
        chunk: c.chunk,
        frame_size: c.frame_size,
        slots: c.slots,
        local_names: c.local_names,
        enclosing,
    });
    Ok((fun, c.compiled_fns))
}

pub fn native_sigs() -> Vec<(&'static str, u8, bool)> {
    let mut v = vec![
        ("Print", 1, true),
        ("PutChars", 1, false),
        ("PutS", 1, false),
        ("ToI64", 1, false),
        ("ToF64", 1, false),
        ("ToBool", 1, false),
        ("MAlloc", 1, false),
        ("CAlloc", 1, false),
        ("Free", 1, false),
        ("MSize", 1, false),
        ("StrLen", 1, false),
        ("StrCmp", 2, false),
        ("StrCpy", 2, false),
        ("StrNew", 1, false),
        ("Abs", 1, false),
        ("Sqrt", 1, false),
        ("Sin", 1, false),
        ("Cos", 1, false),
        ("Tan", 1, false),
        ("Floor", 1, false),
        ("Ceil", 1, false),
        ("Round", 1, false),
        ("Rand", 0, false),
        ("Seed", 1, false),
        ("Sleep", 1, false),
        ("Exit", 1, false),
        ("MemSet", 3, false),
        ("MemCpy", 3, false),
        ("SysOpen", 2, false),
        ("SysClose", 1, false),
        ("SysRead", 3, false),
        ("SysWrite", 3, false),
        ("FileRead", 1, false),
        ("FileWrite", 3, false),
        ("FileExists", 1, false),
        ("Now", 0, false),
        ("GetEnv", 1, false),
        ("StrPrint", 1, true),
        ("StreamPrint", 1, true),
        ("GetChar", 0, false),
        ("GetS", 0, false),
        ("Dir", 1, true),
        ("IsDir", 1, false),
        ("MkDir", 1, false),
        ("Del", 1, false),
        ("Copy", 2, false),
        ("Move", 2, false),
        ("RmDir", 1, false),
        ("FileSize", 1, false),
    ];
    v.extend(crate::host::all().iter().map(|h| (h.name, h.arity, false)));
    v
}

fn class_name_of(ty: &Ty) -> Option<String> {
    match ty {
        Ty::Class(n) => Some(n.clone()),
        Ty::Ptr(inner) => match inner.as_ref() {
            Ty::Class(n) => Some(n.clone()),
            _ => None,
        },
        _ => None,
    }
}

fn const_i64(expr: &Expr) -> Option<i64> {
    match expr {
        Expr::Int(n, _) | Expr::Char(n, _) => Some(*n),
        Expr::Bool(b, _) => Some(i64::from(*b)),
        Expr::Unary {
            op: UnOp::Not,
            expr,
            ..
        } => Some(i64::from(const_i64(expr)? == 0)),
        Expr::Unary {
            op: UnOp::Neg,
            expr,
            ..
        } => Some(-const_i64(expr)?),
        Expr::Binary {
            op, left, right, ..
        } => {
            let a = const_i64(left)?;
            let b = const_i64(right)?;
            Some(match op {
                BinOp::Add => a.wrapping_add(b),
                BinOp::Sub => a.wrapping_sub(b),
                BinOp::Mul => a.wrapping_mul(b),
                BinOp::Div if b != 0 => a / b,
                BinOp::Mod if b != 0 => a % b,
                BinOp::Eq => i64::from(a == b),
                BinOp::Ne => i64::from(a != b),
                BinOp::Lt => i64::from(a < b),
                BinOp::Le => i64::from(a <= b),
                BinOp::Gt => i64::from(a > b),
                BinOp::Ge => i64::from(a >= b),
                BinOp::And => i64::from(a != 0 && b != 0),
                BinOp::Or => i64::from(a != 0 || b != 0),
                BinOp::BitAnd => a & b,
                BinOp::BitOr => a | b,
                BinOp::BitXor => a ^ b,
                BinOp::Shl => a.wrapping_shl(b as u32),
                BinOp::Shr => a.wrapping_shr(b as u32),
                _ => return None,
            })
        }
        Expr::Ternary {
            cond,
            then_e,
            else_e,
            ..
        } => {
            if const_i64(cond)? != 0 {
                const_i64(then_e)
            } else {
                const_i64(else_e)
            }
        }
        _ => None,
    }
}
