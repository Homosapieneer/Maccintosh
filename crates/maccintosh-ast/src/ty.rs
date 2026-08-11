//! Type representations used throughout the AST.
//!
//! [`Ty`] is a *syntactic* type -- exactly what the programmer wrote.
//! It is distinct from any semantic/inferred type that a type-checker would
//! produce; that distinction keeps parsing and type-checking cleanly separated.

use crate::Span;
use serde::{Deserialize, Serialize};

/// A syntactic type as written in source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ty {
    pub kind: TyKind,
    pub span: Span,
}

impl Ty {
    pub fn new(kind: TyKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// The distinct forms a type can take in MacC source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TyKind {
    /// `i8`, `i16`, `i32`, `i64`
    Int(IntSize),
    /// `u8`, `u16`, `u32`, `u64`
    UInt(IntSize),
    /// `f32`
    F32,
    /// `f64`
    F64,
    /// `bool`
    Bool,
    /// `char` -- a Unicode scalar value stored as u32
    Char,
    /// `void` -- used only as a function return type
    Void,
    /// A raw pointer: `*T`
    Ptr(Box<Ty>),
    /// A fixed-length array: `[T; N]`
    Array(Box<Ty>, usize),
    /// A named type (struct, typedef alias, etc.)
    Named(String),
    /// A function pointer: `fn(T, T) -> T`
    FnPtr {
        params: Vec<Ty>,
        ret: Box<Ty>,
    },
}

/// Bit-width for integer types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntSize {
    I8,
    I16,
    I32,
    I64,
}

impl IntSize {
    /// Returns the byte size of this integer width.
    pub fn byte_size(self) -> usize {
        match self {
            IntSize::I8  => 1,
            IntSize::I16 => 2,
            IntSize::I32 => 4,
            IntSize::I64 => 8,
        }
    }

    /// Returns the bit width as a u32.
    pub fn bits(self) -> u32 {
        (self.byte_size() * 8) as u32
    }
}

impl std::fmt::Display for TyKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TyKind::Int(s)    => write!(f, "i{}", s.bits()),
            TyKind::UInt(s)   => write!(f, "u{}", s.bits()),
            TyKind::F32       => write!(f, "f32"),
            TyKind::F64       => write!(f, "f64"),
            TyKind::Bool      => write!(f, "bool"),
            TyKind::Char      => write!(f, "char"),
            TyKind::Void      => write!(f, "void"),
            TyKind::Ptr(t)    => write!(f, "*{}", t.kind),
            TyKind::Array(t, n) => write!(f, "[{}; {}]", t.kind, n),
            TyKind::Named(n)  => write!(f, "{}", n),
            TyKind::FnPtr { params, ret } => {
                write!(f, "fn(")?;
                for (i, p) in params.iter().enumerate() {
                    if i > 0 { write!(f, ", ")?; }
                    write!(f, "{}", p.kind)?;
                }
                write!(f, ") -> {}", ret.kind)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn int_size_bytes() {
        assert_eq!(IntSize::I8.byte_size(), 1);
        assert_eq!(IntSize::I16.byte_size(), 2);
        assert_eq!(IntSize::I32.byte_size(), 4);
        assert_eq!(IntSize::I64.byte_size(), 8);
    }

    #[test]
    fn display_primitive_types() {
        assert_eq!(TyKind::Int(IntSize::I32).to_string(), "i32");
        assert_eq!(TyKind::UInt(IntSize::I64).to_string(), "u64");
        assert_eq!(TyKind::Bool.to_string(), "bool");
        assert_eq!(TyKind::Void.to_string(), "void");
    }

    #[test]
    fn display_pointer() {
        let inner = TyKind::Int(IntSize::I32);
        let s = Span::synthetic();
        let ptr = TyKind::Ptr(Box::new(Ty::new(inner, s)));
        assert_eq!(ptr.to_string(), "*i32");
    }
}
