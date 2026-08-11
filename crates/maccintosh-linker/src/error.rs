//! Linker error types.

use thiserror::Error;

/// An error produced during linking.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum LinkerError {
    /// A symbol was referenced but never defined in any object file.
    #[error("undefined symbol: `{name}`")]
    UndefinedSymbol { name: String },

    /// Two object files both export the same symbol name.
    #[error("duplicate symbol: `{name}` defined in multiple objects")]
    DuplicateSymbol { name: String },

    /// The `main` entry point was not found.
    #[error("no `main` function found; add `pub fn main() -> void {{}}` to your source")]
    NoEntryPoint,

    /// A relocation could not be resolved because the target address is too
    /// far away for the chosen relocation type.
    #[error("relocation overflow for symbol `{name}`: displacement {disp} does not fit in i32")]
    RelocationOverflow { name: String, disp: i64 },

    /// A section exceeded the maximum allowed size.
    #[error("section `{section}` is too large ({size} bytes); maximum is {max} bytes")]
    SectionTooLarge { section: String, size: usize, max: usize },

    /// A generic I/O or serialisation error.
    #[error("linker I/O error: {msg}")]
    Io { msg: String },
}

impl LinkerError {
    pub fn io(msg: impl Into<String>) -> Self {
        LinkerError::Io { msg: msg.into() }
    }
}
