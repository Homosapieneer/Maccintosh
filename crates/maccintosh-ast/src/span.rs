//! Source location tracking.
//!
//! Every AST node carries a [`Span`] that records the byte range in the
//! original source file. This lets diagnostics report precise locations
//! without embedding raw source strings inside the tree.

use serde::{Deserialize, Serialize};
use std::fmt;

/// A half-open byte range `[start, end)` within a single source file.
///
/// `start` and `end` are byte offsets from the beginning of the file.
/// `line` and `col` are 1-based and refer to the *start* position only;
/// they are stored for fast diagnostic rendering without re-scanning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Span {
    /// Byte offset of the first character (inclusive).
    pub start: usize,
    /// Byte offset just past the last character (exclusive).
    pub end: usize,
    /// 1-based line number of `start`.
    pub line: u32,
    /// 1-based column number of `start`.
    pub col: u32,
}

impl Span {
    /// Construct a span from raw parts.
    pub fn new(start: usize, end: usize, line: u32, col: u32) -> Self {
        debug_assert!(start <= end, "span start must not exceed end");
        Self { start, end, line, col }
    }

    /// A synthetic span used for compiler-generated nodes that have no
    /// corresponding source location.
    pub fn synthetic() -> Self {
        Self { start: 0, end: 0, line: 0, col: 0 }
    }

    /// Returns `true` if this is a synthetic (dummy) span.
    pub fn is_synthetic(&self) -> bool {
        self.line == 0
    }

    /// Returns the byte length of the spanned region.
    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Merge two spans into the smallest span that covers both.
    /// The resulting span keeps the line/col of whichever span starts earlier.
    pub fn merge(a: Span, b: Span) -> Span {
        let (first, second) = if a.start <= b.start { (a, b) } else { (b, a) };
        Span {
            start: first.start,
            end: second.end.max(first.end),
            line: first.line,
            col: first.col,
        }
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_synthetic() {
            write!(f, "<synthetic>")
        } else {
            write!(f, "{}:{}", self.line, self.col)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_adjacent() {
        let a = Span::new(0, 5, 1, 1);
        let b = Span::new(5, 10, 1, 6);
        let m = Span::merge(a, b);
        assert_eq!(m.start, 0);
        assert_eq!(m.end, 10);
        assert_eq!(m.line, 1);
        assert_eq!(m.col, 1);
    }

    #[test]
    fn merge_reversed_order() {
        let a = Span::new(5, 10, 1, 6);
        let b = Span::new(0, 5, 1, 1);
        let m = Span::merge(a, b);
        assert_eq!(m.start, 0);
        assert_eq!(m.end, 10);
    }

    #[test]
    fn synthetic_span() {
        let s = Span::synthetic();
        assert!(s.is_synthetic());
        assert!(s.is_empty());
    }

    #[test]
    fn display_normal() {
        let s = Span::new(10, 20, 3, 7);
        assert_eq!(s.to_string(), "3:7");
    }

    #[test]
    fn display_synthetic() {
        let s = Span::synthetic();
        assert_eq!(s.to_string(), "<synthetic>");
    }
}
