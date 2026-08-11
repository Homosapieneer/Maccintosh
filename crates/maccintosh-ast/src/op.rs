//! Operator enumerations.
//!
//! Kept in their own module so both the parser and the code generator can
//! import them without a dependency cycle.

use serde::{Deserialize, Serialize};
use std::fmt;

/// A binary infix operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinOp {
    // Arithmetic
    Add,
    Sub,
    Mul,
    Div,
    Rem,

    // Bitwise
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,

    // Logical (short-circuit)
    And,
    Or,

    // Comparison
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,

    // Assignment variants
    Assign,
    AddAssign,
    SubAssign,
    MulAssign,
    DivAssign,
    RemAssign,
    ShlAssign,
    ShrAssign,
    BitAndAssign,
    BitOrAssign,
    BitXorAssign,
}

impl BinOp {
    /// Returns `true` if this operator is a compound assignment (`+=`, `-=`, ...).
    pub fn is_assign(self) -> bool {
        matches!(
            self,
            BinOp::Assign
                | BinOp::AddAssign
                | BinOp::SubAssign
                | BinOp::MulAssign
                | BinOp::DivAssign
                | BinOp::RemAssign
                | BinOp::ShlAssign
                | BinOp::ShrAssign
                | BinOp::BitAndAssign
                | BinOp::BitOrAssign
                | BinOp::BitXorAssign
        )
    }

    /// Numeric precedence level (higher binds tighter).
    pub fn precedence(self) -> u8 {
        match self {
            BinOp::Assign
            | BinOp::AddAssign
            | BinOp::SubAssign
            | BinOp::MulAssign
            | BinOp::DivAssign
            | BinOp::RemAssign
            | BinOp::ShlAssign
            | BinOp::ShrAssign
            | BinOp::BitAndAssign
            | BinOp::BitOrAssign
            | BinOp::BitXorAssign => 1,

            BinOp::Or         => 2,
            BinOp::And        => 3,
            BinOp::BitOr      => 4,
            BinOp::BitXor     => 5,
            BinOp::BitAnd     => 6,

            BinOp::Eq | BinOp::Ne                         => 7,
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => 8,

            BinOp::Shl | BinOp::Shr => 9,

            BinOp::Add | BinOp::Sub => 10,
            BinOp::Mul | BinOp::Div | BinOp::Rem => 11,
        }
    }

    /// Returns `true` if this operator is right-associative.
    pub fn is_right_assoc(self) -> bool {
        self.is_assign()
    }
}

impl fmt::Display for BinOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            BinOp::Add    => "+",  BinOp::Sub    => "-",
            BinOp::Mul    => "*",  BinOp::Div    => "/",
            BinOp::Rem    => "%",
            BinOp::BitAnd => "&",  BinOp::BitOr  => "|",
            BinOp::BitXor => "^",  BinOp::Shl    => "<<",
            BinOp::Shr    => ">>",
            BinOp::And    => "&&", BinOp::Or     => "||",
            BinOp::Eq     => "==", BinOp::Ne     => "!=",
            BinOp::Lt     => "<",  BinOp::Le     => "<=",
            BinOp::Gt     => ">",  BinOp::Ge     => ">=",
            BinOp::Assign       => "=",
            BinOp::AddAssign    => "+=", BinOp::SubAssign    => "-=",
            BinOp::MulAssign    => "*=", BinOp::DivAssign    => "/=",
            BinOp::RemAssign    => "%=", BinOp::ShlAssign    => "<<=",
            BinOp::ShrAssign    => ">>=",
            BinOp::BitAndAssign => "&=", BinOp::BitOrAssign  => "|=",
            BinOp::BitXorAssign => "^=",
        };
        write!(f, "{}", s)
    }
}

/// A unary prefix operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnaryOp {
    /// Arithmetic negation: `-x`
    Neg,
    /// Logical not: `!x`
    Not,
    /// Bitwise complement: `~x`
    BitNot,
    /// Dereference: `*x`
    Deref,
    /// Address-of: `&x`
    Addr,
}

impl fmt::Display for UnaryOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            UnaryOp::Neg    => "-",
            UnaryOp::Not    => "!",
            UnaryOp::BitNot => "~",
            UnaryOp::Deref  => "*",
            UnaryOp::Addr   => "&",
        };
        write!(f, "{}", s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mul_binds_tighter_than_add() {
        assert!(BinOp::Mul.precedence() > BinOp::Add.precedence());
    }

    #[test]
    fn assign_is_right_assoc() {
        assert!(BinOp::Assign.is_right_assoc());
        assert!(BinOp::AddAssign.is_right_assoc());
    }

    #[test]
    fn add_is_not_right_assoc() {
        assert!(!BinOp::Add.is_right_assoc());
    }

    #[test]
    fn display_operators() {
        assert_eq!(BinOp::Add.to_string(), "+");
        assert_eq!(BinOp::ShlAssign.to_string(), "<<=");
        assert_eq!(UnaryOp::Addr.to_string(), "&");
    }
}
