//! The [`Visitor`] trait for traversing the AST.
//!
//! Implement this trait to write compiler passes that walk the tree.
//! Every `visit_*` method has a default implementation that calls the
//! corresponding `walk_*` function, which recurses into child nodes.
//! Override only the methods you care about; the rest will keep recursing.
//!
//! # Example
//!
//! ```rust
//! use maccintosh_ast::{Visitor, Expr, expr::ExprKind};
//!
//! struct CallCounter(usize);
//!
//! impl Visitor for CallCounter {
//!     fn visit_expr(&mut self, expr: &Expr) {
//!         if matches!(&expr.kind, ExprKind::Call { .. }) {
//!             self.0 += 1;
//!         }
//!         walk_expr(self, expr);
//!     }
//! }
//!
//! pub fn walk_expr<V: Visitor>(v: &mut V, expr: &Expr) {
//!     maccintosh_ast::visitor::walk_expr(v, expr);
//! }
//! ```

use crate::{
    expr::{Expr, ExprKind, FieldInit},
    item::{Item, ItemKind, FnParam, StructField},
    stmt::{Stmt, StmtKind, SwitchCase},
    ty::Ty,
    Program,
};

/// Trait for read-only AST visitors.
///
/// All `visit_*` methods default to the corresponding `walk_*` free function,
/// so you only need to override what you actually need.
pub trait Visitor: Sized {
    fn visit_program(&mut self, program: &Program) {
        walk_program(self, program);
    }

    fn visit_item(&mut self, item: &Item) {
        walk_item(self, item);
    }

    fn visit_stmt(&mut self, stmt: &Stmt) {
        walk_stmt(self, stmt);
    }

    fn visit_expr(&mut self, expr: &Expr) {
        walk_expr(self, expr);
    }

    fn visit_ty(&mut self, _ty: &Ty) {
        // Leaf by default -- types do not recurse in typical passes.
    }

    fn visit_fn_param(&mut self, param: &FnParam) {
        self.visit_ty(&param.ty);
    }

    fn visit_struct_field(&mut self, field: &StructField) {
        self.visit_ty(&field.ty);
    }

    fn visit_field_init(&mut self, init: &FieldInit) {
        self.visit_expr(&init.value);
    }

    fn visit_switch_case(&mut self, case: &SwitchCase) {
        walk_switch_case(self, case);
    }
}

// ---------------------------------------------------------------------------
// walk_* free functions
// ---------------------------------------------------------------------------

pub fn walk_program<V: Visitor>(v: &mut V, program: &Program) {
    for item in &program.items {
        v.visit_item(item);
    }
}

pub fn walk_item<V: Visitor>(v: &mut V, item: &Item) {
    match &item.kind {
        ItemKind::Fn { params, ret_ty, body, .. } => {
            for p in params { v.visit_fn_param(p); }
            v.visit_ty(ret_ty);
            v.visit_stmt(body);
        }
        ItemKind::ExternFn { params, ret_ty, .. } => {
            for p in params { v.visit_fn_param(p); }
            v.visit_ty(ret_ty);
        }
        ItemKind::Struct { fields, .. } => {
            for f in fields { v.visit_struct_field(f); }
        }
        ItemKind::TypeAlias { ty, .. } => {
            v.visit_ty(ty);
        }
        ItemKind::Global { ty, .. } => {
            v.visit_ty(ty);
        }
    }
}

pub fn walk_stmt<V: Visitor>(v: &mut V, stmt: &Stmt) {
    match &stmt.kind {
        StmtKind::Let { ty, init, .. } => {
            if let Some(t) = ty   { v.visit_ty(t); }
            if let Some(e) = init { v.visit_expr(e); }
        }
        StmtKind::Expr(e) => {
            v.visit_expr(e);
        }
        StmtKind::Block(stmts) => {
            for s in stmts { v.visit_stmt(s); }
        }
        StmtKind::If { cond, then_body, else_body } => {
            v.visit_expr(cond);
            v.visit_stmt(then_body);
            if let Some(e) = else_body { v.visit_stmt(e); }
        }
        StmtKind::While { cond, body } => {
            v.visit_expr(cond);
            v.visit_stmt(body);
        }
        StmtKind::For { init, cond, step, body } => {
            if let Some(i) = init { v.visit_stmt(i); }
            if let Some(c) = cond { v.visit_expr(c); }
            if let Some(s) = step { v.visit_expr(s); }
            v.visit_stmt(body);
        }
        StmtKind::Loop(body) => {
            v.visit_stmt(body);
        }
        StmtKind::Return(expr) => {
            if let Some(e) = expr { v.visit_expr(e); }
        }
        StmtKind::DoWhile { body, cond } => {
            v.visit_stmt(body);
            v.visit_expr(cond);
        }
        StmtKind::Switch { expr, cases } => {
            v.visit_expr(expr);
            for c in cases { v.visit_switch_case(c); }
        }
        StmtKind::Break | StmtKind::Continue | StmtKind::Empty => {}
    }
}

pub fn walk_expr<V: Visitor>(v: &mut V, expr: &Expr) {
    match &expr.kind {
        ExprKind::Lit(_) | ExprKind::Ident(_) => {}

        ExprKind::Binary { left, right, .. } => {
            v.visit_expr(left);
            v.visit_expr(right);
        }
        ExprKind::Unary { operand, .. } => {
            v.visit_expr(operand);
        }
        ExprKind::Call { callee, args } => {
            v.visit_expr(callee);
            for a in args { v.visit_expr(a); }
        }
        ExprKind::Index { array, index } => {
            v.visit_expr(array);
            v.visit_expr(index);
        }
        ExprKind::Field { object, .. } => {
            v.visit_expr(object);
        }
        ExprKind::Cast { expr, ty } => {
            v.visit_expr(expr);
            v.visit_ty(ty);
        }
        ExprKind::Ternary { cond, then_expr, else_expr } => {
            v.visit_expr(cond);
            v.visit_expr(then_expr);
            v.visit_expr(else_expr);
        }
        ExprKind::ArrayLit(elems) => {
            for e in elems { v.visit_expr(e); }
        }
        ExprKind::StructLit { fields, .. } => {
            for f in fields { v.visit_field_init(f); }
        }
        ExprKind::SizeOf(ty) => {
            v.visit_ty(ty);
        }
        ExprKind::Paren(inner) => {
            v.visit_expr(inner);
        }
    }
}

pub fn walk_switch_case<V: Visitor>(v: &mut V, case: &SwitchCase) {
    if let Some(val) = &case.value { v.visit_expr(val); }
    for s in &case.body { v.visit_stmt(s); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        expr::{Expr, ExprKind},
        lit::Lit,
        op::BinOp,
        span::Span,
        Program,
        item::Item,
        item::ItemKind,
        stmt::{Stmt, StmtKind},
        ty::{Ty, TyKind, IntSize},
    };

    fn syn() -> Span { Span::synthetic() }

    /// A visitor that counts all integer literal nodes in the tree.
    struct IntLitCounter(usize);

    impl Visitor for IntLitCounter {
        fn visit_expr(&mut self, expr: &Expr) {
            if matches!(&expr.kind, ExprKind::Lit(Lit::Int(_))) {
                self.0 += 1;
            }
            walk_expr(self, expr);
        }
    }

    fn make_add_expr(a: i64, b: i64) -> Expr {
        Expr::new(
            ExprKind::Binary {
                op: BinOp::Add,
                left:  Box::new(Expr::new(ExprKind::Lit(Lit::Int(a)), syn())),
                right: Box::new(Expr::new(ExprKind::Lit(Lit::Int(b)), syn())),
            },
            syn(),
        )
    }

    #[test]
    fn counts_int_literals() {
        let expr = make_add_expr(1, 2);
        let mut counter = IntLitCounter(0);
        counter.visit_expr(&expr);
        assert_eq!(counter.0, 2);
    }

    #[test]
    fn visitor_walks_program() {
        let body = Stmt::new(
            StmtKind::Return(Some(make_add_expr(10, 20))),
            syn(),
        );
        let block = Stmt::new(StmtKind::Block(vec![body]), syn());
        let void_ty = Ty::new(TyKind::Void, syn());
        let item = Item::new(
            ItemKind::Fn {
                name: "main".into(),
                params: vec![],
                ret_ty: void_ty,
                body: block,
                variadic: false,
                is_pub: true,
            },
            syn(),
        );
        let program = Program::new(vec![item], syn());

        let mut counter = IntLitCounter(0);
        counter.visit_program(&program);
        assert_eq!(counter.0, 2);
    }
}
