//! # maccintosh-linker
//!
//! Assembles one or more [`ObjectFile`]s into a Mach-O 64-bit executable
//! suitable for running on macOS x86-64 (and Rosetta 2 on Apple Silicon).
//!
//! ## Output binary layout
//!
//! ```text
//! +-----------------------------------+
//! | Mach-O header (32 bytes)          |
//! +-----------------------------------+
//! | Load commands                     |
//! |   LC_SEGMENT_64 __TEXT            |
//! |     section __text                |
//! |     section __const               |
//! |   LC_SEGMENT_64 __DATA            |
//! |     section __data                |
//! |     section __bss                 |
//! |   LC_SYMTAB                       |
//! |   LC_DYSYMTAB                     |
//! |   LC_LOAD_DYLINKER                |
//! |   LC_LOAD_DYLIB  (libSystem.B)    |
//! |   LC_MAIN                         |
//! +-----------------------------------+
//! | __TEXT,__text   (machine code)    |
//! | __TEXT,__const  (rodata)          |
//! +-----------------------------------+
//! | __DATA,__data   (initialised)     |
//! | __DATA,__bss    (zero-filled)     |
//! +-----------------------------------+
//! | Symbol table (nlist_64 entries)   |
//! | String table                      |
//! +-----------------------------------+
//! ```
//!
//! ## Usage
//!
//! ```rust,no_run
//! use maccintosh_linker::Linker;
//! use maccintosh_codegen::ObjectFile;
//!
//! let obj = ObjectFile::new(); // produced by CodegenCtx
//! let bytes = Linker::new().link(&[obj]).expect("link failed");
//! std::fs::write("a.out", bytes).unwrap();
//! ```

pub mod error;
pub mod macho;
pub mod linker;
pub mod strtab;
pub mod symtab;

pub use error::LinkerError;
pub use linker::Linker;
