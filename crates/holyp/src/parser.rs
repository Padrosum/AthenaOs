#[allow(unused_imports)]
use std::prelude::*;
use crate::ast::*;
use crate::error::{Error, Result, Span};
use crate::token::{Token, TokenKind};
use std::collections::HashSet;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    types: HashSet<String>,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        let mut types = HashSet::new();
        types.insert("I8i".into());
        types.insert("U8i".into());
        types.insert("I16i".into());
        types.insert("U16i".into());
        types.insert("I32i".into());
        types.insert("U32i".into());
        types.insert("I64i".into());
        types.insert("U64i".into());
        Self {
            tokens,
            pos: 0,
            types,
        }
    }

    /// Class names known from earlier sources of the same session.
    pub fn with_types(mut self, names: impl IntoIterator<Item = String>) -> Self {
        self.types.extend(names);
        self
    }

    pub fn parse(mut self) -> Result<Program> {
        let mut items = Vec::new();
        while !self.is_eof() {
            items.push(self.parse_item()?);
        }
        Ok(Program { items })
    }

    fn peek(&self) -> &TokenKind {
        self.tokens
            .get(self.pos)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn peek_n(&self, n: usize) -> &TokenKind {
        self.tokens
            .get(self.pos + n)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn span(&self) -> Span {
        self.tokens
            .get(self.pos)
            .map(|t| t.span.clone())
            .or_else(|| self.tokens.last().map(|t| t.span.clone()))
            .unwrap_or_else(|| Span::new("<input>", 1, 1))
    }

    fn prev_span(&self) -> Span {
        if self.pos == 0 {
            self.span()
        } else {
            self.tokens[self.pos - 1].span.clone()
        }
    }

    fn is_eof(&self) -> bool {
        matches!(self.peek(), TokenKind::Eof)
    }

    fn bump(&mut self) -> Token {
        let tok = self
            .tokens
            .get(self.pos)
            .cloned()
            .unwrap_or_else(|| Token::new(TokenKind::Eof, Span::new("<input>", 1, 1)));
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn eat(&mut self, kind: TokenKind) -> Result<Token> {
        let ok = match &kind {
            TokenKind::Ident(_) => matches!(self.peek(), TokenKind::Ident(_)),
            _ => std::mem::discriminant(self.peek()) == std::mem::discriminant(&kind),
        };
        if ok {
            Ok(self.bump())
        } else {
            Err(Error::at(
                self.span(),
                format!("expected {kind:?}, found {:?}", self.peek()),
            ))
        }
    }

    fn match_k(&mut self, kind: TokenKind) -> bool {
        if std::mem::discriminant(self.peek()) == std::mem::discriminant(&kind) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn expect_semi(&mut self) -> Result<()> {
        self.eat(TokenKind::Semicolon)?;
        Ok(())
    }

    fn parse_item(&mut self) -> Result<Item> {
        match self.peek() {
            TokenKind::Include => {
                let span = self.span();
                self.bump();
                match self.bump().kind {
                    TokenKind::String(path) => {
                        self.match_k(TokenKind::Semicolon);
                        Ok(Item::Include { path, span })
                    }
                    _ => Err(Error::at(span, "#include expects a string path")),
                }
            }
            TokenKind::Define => Err(Error::at(
                self.span(),
                "HolyC has no #define (Terry was not a fan)",
            )),
            TokenKind::Assert => Ok(Item::Stmt(self.parse_assert()?)),
            TokenKind::HelpIndex | TokenKind::HelpFile => {
                self.skip_help();
                Ok(Item::Stmt(Stmt::Empty))
            }
            TokenKind::Exe => {
                let span = self.span();
                self.bump();
                if !self.match_k(TokenKind::LBrace) {
                    return Err(Error::at(
                        span,
                        "#exe expects a `{ ... }` block (TempleOS compile-time hook)",
                    ));
                }
                let mut items = Vec::new();
                while !matches!(self.peek(), TokenKind::RBrace | TokenKind::Eof) {
                    items.push(self.parse_item()?);
                }
                self.eat(TokenKind::RBrace)?;
                self.match_k(TokenKind::Semicolon);
                Ok(Item::Exe { items, span })
            }
            TokenKind::Class | TokenKind::Union => Ok(Item::Class(self.parse_class()?)),
            TokenKind::Public | TokenKind::Extern => {
                self.bump();
                self.parse_item()
            }
            k if self.is_type_start(k)
                && matches!(self.peek_n(1), TokenKind::Class | TokenKind::Union) =>
            {
                self.bump();
                Ok(Item::Class(self.parse_class()?))
            }
            k if self.is_type_start(k) => self.parse_decl_item(),
            _ => Ok(Item::Stmt(self.parse_stmt()?)),
        }
    }

    fn is_type_start(&self, k: &TokenKind) -> bool {
        if k.is_type_kw() {
            return true;
        }
        if let TokenKind::Ident(s) = k {
            return self.types.contains(s);
        }
        false
    }

    fn parse_class(&mut self) -> Result<ClassDecl> {
        let span = self.span();
        let is_union = matches!(self.peek(), TokenKind::Union);
        self.bump(); // class/union
        let name = match self.bump().kind {
            TokenKind::Ident(s) => s,
            other => {
                return Err(Error::at(
                    span.clone(),
                    format!("expected class name, found {other:?}"),
                ));
            }
        };
        self.types.insert(name.clone());
        self.eat(TokenKind::LBrace)?;
        let mut fields = Vec::new();
        let mut methods = Vec::new();
        while !matches!(self.peek(), TokenKind::RBrace | TokenKind::Eof) {
            while matches!(self.peek(), TokenKind::Public | TokenKind::Extern) {
                self.bump();
            }
            let ty = self.parse_type()?;
            let fname = self.expect_ident()?;
            if self.match_k(TokenKind::LParen) {
                let name_span = self.prev_span();
                let (mut params, variadic) = self.parse_params()?;
                self.eat(TokenKind::RParen)?;
                params.insert(
                    0,
                    Param {
                        ty: Ty::Ptr(Box::new(Ty::Class(name.clone()))),
                        name: "this".into(),
                        default: None,
                    },
                );
                let body = if self.match_k(TokenKind::LBrace) {
                    Some(self.parse_block_body()?)
                } else {
                    self.expect_semi()?;
                    None
                };
                methods.push(FnDecl {
                    name: format!("{name}.{fname}"),
                    ret: ty,
                    params,
                    variadic,
                    body,
                    span: name_span,
                });
                continue;
            }
            let mut fty = ty.clone();
            if self.match_k(TokenKind::LBracket) {
                let n = match self.peek() {
                    TokenKind::Int(n) => {
                        let n = *n;
                        self.bump();
                        Some(n)
                    }
                    _ => None,
                };
                self.eat(TokenKind::RBracket)?;
                fty = Ty::Array(Box::new(fty), n);
            }
            fields.push(Field {
                ty: fty,
                name: fname,
            });
            while self.match_k(TokenKind::Comma) {
                let mut extra_ty = self.next_declarator_ty(&ty);
                let extra = self.expect_ident()?;
                if self.match_k(TokenKind::LBracket) {
                    let n = match self.peek() {
                        TokenKind::Int(n) => {
                            let n = *n;
                            self.bump();
                            Some(n)
                        }
                        _ => None,
                    };
                    self.eat(TokenKind::RBracket)?;
                    extra_ty = Ty::Array(Box::new(extra_ty), n);
                }
                fields.push(Field {
                    ty: extra_ty,
                    name: extra,
                });
            }
            self.expect_semi()?;
        }
        self.eat(TokenKind::RBrace)?;
        self.match_k(TokenKind::Semicolon);
        Ok(ClassDecl {
            name,
            fields,
            methods,
            is_union,
            span,
        })
    }

    fn parse_decl_item(&mut self) -> Result<Item> {
        let span = self.span();
        let ty = self.parse_type()?;
        let name = self.expect_ident()?;
        if self.match_k(TokenKind::LParen) {
            let (params, variadic) = self.parse_params()?;
            self.eat(TokenKind::RParen)?;
            let body = if self.match_k(TokenKind::LBrace) {
                let stmts = self.parse_block_body()?;
                Some(stmts)
            } else {
                self.expect_semi()?;
                None
            };
            Ok(Item::Function(FnDecl {
                name,
                ret: ty,
                params,
                variadic,
                body,
                span,
            }))
        } else {
            let stmt = self.finish_var_decl(ty, name)?;
            Ok(Item::Stmt(stmt))
        }
    }

    fn parse_params(&mut self) -> Result<(Vec<Param>, bool)> {
        let mut params = Vec::new();
        let mut variadic = false;
        if matches!(self.peek(), TokenKind::RParen) {
            return Ok((params, false));
        }
        if self.match_k(TokenKind::Ellipsis) {
            return Ok((params, true));
        }
        loop {
            if self.match_k(TokenKind::Ellipsis) {
                variadic = true;
                break;
            }
            if !self.is_type_start(self.peek()) {
                return Err(Error::at(self.span(), "expected parameter type"));
            }
            let ty = self.parse_type()?;
            let name = if matches!(self.peek(), TokenKind::Ident(_)) {
                self.expect_ident()?
            } else {
                format!("_{}", params.len())
            };
            let default = if self.match_k(TokenKind::Eq) {
                Some(self.parse_expr()?)
            } else {
                None
            };
            params.push(Param { ty, name, default });
            if self.match_k(TokenKind::Comma) {
                continue;
            }
            break;
        }
        Ok((params, variadic))
    }

    fn parse_type(&mut self) -> Result<Ty> {
        let mut ty = match self.bump().kind {
            TokenKind::U0 | TokenKind::I0 => Ty::U0,
            TokenKind::I8 => Ty::I8,
            TokenKind::U8 | TokenKind::CharKw => Ty::U8,
            TokenKind::I16 => Ty::I16,
            TokenKind::U16 => Ty::U16,
            TokenKind::I32 => Ty::I32,
            TokenKind::U32 => Ty::U32,
            TokenKind::I64 => Ty::I64,
            TokenKind::U64 => Ty::U64,
            TokenKind::F64 => Ty::F64,
            TokenKind::Bool => Ty::Bool,
            TokenKind::Ident(s) => match s.as_str() {
                "I8i" => Ty::I8,
                "U8i" => Ty::U8,
                "I16i" => Ty::I16,
                "U16i" => Ty::U16,
                "I32i" => Ty::I32,
                "U32i" => Ty::U32,
                "I64i" => Ty::I64,
                "U64i" => Ty::U64,
                _ => Ty::Class(s),
            },
            other => {
                return Err(Error::at(
                    self.prev_span(),
                    format!("expected type, found {other:?}"),
                ));
            }
        };
        while self.match_k(TokenKind::Star) {
            ty = Ty::Ptr(Box::new(ty));
        }
        Ok(ty)
    }

    fn expect_ident(&mut self) -> Result<String> {
        match self.bump().kind {
            TokenKind::Ident(s) => Ok(s),
            other => Err(Error::at(
                self.prev_span(),
                format!("expected identifier, found {other:?}"),
            )),
        }
    }

    fn parse_assert(&mut self) -> Result<Stmt> {
        let span = self.span();
        self.bump();
        let expr = self.parse_expr()?;
        self.match_k(TokenKind::Semicolon);
        Ok(Stmt::Assert { expr, span })
    }

    fn skip_help(&mut self) {
        self.bump();
        if matches!(self.peek(), TokenKind::String(_)) {
            self.bump();
        }
        self.match_k(TokenKind::Semicolon);
    }

    fn parse_block_body(&mut self) -> Result<Vec<Stmt>> {
        let mut stmts = Vec::new();
        while !matches!(self.peek(), TokenKind::RBrace | TokenKind::Eof) {
            stmts.push(self.parse_stmt()?);
        }
        self.eat(TokenKind::RBrace)?;
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt> {
        match self.peek() {
            TokenKind::LBrace => {
                self.bump();
                Ok(Stmt::Block(self.parse_block_body()?))
            }
            TokenKind::If => self.parse_if(),
            TokenKind::While => self.parse_while(),
            TokenKind::Do => self.parse_do(),
            TokenKind::For => self.parse_for(),
            TokenKind::Switch => self.parse_switch(),
            TokenKind::Try => self.parse_try(),
            TokenKind::Throw => self.parse_throw(),
            TokenKind::Assert => self.parse_assert(),
            TokenKind::HelpIndex | TokenKind::HelpFile => {
                self.skip_help();
                Ok(Stmt::Empty)
            }
            TokenKind::Return => {
                self.bump();
                let e = if matches!(self.peek(), TokenKind::Semicolon) {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                self.expect_semi()?;
                Ok(Stmt::Return(e))
            }
            TokenKind::Break => {
                self.bump();
                self.expect_semi()?;
                Ok(Stmt::Break)
            }
            TokenKind::Goto => {
                self.bump();
                let name = self.expect_ident()?;
                self.expect_semi()?;
                Ok(Stmt::Goto(name))
            }
            TokenKind::NoWarn => {
                self.bump();
                if matches!(self.peek(), TokenKind::Ident(_)) {
                    self.bump();
                }
                self.match_k(TokenKind::Semicolon);
                Ok(Stmt::Empty)
            }
            TokenKind::Semicolon => {
                self.bump();
                Ok(Stmt::Empty)
            }
            TokenKind::String(_) => self.parse_print_stmt(),
            TokenKind::Char(_) => {
                let e = self.parse_primary()?;
                // `'x';` → PutChars, `'x' + 1` would be expr — if next is `,` or `;` it's PutChars
                if matches!(self.peek(), TokenKind::Semicolon | TokenKind::Comma) {
                    if self.match_k(TokenKind::Comma) {
                        // extra args ignored except first char
                        while !matches!(self.peek(), TokenKind::Semicolon | TokenKind::Eof) {
                            let _ = self.parse_expr()?;
                            self.match_k(TokenKind::Comma);
                        }
                    }
                    self.expect_semi()?;
                    Ok(Stmt::PutChars(e))
                } else {
                    let e = self.parse_expr_from(e)?;
                    self.expect_semi()?;
                    Ok(Stmt::Expr(e))
                }
            }
            TokenKind::Ident(_) if matches!(self.peek_n(1), TokenKind::Colon) => {
                let name = self.expect_ident()?;
                self.bump(); // :
                Ok(Stmt::Label(name))
            }
            k if self.is_type_start(k) => {
                let ty = self.parse_type()?;
                let name = self.expect_ident()?;
                if self.match_k(TokenKind::LParen) {
                    let name_span = self.prev_span();
                    let (params, variadic) = self.parse_params()?;
                    self.eat(TokenKind::RParen)?;
                    if !self.match_k(TokenKind::LBrace) {
                        return Err(Error::at(
                            name_span,
                            format!("nested function `{name}` needs a body"),
                        ));
                    }
                    let body = self.parse_block_body()?;
                    Ok(Stmt::Function(FnDecl {
                        name,
                        ret: ty,
                        params,
                        variadic,
                        body: Some(body),
                        span: name_span,
                    }))
                } else {
                    self.finish_var_decl(ty, name)
                }
            }
            _ => {
                let e = self.parse_expr()?;
                self.expect_semi()?;
                Ok(Stmt::Expr(e))
            }
        }
    }

    /// Type of a declarator after a comma. The stars belong to each name, not to the
    /// shared type: in `U8 *a, *b, c` both `a` and `b` are `U8 *` and `c` is `U8`.
    fn next_declarator_ty(&mut self, first: &Ty) -> Ty {
        let mut ty = first;
        while let Ty::Ptr(inner) = ty {
            ty = inner;
        }
        let mut ty = ty.clone();
        while self.match_k(TokenKind::Star) {
            ty = Ty::Ptr(Box::new(ty));
        }
        ty
    }

    fn finish_var_decl(&mut self, ty: Ty, first_name: String) -> Result<Stmt> {
        let mut vars = Vec::new();
        vars.push(self.parse_var_item(ty.clone(), first_name)?);
        while self.match_k(TokenKind::Comma) {
            let item_ty = self.next_declarator_ty(&ty);
            let name = self.expect_ident()?;
            vars.push(self.parse_var_item(item_ty, name)?);
        }
        self.expect_semi()?;
        Ok(Stmt::Var(VarDecl { vars }))
    }

    fn parse_var_item(&mut self, mut ty: Ty, name: String) -> Result<VarItem> {
        let mut array_len = None;
        if self.match_k(TokenKind::LBracket) {
            if !matches!(self.peek(), TokenKind::RBracket) {
                array_len = Some(self.parse_expr()?);
            }
            self.eat(TokenKind::RBracket)?;
            ty = Ty::Array(Box::new(ty), None);
        }
        let init = if self.match_k(TokenKind::Eq) {
            Some(self.parse_expr()?)
        } else {
            None
        };
        Ok(VarItem {
            ty,
            name,
            array_len,
            init,
        })
    }

    fn parse_print_stmt(&mut self) -> Result<Stmt> {
        let span = self.span();
        let TokenKind::String(s) = self.bump().kind else {
            unreachable!()
        };
        let mut args = Vec::new();
        let fmt = if s.is_empty() {
            // "" fmt, args...
            if matches!(self.peek(), TokenKind::Semicolon) {
                Some(Expr::Str(String::new(), span.clone()))
            } else {
                None // next expr is fmt
            }
        } else {
            Some(Expr::Str(s, span.clone()))
        };

        if fmt.is_none() {
            // first expr is fmt
            if !matches!(self.peek(), TokenKind::Semicolon) {
                args.push(self.parse_expr()?);
            }
        }
        while self.match_k(TokenKind::Comma) {
            args.push(self.parse_expr()?);
        }
        self.expect_semi()?;

        let (fmt, args) = if fmt.is_none() {
            if args.is_empty() {
                (Some(Expr::Str(String::new(), span.clone())), vec![])
            } else {
                let mut a = args;
                let f = a.remove(0);
                (Some(f), a)
            }
        } else {
            (fmt, args)
        };
        Ok(Stmt::Print { fmt, args, span })
    }

    fn parse_if(&mut self) -> Result<Stmt> {
        self.bump();
        self.eat(TokenKind::LParen)?;
        let cond = self.parse_expr()?;
        self.eat(TokenKind::RParen)?;
        let then_b = Box::new(self.parse_stmt()?);
        let else_b = if self.match_k(TokenKind::Else) {
            Some(Box::new(self.parse_stmt()?))
        } else {
            None
        };
        Ok(Stmt::If {
            cond,
            then_b,
            else_b,
        })
    }

    fn parse_while(&mut self) -> Result<Stmt> {
        self.bump();
        self.eat(TokenKind::LParen)?;
        let cond = self.parse_expr()?;
        self.eat(TokenKind::RParen)?;
        let body = Box::new(self.parse_stmt()?);
        Ok(Stmt::While { cond, body })
    }

    fn parse_do(&mut self) -> Result<Stmt> {
        self.bump();
        let body = Box::new(self.parse_stmt()?);
        self.eat(TokenKind::While)?;
        self.eat(TokenKind::LParen)?;
        let cond = self.parse_expr()?;
        self.eat(TokenKind::RParen)?;
        self.expect_semi()?;
        Ok(Stmt::DoWhile { body, cond })
    }

    fn parse_for(&mut self) -> Result<Stmt> {
        self.bump();
        self.eat(TokenKind::LParen)?;
        let init = if self.match_k(TokenKind::Semicolon) {
            None
        } else if self.is_type_start(self.peek()) {
            let ty = self.parse_type()?;
            let name = self.expect_ident()?;
            // finish without requiring extra semi handling: parse var item then semi
            let mut vars = vec![self.parse_var_item(ty.clone(), name)?];
            while self.match_k(TokenKind::Comma) {
                let item_ty = self.next_declarator_ty(&ty);
                let n = self.expect_ident()?;
                vars.push(self.parse_var_item(item_ty, n)?);
            }
            self.expect_semi()?;
            Some(Box::new(Stmt::Var(VarDecl { vars })))
        } else {
            let e = self.parse_expr()?;
            self.expect_semi()?;
            Some(Box::new(Stmt::Expr(e)))
        };
        let cond = if matches!(self.peek(), TokenKind::Semicolon) {
            None
        } else {
            Some(self.parse_expr()?)
        };
        self.expect_semi()?;
        let incr = if matches!(self.peek(), TokenKind::RParen) {
            None
        } else {
            Some(self.parse_expr()?)
        };
        self.eat(TokenKind::RParen)?;
        let body = Box::new(self.parse_stmt()?);
        Ok(Stmt::For {
            init,
            cond,
            incr,
            body,
        })
    }

    fn parse_try(&mut self) -> Result<Stmt> {
        self.bump();
        let body = Box::new(self.parse_stmt()?);
        if !matches!(self.peek(), TokenKind::Catch) {
            return Err(Error::at(self.span(), "expected `catch` after `try`"));
        }
        self.bump();
        let catch_b = Box::new(self.parse_stmt()?);
        Ok(Stmt::Try { body, catch_b })
    }

    fn parse_throw(&mut self) -> Result<Stmt> {
        self.bump();
        let e = if matches!(self.peek(), TokenKind::Semicolon) {
            None
        } else if self.match_k(TokenKind::LParen) {
            let inner = if matches!(self.peek(), TokenKind::RParen) {
                None
            } else {
                Some(self.parse_expr()?)
            };
            self.eat(TokenKind::RParen)?;
            inner
        } else {
            Some(self.parse_expr()?)
        };
        self.expect_semi()?;
        Ok(Stmt::Throw(e))
    }

    fn parse_switch(&mut self) -> Result<Stmt> {
        let span = self.span();
        self.bump();
        let unchecked = self.match_k(TokenKind::LBracket);
        if unchecked {
            let expr = self.parse_expr()?;
            self.eat(TokenKind::RBracket)?;
            let cases = self.parse_switch_body()?;
            Ok(Stmt::Switch {
                expr,
                unchecked: true,
                cases,
                span,
            })
        } else {
            self.eat(TokenKind::LParen)?;
            let expr = self.parse_expr()?;
            self.eat(TokenKind::RParen)?;
            let cases = self.parse_switch_body()?;
            Ok(Stmt::Switch {
                expr,
                unchecked: false,
                cases,
                span,
            })
        }
    }

    fn parse_switch_body(&mut self) -> Result<Vec<SwitchArm>> {
        self.eat(TokenKind::LBrace)?;
        let arms = self.parse_switch_arms()?;
        self.eat(TokenKind::RBrace)?;
        Ok(arms)
    }

    fn parse_switch_arms(&mut self) -> Result<Vec<SwitchArm>> {
        let mut arms = Vec::new();
        while !matches!(
            self.peek(),
            TokenKind::RBrace | TokenKind::Eof | TokenKind::End
        ) {
            match self.peek() {
                TokenKind::Case => arms.push(self.parse_case_arm()?),
                TokenKind::Default => {
                    self.bump();
                    self.eat(TokenKind::Colon)?;
                    let body = self.parse_case_body()?;
                    arms.push(SwitchArm::Default { body });
                }
                TokenKind::Start => {
                    self.bump();
                    self.eat(TokenKind::Colon)?;
                    let prologue = self.parse_case_body()?;
                    let inner = self.parse_switch_arms()?;
                    if !self.match_k(TokenKind::End) {
                        return Err(Error::at(self.span(), "expected end: for start: group"));
                    }
                    self.match_k(TokenKind::Colon);
                    let epilogue = self.parse_case_body()?;
                    arms.push(SwitchArm::Start {
                        prologue,
                        arms: inner,
                        epilogue,
                    });
                }
                TokenKind::End => break,
                _ => {
                    return Err(Error::at(
                        self.span(),
                        format!("expected case/default in switch, found {:?}", self.peek()),
                    ));
                }
            }
        }
        Ok(arms)
    }

    fn parse_case_arm(&mut self) -> Result<SwitchArm> {
        self.bump();
        let (from, to) = if matches!(self.peek(), TokenKind::Colon) {
            (None, None)
        } else {
            let from = self.parse_expr()?;
            if self.match_k(TokenKind::Ellipsis) {
                let to = self.parse_expr()?;
                (Some(from), Some(to))
            } else {
                (Some(from), None)
            }
        };
        self.eat(TokenKind::Colon)?;
        let body = self.parse_case_body()?;
        Ok(SwitchArm::Case { from, to, body })
    }

    fn parse_case_body(&mut self) -> Result<Vec<Stmt>> {
        let mut body = Vec::new();
        while !matches!(
            self.peek(),
            TokenKind::Case
                | TokenKind::Default
                | TokenKind::Start
                | TokenKind::End
                | TokenKind::RBrace
                | TokenKind::Eof
        ) {
            body.push(self.parse_stmt()?);
        }
        Ok(body)
    }

    // ---- expressions (HolyC precedence) ----
    // assignment (right)
    // ||
    // ^^
    // &&
    // == !=
    // chained < > <= >=
    // + -
    // |
    // ^
    // &
    // * / %
    // ` >> <<
    // unary / postfix

    fn parse_expr(&mut self) -> Result<Expr> {
        self.parse_assign()
    }

    fn parse_expr_from(&mut self, left: Expr) -> Result<Expr> {
        // Continue parsing infix after a primary already taken.
        self.parse_assign_left(left)
    }

    fn parse_assign(&mut self) -> Result<Expr> {
        let left = self.parse_ternary()?;
        self.parse_assign_left(left)
    }

    fn parse_ternary(&mut self) -> Result<Expr> {
        let cond = self.parse_or()?;
        if !self.match_k(TokenKind::Question) {
            return Ok(cond);
        }
        let span = self.prev_span();
        let then_e = self.parse_expr()?;
        self.eat(TokenKind::Colon)?;
        let else_e = self.parse_ternary()?;
        Ok(Expr::Ternary {
            cond: Box::new(cond),
            then_e: Box::new(then_e),
            else_e: Box::new(else_e),
            span,
        })
    }

    fn parse_assign_left(&mut self, left: Expr) -> Result<Expr> {
        let op = match self.peek() {
            TokenKind::Eq => AssignOp::Assign,
            TokenKind::PlusEq => AssignOp::Add,
            TokenKind::MinusEq => AssignOp::Sub,
            TokenKind::StarEq => AssignOp::Mul,
            TokenKind::SlashEq => AssignOp::Div,
            TokenKind::PercentEq => AssignOp::Mod,
            TokenKind::AmpEq => AssignOp::BitAnd,
            TokenKind::PipeEq => AssignOp::BitOr,
            TokenKind::CaretEq => AssignOp::BitXor,
            TokenKind::ShlEq => AssignOp::Shl,
            TokenKind::ShrEq => AssignOp::Shr,
            _ => return self.continue_or(left),
        };
        let span = self.span();
        self.bump();
        let value = self.parse_assign()?;
        Ok(Expr::Assign {
            op,
            target: Box::new(left),
            value: Box::new(value),
            span,
        })
    }

    fn continue_or(&mut self, left: Expr) -> Result<Expr> {
        // We already parsed `left` as parse_or result if coming from parse_assign.
        // If called from parse_assign_left after no assign op, left is full or-expr.
        Ok(left)
    }

    fn parse_or(&mut self) -> Result<Expr> {
        let mut left = self.parse_xor()?;
        while self.match_k(TokenKind::PipePipe) {
            let span = self.prev_span();
            let right = self.parse_xor()?;
            left = Expr::Binary {
                op: BinOp::Or,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_xor(&mut self) -> Result<Expr> {
        let mut left = self.parse_and()?;
        while self.match_k(TokenKind::CaretCaret) {
            let span = self.prev_span();
            let right = self.parse_and()?;
            left = Expr::Binary {
                op: BinOp::Xor,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr> {
        let mut left = self.parse_eq()?;
        while self.match_k(TokenKind::AmpAmp) {
            let span = self.prev_span();
            let right = self.parse_eq()?;
            left = Expr::Binary {
                op: BinOp::And,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_eq(&mut self) -> Result<Expr> {
        let mut left = self.parse_rel()?;
        loop {
            let op = match self.peek() {
                TokenKind::EqEq => BinOp::Eq,
                TokenKind::BangEq => BinOp::Ne,
                _ => break,
            };
            let span = self.span();
            self.bump();
            let right = self.parse_rel()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_rel(&mut self) -> Result<Expr> {
        let first = self.parse_add()?;
        let Some(op0) = self.rel_op() else {
            return Ok(first);
        };
        let span = self.span();
        self.bump();
        let second = self.parse_add()?;
        let mut operands = vec![first, second];
        let mut ops = vec![op0];
        while let Some(op) = self.rel_op() {
            self.bump();
            operands.push(self.parse_add()?);
            ops.push(op);
        }
        if ops.len() == 1 {
            Ok(Expr::Binary {
                op: ops[0],
                left: Box::new(operands.remove(0)),
                right: Box::new(operands.remove(0)),
                span,
            })
        } else {
            Ok(Expr::CmpChain {
                operands,
                ops,
                span,
            })
        }
    }

    fn rel_op(&self) -> Option<BinOp> {
        match self.peek() {
            TokenKind::Lt => Some(BinOp::Lt),
            TokenKind::Gt => Some(BinOp::Gt),
            TokenKind::Le => Some(BinOp::Le),
            TokenKind::Ge => Some(BinOp::Ge),
            _ => None,
        }
    }

    fn parse_add(&mut self) -> Result<Expr> {
        let mut left = self.parse_bitor()?;
        loop {
            let op = match self.peek() {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            let span = self.span();
            self.bump();
            let right = self.parse_bitor()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_bitor(&mut self) -> Result<Expr> {
        let mut left = self.parse_bitxor()?;
        while self.match_k(TokenKind::Pipe) {
            let span = self.prev_span();
            let right = self.parse_bitxor()?;
            left = Expr::Binary {
                op: BinOp::BitOr,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_bitxor(&mut self) -> Result<Expr> {
        let mut left = self.parse_bitand()?;
        while self.match_k(TokenKind::Caret) {
            let span = self.prev_span();
            let right = self.parse_bitand()?;
            left = Expr::Binary {
                op: BinOp::BitXor,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_bitand(&mut self) -> Result<Expr> {
        let mut left = self.parse_mul()?;
        while self.match_k(TokenKind::Amp) {
            let span = self.prev_span();
            let right = self.parse_mul()?;
            left = Expr::Binary {
                op: BinOp::BitAnd,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> Result<Expr> {
        let mut left = self.parse_shift_pow()?;
        loop {
            let op = match self.peek() {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Mod,
                _ => break,
            };
            let span = self.span();
            self.bump();
            let right = self.parse_shift_pow()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_shift_pow(&mut self) -> Result<Expr> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                TokenKind::Backtick => BinOp::Pow,
                TokenKind::Shl => BinOp::Shl,
                TokenKind::Shr => BinOp::Shr,
                _ => break,
            };
            let span = self.span();
            self.bump();
            let right = self.parse_unary()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr> {
        let span = self.span();
        match self.peek() {
            TokenKind::Minus => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnOp::Neg,
                    expr: Box::new(self.parse_unary()?),
                    span,
                })
            }
            TokenKind::Bang => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnOp::Not,
                    expr: Box::new(self.parse_unary()?),
                    span,
                })
            }
            TokenKind::Tilde => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnOp::BitNot,
                    expr: Box::new(self.parse_unary()?),
                    span,
                })
            }
            TokenKind::Star => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnOp::Deref,
                    expr: Box::new(self.parse_unary()?),
                    span,
                })
            }
            TokenKind::Amp => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnOp::Addr,
                    expr: Box::new(self.parse_unary()?),
                    span,
                })
            }
            TokenKind::PlusPlus => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnOp::PreInc,
                    expr: Box::new(self.parse_unary()?),
                    span,
                })
            }
            TokenKind::MinusMinus => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnOp::PreDec,
                    expr: Box::new(self.parse_unary()?),
                    span,
                })
            }
            TokenKind::Plus => {
                self.bump();
                self.parse_unary()
            }
            TokenKind::Sizeof => {
                self.bump();
                self.eat(TokenKind::LParen)?;
                if self.is_type_start(self.peek()) {
                    let ty = self.parse_type()?;
                    self.eat(TokenKind::RParen)?;
                    Ok(Expr::SizeofType(ty, span))
                } else {
                    let e = self.parse_expr()?;
                    self.eat(TokenKind::RParen)?;
                    Ok(Expr::SizeofExpr(Box::new(e), span))
                }
            }
            TokenKind::Offset => {
                self.bump();
                self.eat(TokenKind::LParen)?;
                let class = match self.bump().kind {
                    TokenKind::Ident(s) => s,
                    other => {
                        return Err(Error::at(
                            span.clone(),
                            format!("expected class name in offset(), found {other:?}"),
                        ));
                    }
                };
                self.eat(TokenKind::Dot)?;
                let member = self.expect_ident()?;
                self.eat(TokenKind::RParen)?;
                Ok(Expr::Offset {
                    class,
                    member,
                    span,
                })
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr> {
        let mut expr = self.parse_primary()?;
        loop {
            let span = self.span();
            match self.peek() {
                TokenKind::LParen => {
                    self.bump();
                    let args = self.parse_arg_list()?;
                    self.eat(TokenKind::RParen)?;
                    expr = Expr::Call {
                        callee: Box::new(expr),
                        args,
                        span,
                    };
                }
                TokenKind::LBracket => {
                    self.bump();
                    let index = self.parse_expr()?;
                    self.eat(TokenKind::RBracket)?;
                    expr = Expr::Index {
                        base: Box::new(expr),
                        index: Box::new(index),
                        span,
                    };
                }
                TokenKind::Dot | TokenKind::Arrow => {
                    self.bump();
                    let name = self.expect_ident()?;
                    expr = Expr::Field {
                        base: Box::new(expr),
                        name,
                        span,
                    };
                }
                TokenKind::PlusPlus => {
                    self.bump();
                    expr = Expr::Unary {
                        op: UnOp::PostInc,
                        expr: Box::new(expr),
                        span,
                    };
                }
                TokenKind::MinusMinus => {
                    self.bump();
                    expr = Expr::Unary {
                        op: UnOp::PostDec,
                        expr: Box::new(expr),
                        span,
                    };
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_arg_list(&mut self) -> Result<Vec<Option<Expr>>> {
        let mut args = Vec::new();
        if matches!(self.peek(), TokenKind::RParen) {
            return Ok(args);
        }
        loop {
            if matches!(self.peek(), TokenKind::Comma) {
                args.push(None);
                self.bump();
                if matches!(self.peek(), TokenKind::RParen) {
                    break;
                }
                continue;
            }
            args.push(Some(self.parse_expr()?));
            if self.match_k(TokenKind::Comma) {
                if matches!(self.peek(), TokenKind::RParen) {
                    break;
                }
                continue;
            }
            break;
        }
        Ok(args)
    }

    fn parse_primary(&mut self) -> Result<Expr> {
        let span = self.span();
        match self.bump().kind {
            TokenKind::Int(n) => Ok(Expr::Int(n, span)),
            TokenKind::Float(n) => Ok(Expr::Float(n, span)),
            TokenKind::String(s) => Ok(Expr::Str(s, span)),
            TokenKind::Char(n) => Ok(Expr::Char(n, span)),
            TokenKind::True => Ok(Expr::Bool(true, span)),
            TokenKind::False => Ok(Expr::Bool(false, span)),
            TokenKind::Ident(s) => Ok(Expr::Ident(s, span)),
            TokenKind::LastClass => Ok(Expr::LastClass(span)),
            TokenKind::LParen => {
                let e = self.parse_expr()?;
                self.eat(TokenKind::RParen)?;
                Ok(e)
            }
            other => Err(Error::at(span, format!("unexpected token {other:?}"))),
        }
    }
}
