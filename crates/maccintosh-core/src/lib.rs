//! # maccintosh-core
//!
//! Orchestrates the full compilation pipeline: source text in, Mach-O binary out.
//!
//! ```text
//! Source file(s)
//!      |
//!      v  [Lexer]
//! Token stream + lex errors
//!      |
//!      v  [Parser]
//! AST Program + parse errors
//!      |
//!      v  [CodegenCtx]
//! ObjectFile + codegen errors
//!      |
//!      v  [Linker]
//! Vec<u8>  (Mach-O binary)
//! ```
//!
//! All phase errors are collected into a [`Diagnostics`] report so callers
//! see every problem in one pass rather than one error at a time.

pub mod compile;
pub mod diagnostic;
pub mod options;
pub mod pipeline;

pub use compile::compile_source;
pub use diagnostic::{Diagnostic, DiagnosticKind, Diagnostics, Severity};
pub use options::{CompileOptions, OptLevel, OutputKind};
pub use pipeline::{CompilationResult, Pipeline};
