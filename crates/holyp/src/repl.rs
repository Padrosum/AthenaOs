#[allow(unused_imports)]
use std::prelude::*;
use crate::ast::{Item, Program, Stmt};
use crate::error::{Error, Result};
use crate::vm::Vm;
use crate::{compile_program, parse_source};
use std::rc::Rc;

pub struct ReplSession {
    sticky: Vec<Item>,
    vm: Vm,
    capture: bool,
}

pub struct EvalOut {
    pub stdout: String,
    pub ans: String,
}

impl ReplSession {
    pub fn new_stdout() -> Self {
        let mut vm = Vm::new_stdout();
        vm.globals.insert("ans".into(), crate::value::Value::Nil);
        Self {
            sticky: Vec::new(),
            vm,
            capture: false,
        }
    }

    pub fn new_capture() -> Self {
        let mut vm = Vm::new_capture();
        vm.globals.insert("ans".into(), crate::value::Value::Nil);
        Self {
            sticky: Vec::new(),
            vm,
            capture: true,
        }
    }

    pub fn eval(&mut self, src: &str) -> Result<EvalOut> {
        let src = src.trim();
        if src.is_empty() {
            return Ok(EvalOut {
                stdout: String::new(),
                ans: String::new(),
            });
        }
        let program = parse_repl(src)?;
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
                    let inc = parse_source(&inc.src, &inc.key)?;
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

        let mut items = self.sticky.clone();
        items.extend(new_sticky.iter().cloned());
        items.extend(to_run);
        let compiled = compile_program(&Program { items }).map_err(|e| e.with_source(src))?;
        self.vm.reload_compiled(&compiled, true);
        let _ = self.vm.set_script_args(&[]);
        self.vm.captured.clear();
        if !compiled.exe_stdout.is_empty() {
            self.vm.write_str(&compiled.exe_stdout);
        }
        let result = self
            .vm
            .run_function(Rc::clone(&compiled.script))
            .map_err(|e| e.with_source(src))?;
        self.vm.globals.insert("ans".into(), result.clone());
        self.sticky.extend(new_sticky);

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

fn parse_repl(src: &str) -> Result<Program> {
    match parse_source(src, "<repl>") {
        Ok(p) => Ok(p),
        Err(e) => {
            let trimmed = src.trim_end();
            if trimmed.ends_with(';') || trimmed.ends_with('}') {
                return Err(e.with_source(src));
            }
            parse_source(&format!("{src};"), "<repl>").map_err(|e2| e2.with_source(src))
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
