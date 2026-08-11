//! Top-level item (declaration) nodes.
//!
//! Items are the things that can appear at the top level of a `.macc` file:
//! function definitions, extern function declarations, struct definitions,
//! type aliases, and global variable declarations.

use crate::{Span, Stmt, Ty};
use serde::{Deserialize, Serialize};

/// A top-level item with its source span.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub kind: ItemKind,
    pub span: Span,
}

impl Item {
    pub fn new(kind: ItemKind, span: Span) -> Self {
        Self { kind, span }
    }

    /// Returns the name of this item, if it has one.
    pub fn name(&self) -> Option<&str> {
        match &self.kind {
            ItemKind::Fn { name, .. }      => Some(name),
            ItemKind::ExternFn { name, .. } => Some(name),
            ItemKind::Struct { name, .. }   => Some(name),
            ItemKind::TypeAlias { name, .. } => Some(name),
            ItemKind::Global { name, .. }   => Some(name),
        }
    }
}

/// All forms a top-level item can take.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ItemKind {
    /// A function definition: `fn foo(x: i32) -> i32 { ... }`
    Fn {
        name:     String,
        params:   Vec<FnParam>,
        ret_ty:   Ty,
        body:     Stmt,   // always StmtKind::Block
        variadic: bool,   // `fn foo(...)` -- only valid with extern
        is_pub:   bool,
    },

    /// An extern function declaration: `extern fn puts(s: *u8) -> i32;`
    ExternFn {
        name:     String,
        params:   Vec<FnParam>,
        ret_ty:   Ty,
        variadic: bool,
    },

    /// A struct definition: `struct Point { x: f64, y: f64 }`
    Struct {
        name:   String,
        fields: Vec<StructField>,
        is_pub: bool,
    },

    /// A type alias: `type Byte = u8;`
    TypeAlias {
        name:   String,
        ty:     Ty,
        is_pub: bool,
    },

    /// A global (module-level) variable: `global mut counter: i32 = 0;`
    Global {
        name:    String,
        ty:      Ty,
        mutable: bool,
        is_pub:  bool,
    },
}

/// A parameter in a function signature.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FnParam {
    pub name: String,
    pub ty:   Ty,
    pub span: Span,
}

impl FnParam {
    pub fn new(name: String, ty: Ty, span: Span) -> Self {
        Self { name, ty, span }
    }
}

/// One field in a struct definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StructField {
    pub name:   String,
    pub ty:     Ty,
    pub is_pub: bool,
    pub span:   Span,
}

impl StructField {
    pub fn new(name: String, ty: Ty, is_pub: bool, span: Span) -> Self {
        Self { name, ty, is_pub, span }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ty::{Ty, TyKind, IntSize}, span::Span, stmt::{Stmt, StmtKind}};

    fn syn() -> Span { Span::synthetic() }
    fn i32_ty() -> Ty { Ty::new(TyKind::Int(IntSize::I32), syn()) }
    fn void_ty() -> Ty { Ty::new(TyKind::Void, syn()) }

    #[test]
    fn fn_item_name() {
        let body = Stmt::new(StmtKind::Block(vec![]), syn());
        let item = Item::new(
            ItemKind::Fn {
                name: "main".into(),
                params: vec![],
                ret_ty: void_ty(),
                body,
                variadic: false,
                is_pub: true,
            },
            syn(),
        );
        assert_eq!(item.name(), Some("main"));
    }

    #[test]
    fn struct_item_name() {
        let item = Item::new(
            ItemKind::Struct {
                name: "Vec2".into(),
                fields: vec![
                    StructField::new("x".into(), i32_ty(), true, syn()),
                    StructField::new("y".into(), i32_ty(), true, syn()),
                ],
                is_pub: true,
            },
            syn(),
        );
        assert_eq!(item.name(), Some("Vec2"));
    }
}
