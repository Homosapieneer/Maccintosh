//! # maccintosh-codegen
//!
//! x86-64 machine code generation targeting Apple macOS (Mach-O).
//!
//! ## Architecture
//!
//! ```text
//! Program (AST)
//!    |
//!    v
//! CodegenCtx          -- drives the overall compilation unit
//!    |
//!    +-- FnCodegen    -- compiles one function at a time
//!    |      |
//!    |      +-- RegAlloc    -- linear-scan register allocator
//!    |      +-- Emitter     -- raw x86-64 byte emitter
//!    |
//!    +-- DataSection  -- string/float literals, rodata
//!    +-- SymbolTable  -- tracks functions, globals, and extern symbols
//! ```
//!
//! The output of a successful codegen pass is an [`ObjectFile`] that can be
//! handed directly to `maccintosh-linker` for final Mach-O binary assembly.

pub mod asm;
pub mod context;
pub mod emit;
pub mod error;
pub mod reg;
pub mod reloc;
pub mod symbol;

pub use context::CodegenCtx;
pub use error::CodegenError;
pub use reloc::{ObjectFile, Relocation, RelocationKind, Section};
pub use symbol::{Symbol, SymbolKind, SymbolTable};
