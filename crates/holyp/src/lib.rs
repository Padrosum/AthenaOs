//! HolyP'nin (github.com/padrosum/holyp, v1.10.0) çekirdekte çalışan kopyası.
//! Yukarı akıştan farklar için `DEGISIKLIKLER.md` dosyasına bakın.
#![no_std]
#![allow(dead_code)]
extern crate alloc;
extern crate hstd as std;

mod ast;
mod compiler;
mod derinlik;
mod error;
pub mod host;
mod include;
mod layout;
mod lexer;
mod memory;
mod parser;
mod repl;
mod runtime;
mod token;
mod value;
mod vm;
pub mod yardim;

use std::collections::HashSet;
use std::prelude::*;
use std::rc::Rc;

pub use compiler::Compiled;
pub use error::{Error, Result, Span};
pub use repl::{ReplSession, balanced};
pub use value::{Function, Value};
pub use vm::Vm;

use compiler::Compiler;
use lexer::Lexer;
use parser::Parser;
use token::{Token, TokenKind};

/// `Exit` ile bitirilen programın hata iletisi; kabuk bunu yazdırmaz.
pub const EXIT_MSG: &str = "<exit>";

pub fn parse_source(src: &str, file: &str) -> Result<ast::Program> {
    parse_source_with(src, file, Vec::new())
}

/// `types`: oturumun önceki satırlarında tanımlanan sınıflar.
pub(crate) fn parse_source_with(
    src: &str,
    file: &str,
    types: Vec<String>,
) -> Result<ast::Program> {
    let dir = file.rsplit_once('/').map_or("", |(d, _)| d);
    let mut tokens = tokenize(src, file, dir, &mut HashSet::new())?;
    let span = tokens
        .last()
        .map(|t| t.span.clone())
        .unwrap_or_else(|| error::Span::new(file, 1, 1));
    tokens.push(Token::new(TokenKind::Eof, span));
    // Ağaç, bayt kodu ve REPL'in kopyası sözcük başına ölçülen en çok 1 KB tutuyor.
    memory::room_parts(tokens.len() * 1024)?;
    derinlik::check(&tokens).map_err(|e| with_source_of(e, src, file))?;
    Parser::new(tokens)
        .with_types(types)
        .parse()
        .map_err(|e| with_source_of(e, src, file))
}

/// Kaynak satırını yalnız hata bu dosyadaysa ekler; içe alınanlar diskten okunur.
fn with_source_of(e: Error, src: &str, file: &str) -> Error {
    match &e.span {
        Some(s) if s.file == file => e.with_source(src),
        _ => e,
    }
}

fn tokenize(src: &str, file: &str, dir: &str, seen: &mut HashSet<String>) -> Result<Vec<Token>> {
    let tokens = Lexer::new(src, file).tokenize().map_err(|e| e.with_source(src))?;
    let mut out = Vec::new();
    let mut it = tokens.into_iter().peekable();
    while let Some(t) = it.next() {
        match t.kind {
            TokenKind::Eof => {}
            TokenKind::Include => {
                let path = match it.next().map(|t| t.kind) {
                    Some(TokenKind::String(s)) => s,
                    _ => {
                        return Err(Error::at(t.span, "#include expects a string path")
                            .with_source(src));
                    }
                };
                if matches!(it.peek().map(|t| &t.kind), Some(TokenKind::Semicolon)) {
                    it.next();
                }
                let Some(inc) = include::resolve_include(dir, &path) else {
                    return Err(Error::at(t.span, format!("cannot #include \"{path}\""))
                        .with_source(src));
                };
                if seen.insert(inc.key.clone()) {
                    out.extend(tokenize(&inc.src, &inc.key, &inc.dir, seen)?);
                }
            }
            _ => out.push(t),
        }
    }
    Ok(out)
}

pub fn compile_program(program: &ast::Program) -> Result<Compiled> {
    let (expanded, exe_stdout) = expand_exe(program, 0)?;
    let mut compiled = Compiler::compile(&expanded)?;
    compiled.exe_stdout = exe_stdout;
    Ok(compiled)
}

/// `depth`: `#exe`nin ürettiği kaynakta yine `#exe` olabilir.
fn expand_exe(program: &ast::Program, depth: usize) -> Result<(ast::Program, String)> {
    if depth > 8 {
        return Err(Error::msg("#exe çok iç içe"));
    }
    let mut items = Vec::new();
    let mut exe_out = String::new();
    for item in &program.items {
        match item {
            ast::Item::Exe { items: inner, span: _ } => {
                let inner_prog = ast::Program { items: inner.clone() };
                let (inner_exp, inner_out) = expand_exe(&inner_prog, depth + 1)?;
                exe_out.push_str(&inner_out);
                let compiled = Compiler::compile(&inner_exp)?;
                let mut vm = Vm::new_capture();
                vm.exe_mode = true;
                vm.load_compiled(&compiled)?;
                let _ = vm.set_script_args(&[]);
                vm.run_function(Rc::clone(&compiled.script))?;
                exe_out.push_str(&vm.captured);
                if !vm.stream_buf.is_empty() {
                    let injected = parse_source(&vm.stream_buf, "<#exe>")?;
                    let (inj, inj_out) = expand_exe(&injected, depth + 1)?;
                    exe_out.push_str(&inj_out);
                    items.extend(inj.items);
                }
            }
            other => items.push(other.clone()),
        }
    }
    Ok((ast::Program { items }, exe_out))
}

/// Kaynağı çalıştırır ve yazdıklarını döndürür.
pub fn exec_source(src: &str, file: &str, args: &[String], stdin: &[u8]) -> Result<String> {
    let compiled =
        compile_program(&parse_source(src, file)?).map_err(|e| with_source_of(e, src, file))?;
    let mut vm = Vm::new_capture();
    vm.set_stdin_bytes(stdin);
    vm.load_compiled(&compiled)?;
    vm.set_script_args(args)?;
    vm.run_function(Rc::clone(&compiled.script))?;
    Ok(format!("{}{}", compiled.exe_stdout, vm.captured))
}
