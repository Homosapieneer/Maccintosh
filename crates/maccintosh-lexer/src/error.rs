//! Lexer error types.

use maccintosh_ast::Span;
use thiserror::Error;
use std::fmt;

/// An error that occurred during lexing.
///
/// All variants carry a [`Span`] so diagnostics can point to the offending
/// source location.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum LexError {
    /// A character that does not begin any valid token.
    #[error("unexpected character '{ch}' at {span}")]
    UnexpectedCharacter {
        ch:   char,
        span: Span,
    },

    /// A string literal was not closed before end-of-file or a newline.
    #[error("unterminated string literal starting at {span}")]
    UnterminatedString {
        span: Span,
    },

    /// A character literal was not closed.
    #[error("unterminated char literal starting at {span}")]
    UnterminatedChar {
        span: Span,
    },

    /// A `/* ... */` block comment was not closed.
    #[error("unterminated block comment starting at {span}")]
    UnterminatedBlockComment {
        span: Span,
    },

    /// An escape sequence inside a string or char literal was not recognised.
    #[error("invalid escape sequence `{seq}` at {span}")]
    InvalidEscapeSequence {
        seq:  String,
        span: Span,
    },

    /// A numeric literal could not be parsed (overflow, invalid digits, etc.).
    #[error("invalid numeric literal `{raw}` at {span}")]
    InvalidNumericLiteral {
        raw:  String,
        span: Span,
    },
}

impl LexError {
    /// Returns the source span associated with this error.
    pub fn span(&self) -> Span {
        match self {
            LexError::UnexpectedCharacter    { span, .. } => *span,
            LexError::UnterminatedString     { span }     => *span,
            LexError::UnterminatedChar       { span }     => *span,
            LexError::UnterminatedBlockComment { span }   => *span,
            LexError::InvalidEscapeSequence  { span, .. } => *span,
            LexError::InvalidNumericLiteral  { span, .. } => *span,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_span_accessor() {
        let span = Span::new(0, 1, 1, 1);
        let err  = LexError::UnexpectedCharacter { ch: '$', span };
        assert_eq!(err.span(), span);
    }

    #[test]
    fn error_display() {
        let span = Span::new(0, 1, 3, 5);
        let err  = LexError::InvalidEscapeSequence { seq: "\\q".into(), span };
        let msg  = err.to_string();
        assert!(msg.contains("\\q"));
        assert!(msg.contains("3:5"));
    }
}
