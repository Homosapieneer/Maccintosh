//! Symbol table used during code generation.
//!
//! Tracks every name that can appear in an expression: local variables (as
//! frame offsets), global variables, and functions (defined or extern).

use std::collections::HashMap;

/// The kind of a symbol.
#[derive(Debug, Clone, PartialEq)]
pub enum SymbolKind {
    /// A local variable at a fixed frame offset from rbp (negative = below rbp).
    Local { frame_offset: i32 },
    /// A function defined in this compilation unit.
    Function { text_offset: usize },
    /// An extern function (or global) resolved by the linker.
    Extern,
    /// A module-level global variable in the data section.
    Global { data_offset: usize },
}

/// One entry in the symbol table.
#[derive(Debug, Clone)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
}

impl Symbol {
    pub fn local(name: String, frame_offset: i32) -> Self {
        Self { name, kind: SymbolKind::Local { frame_offset } }
    }

    pub fn function(name: String, text_offset: usize) -> Self {
        Self { name, kind: SymbolKind::Function { text_offset } }
    }

    pub fn extern_sym(name: String) -> Self {
        Self { name, kind: SymbolKind::Extern }
    }

    pub fn global(name: String, data_offset: usize) -> Self {
        Self { name, kind: SymbolKind::Global { data_offset } }
    }
}

/// A scoped symbol table with nested scope support.
///
/// Each new block scope pushes a frame; leaving the block pops it.
/// Lookups walk from innermost to outermost scope.
#[derive(Debug, Default, Clone)]
pub struct SymbolTable {
    /// Stack of scopes. Each scope maps name -> Symbol.
    scopes: Vec<HashMap<String, Symbol>>,
}

impl SymbolTable {
    pub fn new() -> Self {
        // Start with the global scope.
        Self { scopes: vec![HashMap::new()] }
    }

    /// Pushes a new (empty) nested scope.
    pub fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    /// Pops the innermost scope. Panics if there is only the global scope.
    pub fn pop_scope(&mut self) {
        assert!(self.scopes.len() > 1, "cannot pop global scope");
        self.scopes.pop();
    }

    /// Inserts a symbol into the current (innermost) scope.
    ///
    /// Returns the previously shadowed symbol, if any.
    pub fn insert(&mut self, sym: Symbol) -> Option<Symbol> {
        let scope = self.scopes.last_mut().expect("at least one scope");
        scope.insert(sym.name.clone(), sym)
    }

    /// Looks up a name, walking from innermost to outermost scope.
    pub fn lookup(&self, name: &str) -> Option<&Symbol> {
        for scope in self.scopes.iter().rev() {
            if let Some(sym) = scope.get(name) {
                return Some(sym);
            }
        }
        None
    }

    /// Returns the number of currently active scopes.
    pub fn depth(&self) -> usize {
        self.scopes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_in_outer_scope() {
        let mut tbl = SymbolTable::new();
        tbl.insert(Symbol::function("main".into(), 0));
        tbl.push_scope();
        assert!(tbl.lookup("main").is_some());
    }

    #[test]
    fn inner_scope_shadows_outer() {
        let mut tbl = SymbolTable::new();
        tbl.insert(Symbol::local("x".into(), -8));
        tbl.push_scope();
        tbl.insert(Symbol::local("x".into(), -16));
        if let Some(sym) = tbl.lookup("x") {
            assert!(matches!(sym.kind, SymbolKind::Local { frame_offset: -16 }));
        } else {
            panic!("symbol not found");
        }
    }

    #[test]
    fn pop_scope_restores_outer() {
        let mut tbl = SymbolTable::new();
        tbl.insert(Symbol::local("x".into(), -8));
        tbl.push_scope();
        tbl.insert(Symbol::local("x".into(), -16));
        tbl.pop_scope();
        if let Some(sym) = tbl.lookup("x") {
            assert!(matches!(sym.kind, SymbolKind::Local { frame_offset: -8 }));
        } else {
            panic!("symbol not found after pop");
        }
    }

    #[test]
    fn missing_symbol_returns_none() {
        let tbl = SymbolTable::new();
        assert!(tbl.lookup("nope").is_none());
    }
}
