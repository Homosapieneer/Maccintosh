//! Code generation error types.

use maccintosh_ast::Span;
use thiserror::Error;

/// An error produced during code generation.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum CodegenError {
    /// An identifier was used but never declared.
    #[error("undefined symbol `{name}` at {span}")]
    UndefinedSymbol { name: String, span: Span },

    /// A function was called with the wrong number of arguments.
    #[error("function `{name}` called with {got} arguments, expected {expected} at {span}")]
    ArgCountMismatch {
        name:     String,
        expected: usize,
        got:      usize,
        span:     Span,
    },

    /// A type cannot be used in a given context (e.g. void as a variable type).
    #[error("invalid type `{ty}` in this context at {span}")]
    InvalidType { ty: String, span: Span },

    /// Division by a compile-time zero constant.
    #[error("division by zero constant at {span}")]
    DivisionByZero { span: Span },

    /// Register allocator ran out of registers (should not happen with spilling, but kept as a safety guard).
    #[error("register allocator exhausted at {span}")]
    RegisterExhausted { span: Span },

    /// A feature is not yet supported by the code generator.
    #[error("unsupported feature: {feature} at {span}")]
    Unsupported { feature: String, span: Span },

    /// An internal invariant was violated -- always indicates a compiler bug.
    #[error("internal codegen error: {msg}")]
    Internal { msg: String },
}

impl CodegenError {
    pub fn internal(msg: impl Into<String>) -> Self {
        CodegenError::Internal { msg: msg.into() }
    }
}
