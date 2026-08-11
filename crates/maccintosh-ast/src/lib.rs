//! # maccintosh-ast
//!
//! Abstract syntax tree definitions for the Maccintosh cross-compiler.
//!
//! The language compiled by Maccintosh is a statically-typed, C-like language
//! called **MacC**. This crate owns every node type produced by the parser and
//! consumed by later compiler phases (type-checking, code generation, etc.).
//!
//! ## Design notes
//! * All nodes carry a [`Span`] so diagnostics can point back to source.
//! * The [`Visitor`] trait lets downstream phases traverse the tree without
//!   knowing the internal structure of every variant.
//! * Nodes are `Clone + Debug + PartialEq` so tests can assert on them directly.

pub mod expr;
pub mod item;
pub mod lit;
pub mod op;
pub mod span;
pub mod stmt;
pub mod ty;
pub mod visitor;

pub use expr::Expr;
pub use item::{FnParam, Item, ItemKind};
pub use lit::Lit;
pub use op::{BinOp, UnaryOp};
pub use span::Span;
pub use stmt::Stmt;
pub use ty::Ty;
pub use visitor::Visitor;

/// The root of a compiled translation unit (one `.macc` source file).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Program {
    /// Top-level declarations, in source order.
    pub items: Vec<Item>,
    /// Span covering the entire file.
    pub span: Span,
}

impl Program {
    pub fn new(items: Vec<Item>, span: Span) -> Self {
        Self { items, span }
    }

    /// Returns `true` if the program contains no items at all.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}
