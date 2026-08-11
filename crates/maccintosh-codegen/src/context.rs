//! The top-level code generation context.
//!
//! [`CodegenCtx`] takes a fully-parsed [`Program`] and produces an
//! [`ObjectFile`] ready for the linker.

use maccintosh_ast::{item::ItemKind, Program};

use crate::{
    emit::Emitter,
    error::CodegenError,
    reloc::ObjectFile,
    symbol::{Symbol, SymbolTable},
};

type Result<T> = std::result::Result<T, CodegenError>;

/// The root code generation context for one translation unit.
pub struct CodegenCtx {
    obj: ObjectFile,
}

impl CodegenCtx {
    pub fn new() -> Self {
        Self { obj: ObjectFile::new() }
    }

    /// Compiles the entire [`Program`] and returns the resulting [`ObjectFile`].
    ///
    /// Errors from individual items are collected rather than aborting at the
    /// first failure, so the caller sees all problems in one pass.
    pub fn compile(mut self, program: &Program) -> (ObjectFile, Vec<CodegenError>) {
        let mut errors = Vec::new();

        // First pass: register all top-level names so forward references work.
        let mut global_syms = SymbolTable::new();
        for item in &program.items {
            match &item.kind {
                ItemKind::Fn { name, .. } => {
                    global_syms.insert(Symbol::function(name.clone(), 0));
                }
                ItemKind::ExternFn { name, .. } => {
                    global_syms.insert(Symbol::extern_sym(name.clone()));
                    if !self.obj.imports.contains(name) {
                        self.obj.imports.push(name.clone());
                    }
                }
                ItemKind::Global { name, .. } => {
                    global_syms.insert(Symbol::global(name.clone(), self.obj.data.len()));
                    // Reserve 8 bytes in the data section (zero-initialised).
                    self.obj.data.emit(&[0u8; 8]);
                }
                ItemKind::Struct { .. } | ItemKind::TypeAlias { .. } => {
                    // Type-only items: nothing to emit.
                }
            }
        }

        // Second pass: emit code for each function.
        for item in &program.items {
            if let ItemKind::Fn { name, params, body, .. } = &item.kind {
                let mut emitter = Emitter::new(&mut self.obj, global_syms.clone());
                emitter.begin_function(name, params);
                if let Err(e) = emitter.emit_stmt(body) {
                    errors.push(e);
                }
                emitter.end_function();
            }
        }

        (self.obj, errors)
    }
}

impl Default for CodegenCtx {
    fn default() -> Self { Self::new() }
}

// We need SymbolTable to be Clone for the Emitter constructor.
// Add a manual Clone impl in symbol.rs is cleaner, but we derive it here via
// a wrapper because SymbolTable uses HashMap which already implements Clone.
