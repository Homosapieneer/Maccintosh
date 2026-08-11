//! # maccintosh-parser
//!
//! Recursive descent parser for the MacC source language.
//!
//! Converts a token stream (produced by `maccintosh-lexer`) into a typed
//! [`Program`] AST. Errors are collected rather than aborting immediately,
//! so a single parse run can report multiple problems.
//!
//! ## Usage
//!
//! ```rust
//! use maccintosh_lexer::Lexer;
//! use maccintosh_parser::Parser;
//!
//! let src = "fn main() -> void { return 0; }";
//! let (tokens, _lex_errors) = Lexer::new(src).tokenize();
//! let (program, parse_errors) = Parser::new(tokens).parse();
//! assert!(parse_errors.is_empty());
//! assert_eq!(program.items.len(), 1);
//! ```

pub mod error;
pub mod parser;

pub use error::ParseError;
pub use parser::Parser;
