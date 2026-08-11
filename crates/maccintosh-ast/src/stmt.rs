//! Statement nodes.
//!
//! Statements are the sequential building blocks inside function bodies.
//! Unlike expressions they do not produce a value directly (return values
//! flow through `Stmt::Return`).

use crate::{Expr, Span, Ty};
use serde::{Deserialize, Serialize};

/// A single statement with its source span.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

impl Stmt {
    pub fn new(kind: StmtKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// All statement forms in MacC.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StmtKind {
    /// A local variable declaration: `let x: i32 = 0;`
    /// The initializer is optional; uninitialized locals contain undefined
    /// data (matching C semantics) and the compiler emits a warning.
    Let {
        name:    String,
        ty:      Option<Ty>,
        init:    Option<Expr>,
        mutable: bool,
    },

    /// An expression used as a statement (most often a call or assignment).
    Expr(Expr),

    /// A block of statements: `{ ... }`
    Block(Vec<Stmt>),

    /// An if/else chain: `if cond { ... } else { ... }`
    If {
        cond:      Expr,
        then_body: Box<Stmt>,
        else_body: Option<Box<Stmt>>,
    },

    /// A while loop: `while cond { ... }`
    While {
        cond: Expr,
        body: Box<Stmt>,
    },

    /// A C-style for loop: `for init; cond; step { ... }`
    For {
        init: Option<Box<Stmt>>,
        cond: Option<Expr>,
        step: Option<Expr>,
        body: Box<Stmt>,
    },

    /// A loop with an explicit break: `loop { ... }`
    Loop(Box<Stmt>),

    /// `return expr;` or `return;`
    Return(Option<Expr>),

    /// `break;`
    Break,

    /// `continue;`
    Continue,

    /// A do-while loop: `do { ... } while cond;`
    DoWhile {
        body: Box<Stmt>,
        cond: Expr,
    },

    /// A switch statement: `switch expr { case val: ... }`
    Switch {
        expr:  Expr,
        cases: Vec<SwitchCase>,
    },

    /// An empty statement: `;`
    Empty,
}

/// One arm of a switch statement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SwitchCase {
    /// `None` means this is the `default:` arm.
    pub value: Option<Expr>,
    pub body:  Vec<Stmt>,
    pub span:  Span,
}

impl SwitchCase {
    pub fn new(value: Option<Expr>, body: Vec<Stmt>, span: Span) -> Self {
        Self { value, body, span }
    }

    pub fn is_default(&self) -> bool {
        self.value.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lit::Lit, span::Span, expr::{Expr, ExprKind}};

    fn syn() -> Span { Span::synthetic() }

    #[test]
    fn let_stmt_fields() {
        let stmt = Stmt::new(
            StmtKind::Let {
                name: "x".into(),
                ty: None,
                init: Some(Expr::new(ExprKind::Lit(Lit::Int(0)), syn())),
                mutable: true,
            },
            syn(),
        );
        match &stmt.kind {
            StmtKind::Let { name, mutable, .. } => {
                assert_eq!(name, "x");
                assert!(mutable);
            }
            _ => panic!("expected Let"),
        }
    }

    #[test]
    fn switch_default_arm() {
        let case = SwitchCase::new(None, vec![], syn());
        assert!(case.is_default());
    }
}
