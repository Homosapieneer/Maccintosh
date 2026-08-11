//! Literal value nodes.
//!
//! Literals are leaf nodes in the AST. They carry the *parsed* value so the
//! code generator never needs to re-parse a string.

use serde::{Deserialize, Serialize};
use std::fmt;

/// A literal constant value as it appears in source code.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Lit {
    /// An integer literal. Always stored as `i64`; the code generator
    /// narrows the bit-width based on context type.
    Int(i64),
    /// An unsigned integer literal (written with a `u` suffix, e.g. `42u`).
    UInt(u64),
    /// A 32-bit floating-point literal (written with an `f` suffix, e.g. `1.0f`).
    F32(f32),
    /// A 64-bit floating-point literal (the default for decimal numbers with a `.`).
    F64(f64),
    /// A boolean literal: `true` or `false`.
    Bool(bool),
    /// A UTF-8 string literal: `"hello"`.
    Str(String),
    /// A Unicode character literal: `'a'`.
    Char(char),
    /// The null pointer literal: `null`.
    Null,
}

impl fmt::Display for Lit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Lit::Int(v)   => write!(f, "{}", v),
            Lit::UInt(v)  => write!(f, "{}u", v),
            Lit::F32(v)   => write!(f, "{}f", v),
            Lit::F64(v)   => write!(f, "{}", v),
            Lit::Bool(v)  => write!(f, "{}", v),
            Lit::Str(v)   => write!(f, "\"{}\"", v.escape_default()),
            Lit::Char(v)  => write!(f, "'{}'", v.escape_default()),
            Lit::Null     => write!(f, "null"),
        }
    }
}

impl Lit {
    /// Returns `true` if this literal is numerically zero (for any numeric type).
    pub fn is_zero(&self) -> bool {
        match self {
            Lit::Int(v)  => *v == 0,
            Lit::UInt(v) => *v == 0,
            Lit::F32(v)  => *v == 0.0,
            Lit::F64(v)  => *v == 0.0,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_int() {
        assert_eq!(Lit::Int(42).to_string(), "42");
        assert_eq!(Lit::Int(-1).to_string(), "-1");
    }

    #[test]
    fn display_uint() {
        assert_eq!(Lit::UInt(100).to_string(), "100u");
    }

    #[test]
    fn display_bool() {
        assert_eq!(Lit::Bool(true).to_string(), "true");
        assert_eq!(Lit::Bool(false).to_string(), "false");
    }

    #[test]
    fn display_null() {
        assert_eq!(Lit::Null.to_string(), "null");
    }

    #[test]
    fn is_zero() {
        assert!(Lit::Int(0).is_zero());
        assert!(Lit::F64(0.0).is_zero());
        assert!(!Lit::Int(1).is_zero());
        assert!(!Lit::Bool(false).is_zero());
    }
}
