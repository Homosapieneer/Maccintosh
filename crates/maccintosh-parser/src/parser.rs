//! The recursive descent parser.
//!
//! [`Parser`] owns a flat slice of [`Token`]s and a cursor. Every `parse_*`
//! method advances the cursor and returns a typed AST node or a [`ParseError`].
//! Errors are pushed onto an internal list so parsing continues past the first
//! problem whenever a safe recovery point exists.

use maccintosh_ast::{
    expr::{Expr, ExprKind, FieldInit},
    item::{FnParam, Item, ItemKind, StructField},
    lit::Lit,
    op::{BinOp, UnaryOp},
    span::Span,
    stmt::{Stmt, StmtKind, SwitchCase},
    ty::{IntSize, Ty, TyKind},
    Program,
};
use maccintosh_lexer::{Token, TokenKind};

use crate::error::ParseError;

/// The parser struct. Construct with [`Parser::new`], then call [`Parser::parse`].
pub struct Parser {
    tokens:  Vec<Token>,
    /// Index of the *current* (not-yet-consumed) token.
    cursor:  usize,
    errors:  Vec<ParseError>,
}

impl Parser {
    /// Creates a new parser from a complete token stream (including the EOF token).
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, cursor: 0, errors: Vec::new() }
    }

    /// Parses the entire token stream into a [`Program`].
    ///
    /// Returns `(program, errors)`. Even when errors are non-empty the
    /// program may be partially populated and usable for diagnostics.
    pub fn parse(mut self) -> (Program, Vec<ParseError>) {
        let start = self.mark();
        let mut items = Vec::new();

        while !self.at_eof() {
            match self.parse_item() {
                Ok(item)  => items.push(item),
                Err(err)  => {
                    self.errors.push(err);
                    self.recover_to_item_boundary();
                }
            }
        }

        let span = self.span_from(start);
        let program = Program::new(items, span);
        (program, self.errors)
    }

    // -----------------------------------------------------------------------
    // Token stream primitives
    // -----------------------------------------------------------------------

    fn current(&self) -> &Token {
        // The token stream always ends with EOF, so this is always valid.
        &self.tokens[self.cursor.min(self.tokens.len() - 1)]
    }

    fn peek_kind(&self, offset: usize) -> &TokenKind {
        let idx = (self.cursor + offset).min(self.tokens.len() - 1);
        &self.tokens[idx].kind
    }

    fn advance(&mut self) -> &Token {
        let tok = &self.tokens[self.cursor.min(self.tokens.len() - 1)];
        if self.cursor < self.tokens.len() - 1 {
            self.cursor += 1;
        }
        tok
    }

    fn at_eof(&self) -> bool {
        self.current().is_eof()
    }

    /// Returns `true` if the current token matches `kind`.
    fn check(&self, kind: &TokenKind) -> bool {
        std::mem::discriminant(&self.current().kind) == std::mem::discriminant(kind)
            || &self.current().kind == kind
    }

    /// Advances and returns the current token if it matches `kind`.
    fn eat(&mut self, kind: &TokenKind) -> Option<Token> {
        if &self.current().kind == kind {
            Some(self.advance().clone())
        } else {
            None
        }
    }

    /// Advances and returns the current token, or returns an error if it does
    /// not match `kind`.
    fn expect(&mut self, kind: &TokenKind) -> Result<Token, ParseError> {
        if &self.current().kind == kind {
            Ok(self.advance().clone())
        } else {
            Err(ParseError::expected(kind.to_string(), &self.current().kind, self.current().span))
        }
    }

    /// Returns a `(pos, line, col)` mark at the current cursor position.
    fn mark(&self) -> (usize, u32, u32) {
        let s = self.current().span;
        (s.start, s.line, s.col)
    }

    /// Builds a [`Span`] from a previously recorded mark to the *end* of the
    /// last consumed token.
    fn span_from(&self, (start, line, col): (usize, u32, u32)) -> Span {
        // end is the start of the current (not-yet-consumed) token
        let end = self.current().span.start;
        Span::new(start, end.max(start), line, col)
    }

    /// Advances past tokens until we reach a token that can start a new
    /// top-level item (fn, struct, extern, type, global, pub) or EOF.
    fn recover_to_item_boundary(&mut self) {
        loop {
            if self.at_eof() { break; }
            match &self.current().kind {
                TokenKind::Fn
                | TokenKind::Extern
                | TokenKind::Struct
                | TokenKind::Type
                | TokenKind::Global
                | TokenKind::Pub => break,
                _ => { self.advance(); }
            }
        }
    }

    /// Advances past tokens until we hit a semicolon or a statement-starting
    /// keyword, for error recovery inside function bodies.
    fn recover_to_stmt_boundary(&mut self) {
        loop {
            if self.at_eof() { break; }
            match &self.current().kind {
                TokenKind::Semicolon => { self.advance(); break; }
                TokenKind::RBrace
                | TokenKind::If
                | TokenKind::While
                | TokenKind::For
                | TokenKind::Return
                | TokenKind::Let
                | TokenKind::Break
                | TokenKind::Continue => break,
                _ => { self.advance(); }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Top-level items
    // -----------------------------------------------------------------------

    fn parse_item(&mut self) -> Result<Item, ParseError> {
        let mark = self.mark();

        // Optional `pub` visibility modifier
        let is_pub = self.eat(&TokenKind::Pub).is_some();

        match &self.current().kind {
            TokenKind::Fn => self.parse_fn(mark, is_pub, false),
            TokenKind::Extern => self.parse_extern_fn(mark),
            TokenKind::Struct => self.parse_struct(mark, is_pub),
            TokenKind::Type   => self.parse_type_alias(mark, is_pub),
            TokenKind::Global => self.parse_global(mark, is_pub),
            _ => Err(ParseError::ExpectedItem {
                found: self.current().kind.to_string(),
                span:  self.current().span,
            }),
        }
    }

    fn parse_fn(&mut self, mark: (usize, u32, u32), is_pub: bool, variadic: bool) -> Result<Item, ParseError> {
        self.expect(&TokenKind::Fn)?;
        let name = self.expect_ident()?;
        self.expect(&TokenKind::LParen)?;
        let (params, var) = self.parse_param_list()?;
        self.expect(&TokenKind::RParen)?;
        let ret_ty = if self.eat(&TokenKind::Arrow).is_some() {
            self.parse_ty()?
        } else {
            Ty::new(TyKind::Void, Span::synthetic())
        };
        let body = self.parse_block()?;
        Ok(Item::new(
            ItemKind::Fn { name, params, ret_ty, body, variadic: variadic || var, is_pub },
            self.span_from(mark),
        ))
    }

    fn parse_extern_fn(&mut self, mark: (usize, u32, u32)) -> Result<Item, ParseError> {
        self.expect(&TokenKind::Extern)?;
        self.expect(&TokenKind::Fn)?;
        let name = self.expect_ident()?;
        self.expect(&TokenKind::LParen)?;
        let (params, variadic) = self.parse_param_list()?;
        self.expect(&TokenKind::RParen)?;
        let ret_ty = if self.eat(&TokenKind::Arrow).is_some() {
            self.parse_ty()?
        } else {
            Ty::new(TyKind::Void, Span::synthetic())
        };
        self.expect(&TokenKind::Semicolon)?;
        Ok(Item::new(
            ItemKind::ExternFn { name, params, ret_ty, variadic },
            self.span_from(mark),
        ))
    }

    fn parse_struct(&mut self, mark: (usize, u32, u32), is_pub: bool) -> Result<Item, ParseError> {
        self.expect(&TokenKind::Struct)?;
        let name = self.expect_ident()?;
        self.expect(&TokenKind::LBrace)?;
        let mut fields = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.at_eof() {
            let fmark = self.mark();
            let fpub  = self.eat(&TokenKind::Pub).is_some();
            let fname = self.expect_ident()?;
            self.expect(&TokenKind::Colon)?;
            let fty   = self.parse_ty()?;
            let _     = self.eat(&TokenKind::Comma);
            fields.push(StructField::new(fname, fty, fpub, self.span_from(fmark)));
        }
        self.expect(&TokenKind::RBrace)?;
        Ok(Item::new(
            ItemKind::Struct { name, fields, is_pub },
            self.span_from(mark),
        ))
    }

    fn parse_type_alias(&mut self, mark: (usize, u32, u32), is_pub: bool) -> Result<Item, ParseError> {
        self.expect(&TokenKind::Type)?;
        let name = self.expect_ident()?;
        self.expect(&TokenKind::Eq)?;
        let ty = self.parse_ty()?;
        self.expect(&TokenKind::Semicolon)?;
        Ok(Item::new(ItemKind::TypeAlias { name, ty, is_pub }, self.span_from(mark)))
    }

    fn parse_global(&mut self, mark: (usize, u32, u32), is_pub: bool) -> Result<Item, ParseError> {
        self.expect(&TokenKind::Global)?;
        let mutable = self.eat(&TokenKind::Mut).is_some();
        let name    = self.expect_ident()?;
        self.expect(&TokenKind::Colon)?;
        let ty      = self.parse_ty()?;
        self.expect(&TokenKind::Semicolon)?;
        Ok(Item::new(ItemKind::Global { name, ty, mutable, is_pub }, self.span_from(mark)))
    }

    /// Parses a comma-separated parameter list (not including the surrounding parens).
    /// Returns `(params, variadic)`.
    fn parse_param_list(&mut self) -> Result<(Vec<FnParam>, bool), ParseError> {
        let mut params   = Vec::new();
        let mut variadic = false;

        while !self.check(&TokenKind::RParen) && !self.at_eof() {
            // `...` variadic marker
            if self.eat(&TokenKind::DotDotDot).is_some() {
                variadic = true;
                if !self.check(&TokenKind::RParen) {
                    self.errors.push(ParseError::VariadicNotLast { span: self.current().span });
                }
                break;
            }
            let pmark = self.mark();
            let name  = self.expect_ident()?;
            self.expect(&TokenKind::Colon)?;
            let ty    = self.parse_ty()?;
            params.push(FnParam::new(name, ty, self.span_from(pmark)));
            if self.eat(&TokenKind::Comma).is_none() { break; }
        }
        Ok((params, variadic))
    }

    // -----------------------------------------------------------------------
    // Types
    // -----------------------------------------------------------------------

    fn parse_ty(&mut self) -> Result<Ty, ParseError> {
        let mark = self.mark();
        let kind = match &self.current().kind.clone() {
            TokenKind::Void  => { self.advance(); TyKind::Void  }
            TokenKind::Bool  => { self.advance(); TyKind::Bool  }
            TokenKind::Char  => { self.advance(); TyKind::Char  }
            TokenKind::F32   => { self.advance(); TyKind::F32   }
            TokenKind::F64   => { self.advance(); TyKind::F64   }
            TokenKind::I8    => { self.advance(); TyKind::Int(IntSize::I8)  }
            TokenKind::I16   => { self.advance(); TyKind::Int(IntSize::I16) }
            TokenKind::I32   => { self.advance(); TyKind::Int(IntSize::I32) }
            TokenKind::I64   => { self.advance(); TyKind::Int(IntSize::I64) }
            TokenKind::U8    => { self.advance(); TyKind::UInt(IntSize::I8)  }
            TokenKind::U16   => { self.advance(); TyKind::UInt(IntSize::I16) }
            TokenKind::U32   => { self.advance(); TyKind::UInt(IntSize::I32) }
            TokenKind::U64   => { self.advance(); TyKind::UInt(IntSize::I64) }
            TokenKind::Star  => {
                self.advance();
                let inner = self.parse_ty()?;
                TyKind::Ptr(Box::new(inner))
            }
            TokenKind::LBracket => {
                self.advance();
                let elem = self.parse_ty()?;
                self.expect(&TokenKind::Semicolon)?;
                let n = match &self.current().kind.clone() {
                    TokenKind::LitInt(n) => { let v = *n as usize; self.advance(); v }
                    _ => return Err(ParseError::ExpectedIntLiteral {
                        found: self.current().kind.to_string(),
                        span:  self.current().span,
                    }),
                };
                self.expect(&TokenKind::RBracket)?;
                TyKind::Array(Box::new(elem), n)
            }
            TokenKind::Fn => {
                self.advance();
                self.expect(&TokenKind::LParen)?;
                let mut params = Vec::new();
                while !self.check(&TokenKind::RParen) && !self.at_eof() {
                    params.push(self.parse_ty()?);
                    if self.eat(&TokenKind::Comma).is_none() { break; }
                }
                self.expect(&TokenKind::RParen)?;
                let ret = if self.eat(&TokenKind::Arrow).is_some() {
                    self.parse_ty()?
                } else {
                    Ty::new(TyKind::Void, Span::synthetic())
                };
                TyKind::FnPtr { params, ret: Box::new(ret) }
            }
            TokenKind::Ident(name) => {
                let n = name.clone();
                self.advance();
                TyKind::Named(n)
            }
            _ => return Err(ParseError::ExpectedType {
                found: self.current().kind.to_string(),
                span:  self.current().span,
            }),
        };
        Ok(Ty::new(kind, self.span_from(mark)))
    }

    // -----------------------------------------------------------------------
    // Statements
    // -----------------------------------------------------------------------

    fn parse_block(&mut self) -> Result<Stmt, ParseError> {
        let mark = self.mark();
        self.expect(&TokenKind::LBrace)?;
        let mut stmts = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.at_eof() {
            match self.parse_stmt() {
                Ok(s)   => stmts.push(s),
                Err(e)  => {
                    self.errors.push(e);
                    self.recover_to_stmt_boundary();
                }
            }
        }
        self.expect(&TokenKind::RBrace)?;
        Ok(Stmt::new(StmtKind::Block(stmts), self.span_from(mark)))
    }

    fn parse_stmt(&mut self) -> Result<Stmt, ParseError> {
        let mark = self.mark();
        match &self.current().kind {
            TokenKind::Let      => self.parse_let(mark),
            TokenKind::If       => self.parse_if(mark),
            TokenKind::While    => self.parse_while(mark),
            TokenKind::For      => self.parse_for(mark),
            TokenKind::Do       => self.parse_do_while(mark),
            TokenKind::Loop     => self.parse_loop(mark),
            TokenKind::Return   => self.parse_return(mark),
            TokenKind::Break    => { self.advance(); self.expect(&TokenKind::Semicolon)?;
                                     Ok(Stmt::new(StmtKind::Break, self.span_from(mark))) }
            TokenKind::Continue => { self.advance(); self.expect(&TokenKind::Semicolon)?;
                                     Ok(Stmt::new(StmtKind::Continue, self.span_from(mark))) }
            TokenKind::LBrace   => self.parse_block(),
            TokenKind::Switch   => self.parse_switch(mark),
            TokenKind::Semicolon => { self.advance();
                                      Ok(Stmt::new(StmtKind::Empty, self.span_from(mark))) }
            _ => {
                let expr = self.parse_expr()?;
                self.expect(&TokenKind::Semicolon)?;
                Ok(Stmt::new(StmtKind::Expr(expr), self.span_from(mark)))
            }
        }
    }

    fn parse_let(&mut self, mark: (usize, u32, u32)) -> Result<Stmt, ParseError> {
        self.expect(&TokenKind::Let)?;
        let mutable = self.eat(&TokenKind::Mut).is_some();
        let name    = self.expect_ident()?;
        let ty      = if self.eat(&TokenKind::Colon).is_some() {
            Some(self.parse_ty()?)
        } else {
            None
        };
        let init    = if self.eat(&TokenKind::Eq).is_some() {
            Some(self.parse_expr()?)
        } else {
            None
        };
        self.expect(&TokenKind::Semicolon)?;
        Ok(Stmt::new(StmtKind::Let { name, ty, init, mutable }, self.span_from(mark)))
    }

    fn parse_if(&mut self, mark: (usize, u32, u32)) -> Result<Stmt, ParseError> {
        self.expect(&TokenKind::If)?;
        let cond      = self.parse_expr()?;
        let then_body = Box::new(self.parse_block()?);
        let else_body = if self.eat(&TokenKind::Else).is_some() {
            if self.check(&TokenKind::If) {
                let em = self.mark();
                Some(Box::new(self.parse_if(em)?))
            } else {
                Some(Box::new(self.parse_block()?))
            }
        } else {
            None
        };
        Ok(Stmt::new(StmtKind::If { cond, then_body, else_body }, self.span_from(mark)))
    }

    fn parse_while(&mut self, mark: (usize, u32, u32)) -> Result<Stmt, ParseError> {
        self.expect(&TokenKind::While)?;
        let cond = self.parse_expr()?;
        let body = Box::new(self.parse_block()?);
        Ok(Stmt::new(StmtKind::While { cond, body }, self.span_from(mark)))
    }

    fn parse_for(&mut self, mark: (usize, u32, u32)) -> Result<Stmt, ParseError> {
        self.expect(&TokenKind::For)?;
        let init = if !self.check(&TokenKind::Semicolon) {
            let s = self.parse_stmt()?;
            Some(Box::new(s))
        } else {
            self.advance(); // consume ;
            None
        };
        let cond = if !self.check(&TokenKind::Semicolon) {
            Some(self.parse_expr()?)
        } else {
            None
        };
        self.expect(&TokenKind::Semicolon)?;
        let step = if !self.check(&TokenKind::LBrace) {
            Some(self.parse_expr()?)
        } else {
            None
        };
        let body = Box::new(self.parse_block()?);
        Ok(Stmt::new(StmtKind::For { init, cond, step, body }, self.span_from(mark)))
    }

    fn parse_do_while(&mut self, mark: (usize, u32, u32)) -> Result<Stmt, ParseError> {
        self.expect(&TokenKind::Do)?;
        let body = Box::new(self.parse_block()?);
        self.expect(&TokenKind::While)?;
        let cond = self.parse_expr()?;
        self.expect(&TokenKind::Semicolon)?;
        Ok(Stmt::new(StmtKind::DoWhile { body, cond }, self.span_from(mark)))
    }

    fn parse_loop(&mut self, mark: (usize, u32, u32)) -> Result<Stmt, ParseError> {
        self.expect(&TokenKind::Loop)?;
        let body = Box::new(self.parse_block()?);
        Ok(Stmt::new(StmtKind::Loop(body), self.span_from(mark)))
    }

    fn parse_return(&mut self, mark: (usize, u32, u32)) -> Result<Stmt, ParseError> {
        self.expect(&TokenKind::Return)?;
        let expr = if !self.check(&TokenKind::Semicolon) {
            Some(self.parse_expr()?)
        } else {
            None
        };
        self.expect(&TokenKind::Semicolon)?;
        Ok(Stmt::new(StmtKind::Return(expr), self.span_from(mark)))
    }

    fn parse_switch(&mut self, mark: (usize, u32, u32)) -> Result<Stmt, ParseError> {
        self.expect(&TokenKind::Switch)?;
        let expr = self.parse_expr()?;
        self.expect(&TokenKind::LBrace)?;
        let mut cases         = Vec::new();
        let mut seen_default  = false;
        while !self.check(&TokenKind::RBrace) && !self.at_eof() {
            let cm = self.mark();
            let value = if self.eat(&TokenKind::Case).is_some() {
                Some(self.parse_expr()?)
            } else {
                self.expect(&TokenKind::Default)?;
                if seen_default {
                    self.errors.push(ParseError::DuplicateDefaultArm { span: self.current().span });
                }
                seen_default = true;
                None
            };
            self.expect(&TokenKind::Colon)?;
            let mut body = Vec::new();
            while !self.check(&TokenKind::Case)
                && !self.check(&TokenKind::Default)
                && !self.check(&TokenKind::RBrace)
                && !self.at_eof()
            {
                match self.parse_stmt() {
                    Ok(s)  => body.push(s),
                    Err(e) => { self.errors.push(e); self.recover_to_stmt_boundary(); }
                }
            }
            cases.push(SwitchCase::new(value, body, self.span_from(cm)));
        }
        self.expect(&TokenKind::RBrace)?;
        Ok(Stmt::new(StmtKind::Switch { expr, cases }, self.span_from(mark)))
    }

    // -----------------------------------------------------------------------
    // Expressions -- Pratt / precedence-climbing
    // -----------------------------------------------------------------------

    pub(crate) fn parse_expr(&mut self) -> Result<Expr, ParseError> {
        self.parse_expr_prec(0)
    }

    fn parse_expr_prec(&mut self, min_prec: u8) -> Result<Expr, ParseError> {
        let mut left = self.parse_unary()?;

        loop {
            let Some(op) = self.current_binop() else { break };
            let prec = op.precedence();
            if prec < min_prec { break; }
            self.advance(); // consume operator token

            // Ternary `?` -- special handling
            if matches!(op, BinOp::Eq) {
                // handled below as assignment; we detected '=' above
            }

            let right_prec = if op.is_right_assoc() { prec } else { prec + 1 };
            let right = self.parse_expr_prec(right_prec)?;

            let span = Span::merge(left.span, right.span);
            left = Expr::new(
                ExprKind::Binary { op, left: Box::new(left), right: Box::new(right) },
                span,
            );
        }

        // Ternary `cond ? then : else`
        if self.eat(&TokenKind::Question).is_some() {
            let then_expr = self.parse_expr()?;
            self.expect(&TokenKind::Colon)?;
            let else_expr = self.parse_expr_prec(0)?;
            let span = Span::merge(left.span, else_expr.span);
            left = Expr::new(
                ExprKind::Ternary {
                    cond:      Box::new(left),
                    then_expr: Box::new(then_expr),
                    else_expr: Box::new(else_expr),
                },
                span,
            );
        }

        Ok(left)
    }

    /// Maps the current token to a [`BinOp`] if it is a binary operator.
    fn current_binop(&self) -> Option<BinOp> {
        Some(match &self.current().kind {
            TokenKind::Plus       => BinOp::Add,
            TokenKind::Minus      => BinOp::Sub,
            TokenKind::Star       => BinOp::Mul,
            TokenKind::Slash      => BinOp::Div,
            TokenKind::Percent    => BinOp::Rem,
            TokenKind::Amp        => BinOp::BitAnd,
            TokenKind::Pipe       => BinOp::BitOr,
            TokenKind::Caret      => BinOp::BitXor,
            TokenKind::LtLt       => BinOp::Shl,
            TokenKind::GtGt       => BinOp::Shr,
            TokenKind::AmpAmp     => BinOp::And,
            TokenKind::PipePipe   => BinOp::Or,
            TokenKind::EqEq       => BinOp::Eq,
            TokenKind::BangEq     => BinOp::Ne,
            TokenKind::Lt         => BinOp::Lt,
            TokenKind::LtEq       => BinOp::Le,
            TokenKind::Gt         => BinOp::Gt,
            TokenKind::GtEq       => BinOp::Ge,
            TokenKind::Eq         => BinOp::Assign,
            TokenKind::PlusEq     => BinOp::AddAssign,
            TokenKind::MinusEq    => BinOp::SubAssign,
            TokenKind::StarEq     => BinOp::MulAssign,
            TokenKind::SlashEq    => BinOp::DivAssign,
            TokenKind::PercentEq  => BinOp::RemAssign,
            TokenKind::LtLtEq     => BinOp::ShlAssign,
            TokenKind::GtGtEq     => BinOp::ShrAssign,
            TokenKind::AmpEq      => BinOp::BitAndAssign,
            TokenKind::PipeEq     => BinOp::BitOrAssign,
            TokenKind::CaretEq    => BinOp::BitXorAssign,
            _ => return None,
        })
    }

    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        let mark = self.mark();
        let op = match &self.current().kind {
            TokenKind::Minus => Some(UnaryOp::Neg),
            TokenKind::Bang  => Some(UnaryOp::Not),
            TokenKind::Tilde => Some(UnaryOp::BitNot),
            TokenKind::Star  => Some(UnaryOp::Deref),
            TokenKind::Amp   => Some(UnaryOp::Addr),
            _ => None,
        };
        if let Some(op) = op {
            self.advance();
            let operand = self.parse_unary()?;
            let span = self.span_from(mark);
            return Ok(Expr::new(ExprKind::Unary { op, operand: Box::new(operand) }, span));
        }
        // Prefix ++ / --  (treated as sugar: ++x => x += 1)
        // We emit a synthetic binary for now
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.parse_primary()?;
        loop {
            let mark = self.mark();
            match &self.current().kind {
                TokenKind::Dot => {
                    self.advance();
                    let field = self.expect_ident()?;
                    let span  = self.span_from(mark);
                    expr = Expr::new(ExprKind::Field { object: Box::new(expr), field }, span);
                }
                TokenKind::Arrow => {
                    // ptr->field  =>  (*ptr).field
                    self.advance();
                    let field  = self.expect_ident()?;
                    let span   = self.span_from(mark);
                    let deref  = Expr::new(
                        ExprKind::Unary { op: UnaryOp::Deref, operand: Box::new(expr) },
                        span,
                    );
                    expr = Expr::new(
                        ExprKind::Field { object: Box::new(deref), field },
                        span,
                    );
                }
                TokenKind::LBracket => {
                    self.advance();
                    let index = self.parse_expr()?;
                    self.expect(&TokenKind::RBracket)?;
                    let span  = self.span_from(mark);
                    expr = Expr::new(ExprKind::Index { array: Box::new(expr), index: Box::new(index) }, span);
                }
                TokenKind::LParen => {
                    self.advance();
                    let mut args = Vec::new();
                    while !self.check(&TokenKind::RParen) && !self.at_eof() {
                        args.push(self.parse_expr()?);
                        if self.eat(&TokenKind::Comma).is_none() { break; }
                    }
                    self.expect(&TokenKind::RParen)?;
                    let span = self.span_from(mark);
                    expr = Expr::new(ExprKind::Call { callee: Box::new(expr), args }, span);
                }
                TokenKind::As => {
                    self.advance();
                    let ty   = self.parse_ty()?;
                    let span = self.span_from(mark);
                    expr = Expr::new(ExprKind::Cast { expr: Box::new(expr), ty }, span);
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        let mark = self.mark();
        match self.current().kind.clone() {
            TokenKind::LitInt(v)  => { self.advance(); Ok(Expr::new(ExprKind::Lit(Lit::Int(v)),  self.span_from(mark))) }
            TokenKind::LitUInt(v) => { self.advance(); Ok(Expr::new(ExprKind::Lit(Lit::UInt(v)), self.span_from(mark))) }
            TokenKind::LitF32(v)  => { self.advance(); Ok(Expr::new(ExprKind::Lit(Lit::F32(v)),  self.span_from(mark))) }
            TokenKind::LitF64(v)  => { self.advance(); Ok(Expr::new(ExprKind::Lit(Lit::F64(v)),  self.span_from(mark))) }
            TokenKind::True       => { self.advance(); Ok(Expr::new(ExprKind::Lit(Lit::Bool(true)),  self.span_from(mark))) }
            TokenKind::False      => { self.advance(); Ok(Expr::new(ExprKind::Lit(Lit::Bool(false)), self.span_from(mark))) }
            TokenKind::Null       => { self.advance(); Ok(Expr::new(ExprKind::Lit(Lit::Null), self.span_from(mark))) }
            TokenKind::LitStr(s)  => { self.advance(); Ok(Expr::new(ExprKind::Lit(Lit::Str(s)),  self.span_from(mark))) }
            TokenKind::LitChar(c) => { self.advance(); Ok(Expr::new(ExprKind::Lit(Lit::Char(c)), self.span_from(mark))) }

            TokenKind::SizeOf => {
                self.advance();
                self.expect(&TokenKind::LParen)?;
                let ty = self.parse_ty()?;
                self.expect(&TokenKind::RParen)?;
                Ok(Expr::new(ExprKind::SizeOf(ty), self.span_from(mark)))
            }

            TokenKind::LParen => {
                self.advance();
                let inner = self.parse_expr()?;
                self.expect(&TokenKind::RParen)?;
                Ok(Expr::new(ExprKind::Paren(Box::new(inner)), self.span_from(mark)))
            }

            TokenKind::LBracket => {
                self.advance();
                let mut elems = Vec::new();
                while !self.check(&TokenKind::RBracket) && !self.at_eof() {
                    elems.push(self.parse_expr()?);
                    if self.eat(&TokenKind::Comma).is_none() { break; }
                }
                self.expect(&TokenKind::RBracket)?;
                Ok(Expr::new(ExprKind::ArrayLit(elems), self.span_from(mark)))
            }

            TokenKind::Ident(name) => {
                self.advance();
                // Struct literal: `Name { field: val, ... }`
                if self.check(&TokenKind::LBrace) && self.is_struct_lit_start() {
                    self.advance(); // {
                    let mut fields = Vec::new();
                    while !self.check(&TokenKind::RBrace) && !self.at_eof() {
                        let fm   = self.mark();
                        let fname = self.expect_ident()?;
                        self.expect(&TokenKind::Colon)?;
                        let fval  = self.parse_expr()?;
                        let _     = self.eat(&TokenKind::Comma);
                        fields.push(FieldInit::new(fname, fval, self.span_from(fm)));
                    }
                    self.expect(&TokenKind::RBrace)?;
                    Ok(Expr::new(ExprKind::StructLit { name, fields }, self.span_from(mark)))
                } else {
                    Ok(Expr::new(ExprKind::Ident(name), self.span_from(mark)))
                }
            }

            _ => Err(ParseError::ExpectedExpression {
                found: self.current().kind.to_string(),
                span:  self.current().span,
            }),
        }
    }

    /// Heuristic: decides if `Ident {` is the start of a struct literal rather
    /// than a block statement. We look one token ahead for `ident:` which is
    /// unambiguous.
    fn is_struct_lit_start(&self) -> bool {
        matches!(peek_kind(&self.tokens, self.cursor + 1), TokenKind::Ident(_))
            && matches!(peek_kind(&self.tokens, self.cursor + 2), TokenKind::Colon)
            || matches!(peek_kind(&self.tokens, self.cursor + 1), TokenKind::RBrace)
    }

    // -----------------------------------------------------------------------
    // Utility
    // -----------------------------------------------------------------------

    fn expect_ident(&mut self) -> Result<String, ParseError> {
        match self.current().kind.clone() {
            TokenKind::Ident(name) => { self.advance(); Ok(name) }
            _ => Err(ParseError::expected("identifier", &self.current().kind, self.current().span)),
        }
    }
}

/// Looks up the kind of a token at an absolute index, returning `Eof` if out of bounds.
fn peek_kind(tokens: &[Token], idx: usize) -> &TokenKind {
    tokens.get(idx).map(|t| &t.kind).unwrap_or(&TokenKind::Eof)
}
