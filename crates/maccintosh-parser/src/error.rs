//! Parser error types.

use maccintosh_ast::Span;
use maccintosh_lexer::TokenKind;
use thiserror::Error;

/// An error that occurred during parsing.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ParseError {
    /// Expected one token kind, found another.
    #[error("expected `{expected}` but found `{found}` at {span}")]
    Expected {
        expected: String,
        found:    String,
        span:     Span,
    },

    /// An expression was expected but a non-expression token was found.
    #[error("expected expression but found `{found}` at {span}")]
    ExpectedExpression {
        found: String,
        span:  Span,
    },

    /// A type was expected but a non-type token was found.
    #[error("expected type but found `{found}` at {span}")]
    ExpectedType {
        found: String,
        span:  Span,
    },

    /// A top-level item keyword was expected.
    #[error("expected item declaration (`fn`, `struct`, etc.) but found `{found}` at {span}")]
    ExpectedItem {
        found: String,
        span:  Span,
    },

    /// An integer literal was required in a context (e.g. array size).
    #[error("expected integer literal but found `{found}` at {span}")]
    ExpectedIntLiteral {
        found: String,
        span:  Span,
    },

    /// `switch` statement has more than one `default:` arm.
    #[error("duplicate `default` arm in switch at {span}")]
    DuplicateDefaultArm {
        span: Span,
    },

    /// A `variadic` (`...`) parameter appeared before the last position.
    #[error("variadic `...` must be the last parameter at {span}")]
    VariadicNotLast {
        span: Span,
    },
}

impl ParseError {
    /// Convenience constructor for the common "expected X found Y" case.
    pub fn expected(expected: impl Into<String>, found: &TokenKind, span: Span) -> Self {
        ParseError::Expected {
            expected: expected.into(),
            found:    found.to_string(),
            span,
        }
    }

    pub fn span(&self) -> Span {
        match self {
            ParseError::Expected              { span, .. } => *span,
            ParseError::ExpectedExpression    { span, .. } => *span,
            ParseError::ExpectedType          { span, .. } => *span,
            ParseError::ExpectedItem          { span, .. } => *span,
            ParseError::ExpectedIntLiteral    { span, .. } => *span,
            ParseError::DuplicateDefaultArm   { span }     => *span,
            ParseError::VariadicNotLast       { span }     => *span,
        }
    }
}
