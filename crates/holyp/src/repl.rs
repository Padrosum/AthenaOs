#[allow(unused_imports)]
use std::prelude::*;
use crate::ast::{Item, Program, Stmt};
use crate::error::{Error, Result};
use crate::vm::Vm;
use crate::{compile_program, parse_source_with};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub struct ReplSession {
    pub(crate) sticky: Vec<Item>,
    vm: Vm,
    capture: bool,
    /// Son derlemenin tuttuğu bellek; saklanan tanımlar her satırda yeniden derlenir.
    cost: usize,
}

pub struct EvalOut {
    pub stdout: String,
    pub ans: String,
}

impl ReplSession {
    pub fn new_stdout() -> Self {
        let mut vm = Vm::new_stdout();
        vm.globals.insert("ans".into(), crate::value::Value::Nil);
        let _ = vm.set_script_args(&[]);
        Self {
            sticky: Vec::new(),
            vm,
            capture: false,
            cost: 0,
        }
    }

    pub fn new_capture() -> Self {
        let mut vm = Vm::new_capture();
        vm.globals.insert("ans".into(), crate::value::Value::Nil);
        let _ = vm.set_script_args(&[]);
        Self {
            sticky: Vec::new(),
            vm,
            capture: true,
            cost: 0,
        }
    }

    pub fn vm(&self) -> &Vm {
        &self.vm
    }

    pub fn eval(&mut self, src: &str) -> Result<EvalOut> {
        let src = src.trim();
        if src.is_empty() {
            return Ok(EvalOut {
                stdout: String::new(),
                ans: String::new(),
            });
        }
        crate::memory::room_parts(self.cost * 2)?;
        let before = (std::hal::get().mem)().free;
        let program = parse_repl(src, &self.sticky)?;
        let mut to_run = Vec::new();
        let mut new_sticky = Vec::new();
        for item in program.items {
            match item {
                Item::Function(_) | Item::Class(_) => new_sticky.push(item),
                Item::Stmt(Stmt::Var(decl)) => {
                    let run_decl = decl.clone();
                    let mut sticky_decl = decl;
                    for v in &mut sticky_decl.vars {
                        v.init = None;
                    }
                    new_sticky.push(Item::Stmt(Stmt::Var(sticky_decl)));
                    to_run.push(Item::Stmt(Stmt::Var(run_decl)));
                }
                Item::Include { path, span } => {
                    let Some(inc) = crate::include::resolve_include("", &path) else {
                        return Err(Error::at(span, format!("cannot #include \"{path}\"")));
                    };
                    let inc = crate::parse_source(&inc.src, &inc.key)?;
                    for it in inc.items {
                        match it {
                            Item::Function(_) | Item::Class(_) => new_sticky.push(it),
                            Item::Stmt(Stmt::Var(decl)) => {
                                let run_decl = decl.clone();
                                let mut sticky_decl = decl;
                                for v in &mut sticky_decl.vars {
                                    v.init = None;
                                }
                                new_sticky.push(Item::Stmt(Stmt::Var(sticky_decl)));
                                to_run.push(Item::Stmt(Stmt::Var(run_decl)));
                            }
                            other => to_run.push(other),
                        }
                    }
                }
                other => to_run.push(other),
            }
        }

        let expr_only = to_run.len() == 1
            && matches!(to_run.first(), Some(Item::Stmt(Stmt::Expr(_))))
            && new_sticky.is_empty();
        if expr_only && let Item::Stmt(Stmt::Expr(e)) = to_run.pop().unwrap() {
            to_run.push(Item::Stmt(Stmt::Return(Some(e))));
        }

        let sticky = merge_sticky(&self.sticky, new_sticky);
        let mut items = sticky.clone();
        items.extend(to_run);
        let compiled = compile_program(&Program { items }).map_err(|e| e.with_source(src))?;
        self.cost = before.saturating_sub((std::hal::get().mem)().free);
        self.vm.reload_compiled(&compiled, true)?;
        self.vm.captured.clear();
        if !compiled.exe_stdout.is_empty() {
            self.vm.write_str(&compiled.exe_stdout)?;
        }
        let result = self
            .vm
            .run_function(Rc::clone(&compiled.script))
            .map_err(|e| e.with_source(src))?;
        self.vm.globals.insert("ans".into(), result.clone());
        self.sticky = sticky;

        let stdout = if self.capture {
            self.vm.captured.clone()
        } else {
            String::new()
        };
        let ans = if expr_only {
            result.to_string()
        } else {
            String::new()
        };
        Ok(EvalOut { stdout, ans })
    }
}

/// Add new declarations, dropping the ones they replace, so that including a
/// file again and again does not pile up old copies.
fn merge_sticky(old: &[Item], mut new: Vec<Item>) -> Vec<Item> {
    let mut funs = HashSet::new();
    let mut vars = HashSet::new();
    for item in &new {
        match item {
            // A bare prototype does not replace a body.
            Item::Function(f) if f.body.is_some() => {
                funs.insert(f.name.clone());
            }
            Item::Stmt(Stmt::Var(d)) => vars.extend(d.vars.iter().map(|v| v.name.clone())),
            _ => {}
        }
    }
    let mut out = Vec::with_capacity(old.len() + new.len());
    for item in old {
        match item {
            Item::Function(f) if funs.contains(&f.name) => {}
            Item::Stmt(Stmt::Var(d)) if d.vars.iter().any(|v| vars.contains(&v.name)) => {
                let mut d = d.clone();
                d.vars.retain(|v| !vars.contains(&v.name));
                if !d.vars.is_empty() {
                    out.push(Item::Stmt(Stmt::Var(d)));
                }
            }
            _ => out.push(item.clone()),
        }
    }
    // Class layouts are built in order and later classes may embed earlier
    // ones, so an old class stays where it is; an identical new one adds nothing.
    let mut last = HashMap::new();
    for item in old {
        if let Item::Class(c) = item {
            last.insert(c.name.clone(), format!("{c:?}"));
        }
    }
    new.retain(|item| match item {
        Item::Class(c) => {
            let text = format!("{c:?}");
            last.insert(c.name.clone(), text.clone()) != Some(text)
        }
        _ => true,
    });
    out.extend(new);
    out
}

fn parse_repl(src: &str, known: &[Item]) -> Result<Program> {
    let types = || {
        known
            .iter()
            .filter_map(|i| match i {
                Item::Class(c) => Some(c.name.clone()),
                _ => None,
            })
            .collect()
    };
    match parse_source_with(src, "<repl>", types()) {
        Ok(p) => Ok(p),
        Err(e) => {
            let trimmed = src.trim_end();
            if trimmed.ends_with(';') || trimmed.ends_with('}') {
                return Err(e.with_source(src));
            }
            parse_source_with(&format!("{src};"), "<repl>", types())
                .map_err(|e2| e2.with_source(src))
        }
    }
}

pub fn balanced(src: &str) -> bool {
    let mut brace = 0i32;
    let mut paren = 0i32;
    let mut brack = 0i32;
    let mut in_str = false;
    let mut in_char = false;
    let mut chars = src.chars().peekable();
    while let Some(c) = chars.next() {
        if in_str {
            if c == '\\' {
                let _ = chars.next();
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        if in_char {
            if c == '\\' {
                let _ = chars.next();
            } else if c == '\'' {
                in_char = false;
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '\'' => in_char = true,
            '{' => brace += 1,
            '}' => brace -= 1,
            '(' => paren += 1,
            ')' => paren -= 1,
            '[' => brack += 1,
            ']' => brack -= 1,
            _ => {}
        }
    }
    brace <= 0 && paren <= 0 && brack <= 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(r: &mut ReplSession, src: &str) -> String {
        let o = r.eval(src).unwrap();
        o.stdout + if o.ans == "NULL" { "" } else { &o.ans }
    }

    #[test]
    fn repeated_definitions_do_not_pile_up() {
        let mut r = ReplSession::new_capture();
        let src = "class P { I64 x; F64 y; }; I64 n = 1, k; P p; \
                   I64 F(P *q) { return q->x + n; } p.x = 4; Print(\"%d\", F(&p));";
        assert_eq!(run(&mut r, src), "5");
        let size = r.sticky.len();
        for _ in 0..5 {
            assert_eq!(run(&mut r, src), "5");
        }
        assert_eq!(r.sticky.len(), size);
        // One name of a shared declaration is replaced, the other keeps its value.
        run(&mut r, "k = 7;");
        run(&mut r, "F64 n = 2.5;");
        assert_eq!(run(&mut r, "Print(\"%.1f %d\", n, k);"), "2.5 7");
        // Old callers see the new body, and a prototype does not hide it.
        run(&mut r, "I64 G() { return F(&p); }");
        run(&mut r, "I64 F(P *q) { return q->x * 10; }");
        run(&mut r, "I64 F(P *q);");
        assert_eq!(run(&mut r, "G"), "40");
        // A failed line leaves the session as it was.
        assert!(r.eval("I64 F(P *q) { 1 = 2; }").is_err());
        assert_eq!(run(&mut r, "G"), "40");
        // A changed class wins, also inside a class that embeds it.
        run(
            &mut r,
            "class P { I64 a, b, x; }; class W { I64 h; P in; };",
        );
        assert_eq!(
            run(
                &mut r,
                "W w; w.in.x = 3; w.in.a = 1; Print(\"%d %d %d\", w.in.x, w.in.a, sizeof(W));"
            ),
            "3 1 32"
        );
    }
}
