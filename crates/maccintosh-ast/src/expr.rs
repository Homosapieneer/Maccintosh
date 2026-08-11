//! Expression nodes.
//!
//! Expressions produce a value. Every [`Expr`] variant is wrapped with a
//! [`Span`] for diagnostic purposes. The recursive structure is represented
//! via `Box<Expr>` to keep the enum a known size.

use crate::{BinOp, Lit, Span, Ty, UnaryOp};
use serde::{Deserialize, Serialize};

/// A single expression node with its source location.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

impl Expr {
    pub fn new(kind: ExprKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// All the forms an expression can take in MacC.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ExprKind {
    /// A literal constant: `42`, `"hello"`, `true`, `null`, ...
    Lit(Lit),

    /// A reference to a named variable or function: `foo`
    Ident(String),

    /// A binary infix expression: `a + b`
    Binary {
        op:    BinOp,
        left:  Box<Expr>,
        right: Box<Expr>,
    },

    /// A unary prefix expression: `-x`, `!x`, `*ptr`, `&val`
    Unary {
        op:      UnaryOp,
        operand: Box<Expr>,
    },

    /// A function call: `foo(a, b, c)`
    Call {
        callee: Box<Expr>,
        args:   Vec<Expr>,
    },

    /// Array indexing: `arr[i]`
    Index {
        array: Box<Expr>,
        index: Box<Expr>,
    },

    /// Field access on a struct: `obj.field`
    Field {
        object: Box<Expr>,
        field:  String,
    },

    /// An explicit type cast: `x as i32`
    Cast {
        expr: Box<Expr>,
        ty:   Ty,
    },

    /// A conditional (ternary) expression: `cond ? then_expr : else_expr`
    Ternary {
        cond:      Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },

    /// An array literal: `[1, 2, 3]`
    ArrayLit(Vec<Expr>),

    /// A struct literal: `Point { x: 1, y: 2 }`
    StructLit {
        name:   String,
        fields: Vec<FieldInit>,
    },

    /// A sizeof expression: `sizeof(T)`
    SizeOf(Ty),

    /// A grouped parenthesized expression: `(expr)` -- desugared during parsing,
    /// preserved here only when round-tripping the AST (e.g. for pretty-printing).
    Paren(Box<Expr>),
}

/// One field initializer inside a struct literal: `name: value`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldInit {
    pub name:  String,
    pub value: Expr,
    pub span:  Span,
}

impl FieldInit {
    pub fn new(name: String, value: Expr, span: Span) -> Self {
        Self { name, value, span }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{op::BinOp, span::Span};

    fn syn() -> Span { Span::synthetic() }

    #[test]
    fn build_binary_expr() {
        let left  = Expr::new(ExprKind::Lit(Lit::Int(1)), syn());
        let right = Expr::new(ExprKind::Lit(Lit::Int(2)), syn());
        let expr  = Expr::new(
            ExprKind::Binary {
                op: BinOp::Add,
                left: Box::new(left),
                right: Box::new(right),
            },
            syn(),
        );
        match &expr.kind {
            ExprKind::Binary { op, .. } => assert_eq!(*op, BinOp::Add),
            _ => panic!("expected Binary"),
        }
    }

    #[test]
    fn build_call_expr() {
        let callee = Expr::new(ExprKind::Ident("printf".into()), syn());
        let arg    = Expr::new(ExprKind::Lit(Lit::Str("hi".into())), syn());
        let call   = Expr::new(
            ExprKind::Call { callee: Box::new(callee), args: vec![arg] },
            syn(),
        );
        match &call.kind {
            ExprKind::Call { args, .. } => assert_eq!(args.len(), 1),
            _ => panic!("expected Call"),
        }
    }
}
