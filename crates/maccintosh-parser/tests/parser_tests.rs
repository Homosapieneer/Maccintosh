//! Integration tests for the Maccintosh parser.

use maccintosh_ast::{
    expr::ExprKind,
    item::ItemKind,
    lit::Lit,
    op::BinOp,
    stmt::StmtKind,
    ty::{IntSize, TyKind},
};
use maccintosh_lexer::Lexer;
use maccintosh_parser::Parser;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn parse(src: &str) -> maccintosh_ast::Program {
    let (tokens, lex_errs) = Lexer::new(src).tokenize();
    assert!(lex_errs.is_empty(), "lex errors: {:?}", lex_errs);
    let (program, parse_errs) = Parser::new(tokens).parse();
    assert!(parse_errs.is_empty(), "parse errors: {:?}", parse_errs);
    program
}

// ---------------------------------------------------------------------------
// Items
// ---------------------------------------------------------------------------

#[test]
fn parse_empty_function() {
    let prog = parse("fn foo() -> void {}");
    assert_eq!(prog.items.len(), 1);
    match &prog.items[0].kind {
        ItemKind::Fn { name, params, .. } => {
            assert_eq!(name, "foo");
            assert!(params.is_empty());
        }
        _ => panic!("expected Fn"),
    }
}

#[test]
fn parse_function_with_params() {
    let prog = parse("fn add(x: i32, y: i32) -> i32 { return x + y; }");
    match &prog.items[0].kind {
        ItemKind::Fn { name, params, ret_ty, .. } => {
            assert_eq!(name, "add");
            assert_eq!(params.len(), 2);
            assert_eq!(params[0].name, "x");
            assert_eq!(ret_ty.kind, TyKind::Int(IntSize::I32));
        }
        _ => panic!("expected Fn"),
    }
}

#[test]
fn parse_extern_fn() {
    let prog = parse("extern fn puts(s: *u8) -> i32;");
    match &prog.items[0].kind {
        ItemKind::ExternFn { name, variadic, .. } => {
            assert_eq!(name, "puts");
            assert!(!variadic);
        }
        _ => panic!("expected ExternFn"),
    }
}

#[test]
fn parse_extern_fn_variadic() {
    let prog = parse("extern fn printf(fmt: *u8, ...) -> i32;");
    match &prog.items[0].kind {
        ItemKind::ExternFn { name, variadic, .. } => {
            assert_eq!(name, "printf");
            assert!(variadic);
        }
        _ => panic!("expected ExternFn"),
    }
}

#[test]
fn parse_struct() {
    let prog = parse("struct Point { x: f64, y: f64 }");
    match &prog.items[0].kind {
        ItemKind::Struct { name, fields, .. } => {
            assert_eq!(name, "Point");
            assert_eq!(fields.len(), 2);
            assert_eq!(fields[0].name, "x");
        }
        _ => panic!("expected Struct"),
    }
}

#[test]
fn parse_type_alias() {
    let prog = parse("type Byte = u8;");
    match &prog.items[0].kind {
        ItemKind::TypeAlias { name, ty, .. } => {
            assert_eq!(name, "Byte");
            assert_eq!(ty.kind, TyKind::UInt(IntSize::I8));
        }
        _ => panic!("expected TypeAlias"),
    }
}

#[test]
fn parse_global() {
    let prog = parse("global mut counter: i32;");
    match &prog.items[0].kind {
        ItemKind::Global { name, mutable, .. } => {
            assert_eq!(name, "counter");
            assert!(mutable);
        }
        _ => panic!("expected Global"),
    }
}

#[test]
fn parse_pub_function() {
    let prog = parse("pub fn greet() -> void {}");
    match &prog.items[0].kind {
        ItemKind::Fn { name, is_pub, .. } => {
            assert_eq!(name, "greet");
            assert!(is_pub);
        }
        _ => panic!("expected Fn"),
    }
}

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[test]
fn parse_pointer_type() {
    let prog = parse("fn f(p: *i32) -> void {}");
    match &prog.items[0].kind {
        ItemKind::Fn { params, .. } => {
            assert!(matches!(params[0].ty.kind, TyKind::Ptr(_)));
        }
        _ => panic!(),
    }
}

#[test]
fn parse_array_type() {
    let prog = parse("fn f(a: [i32; 4]) -> void {}");
    match &prog.items[0].kind {
        ItemKind::Fn { params, .. } => {
            assert!(matches!(params[0].ty.kind, TyKind::Array(_, 4)));
        }
        _ => panic!(),
    }
}

#[test]
fn parse_fn_ptr_type() {
    let prog = parse("fn f(cb: fn(i32) -> i32) -> void {}");
    match &prog.items[0].kind {
        ItemKind::Fn { params, .. } => {
            assert!(matches!(params[0].ty.kind, TyKind::FnPtr { .. }));
        }
        _ => panic!(),
    }
}

// ---------------------------------------------------------------------------
// Statements
// ---------------------------------------------------------------------------

#[test]
fn parse_let_with_init() {
    let prog = parse("fn f() -> void { let x: i32 = 42; }");
    match &prog.items[0].kind {
        ItemKind::Fn { body, .. } => match &body.kind {
            StmtKind::Block(stmts) => match &stmts[0].kind {
                StmtKind::Let { name, init, .. } => {
                    assert_eq!(name, "x");
                    assert!(init.is_some());
                }
                _ => panic!(),
            },
            _ => panic!(),
        },
        _ => panic!(),
    }
}

#[test]
fn parse_if_else() {
    let prog = parse("fn f() -> void { if x { return 1; } else { return 0; } }");
    match &prog.items[0].kind {
        ItemKind::Fn { body, .. } => match &body.kind {
            StmtKind::Block(stmts) => match &stmts[0].kind {
                StmtKind::If { else_body, .. } => assert!(else_body.is_some()),
                _ => panic!(),
            },
            _ => panic!(),
        },
        _ => panic!(),
    }
}

#[test]
fn parse_while_loop() {
    let prog = parse("fn f() -> void { while x > 0 { x -= 1; } }");
    match &prog.items[0].kind {
        ItemKind::Fn { body, .. } => match &body.kind {
            StmtKind::Block(stmts) => assert!(matches!(stmts[0].kind, StmtKind::While { .. })),
            _ => panic!(),
        },
        _ => panic!(),
    }
}

#[test]
fn parse_break_continue() {
    let prog = parse("fn f() -> void { while true { break; continue; } }");
    match &prog.items[0].kind {
        ItemKind::Fn { body, .. } => match &body.kind {
            StmtKind::Block(stmts) => match &stmts[0].kind {
                StmtKind::While { body, .. } => match &body.kind {
                    StmtKind::Block(inner) => {
                        assert!(matches!(inner[0].kind, StmtKind::Break));
                        assert!(matches!(inner[1].kind, StmtKind::Continue));
                    }
                    _ => panic!(),
                },
                _ => panic!(),
            },
            _ => panic!(),
        },
        _ => panic!(),
    }
}

// ---------------------------------------------------------------------------
// Expressions
// ---------------------------------------------------------------------------

#[test]
fn parse_binary_arithmetic() {
    let prog = parse("fn f() -> i32 { return 1 + 2 * 3; }");
    match &prog.items[0].kind {
        ItemKind::Fn { body, .. } => match &body.kind {
            StmtKind::Block(stmts) => match &stmts[0].kind {
                StmtKind::Return(Some(expr)) => match &expr.kind {
                    // 1 + (2*3)  -- mul binds tighter
                    ExprKind::Binary { op: BinOp::Add, right, .. } => {
                        assert!(matches!(right.kind, ExprKind::Binary { op: BinOp::Mul, .. }));
                    }
                    _ => panic!("expected Add at top"),
                },
                _ => panic!(),
            },
            _ => panic!(),
        },
        _ => panic!(),
    }
}

#[test]
fn parse_comparison_chain() {
    let prog = parse("fn f() -> bool { return x == y; }");
    match &prog.items[0].kind {
        ItemKind::Fn { body, .. } => match &body.kind {
            StmtKind::Block(stmts) => match &stmts[0].kind {
                StmtKind::Return(Some(expr)) => {
                    assert!(matches!(expr.kind, ExprKind::Binary { op: BinOp::Eq, .. }));
                }
                _ => panic!(),
            },
            _ => panic!(),
        },
        _ => panic!(),
    }
}

#[test]
fn parse_function_call() {
    let prog = parse("fn f() -> void { printf(\"%d\", 42); }");
    match &prog.items[0].kind {
        ItemKind::Fn { body, .. } => match &body.kind {
            StmtKind::Block(stmts) => match &stmts[0].kind {
                StmtKind::Expr(expr) => {
                    assert!(matches!(expr.kind, ExprKind::Call { .. }));
                }
                _ => panic!(),
            },
            _ => panic!(),
        },
        _ => panic!(),
    }
}

#[test]
fn parse_array_index() {
    let prog = parse("fn f() -> void { let v = arr[0]; }");
    match &prog.items[0].kind {
        ItemKind::Fn { body, .. } => match &body.kind {
            StmtKind::Block(stmts) => match &stmts[0].kind {
                StmtKind::Let { init: Some(expr), .. } => {
                    assert!(matches!(expr.kind, ExprKind::Index { .. }));
                }
                _ => panic!(),
            },
            _ => panic!(),
        },
        _ => panic!(),
    }
}

#[test]
fn parse_cast_expr() {
    let prog = parse("fn f() -> void { let v = x as i64; }");
    match &prog.items[0].kind {
        ItemKind::Fn { body, .. } => match &body.kind {
            StmtKind::Block(stmts) => match &stmts[0].kind {
                StmtKind::Let { init: Some(expr), .. } => {
                    assert!(matches!(expr.kind, ExprKind::Cast { .. }));
                }
                _ => panic!(),
            },
            _ => panic!(),
        },
        _ => panic!(),
    }
}

#[test]
fn parse_sizeof_expr() {
    let prog = parse("fn f() -> void { let s = sizeof(i32); }");
    match &prog.items[0].kind {
        ItemKind::Fn { body, .. } => match &body.kind {
            StmtKind::Block(stmts) => match &stmts[0].kind {
                StmtKind::Let { init: Some(expr), .. } => {
                    assert!(matches!(expr.kind, ExprKind::SizeOf(_)));
                }
                _ => panic!(),
            },
            _ => panic!(),
        },
        _ => panic!(),
    }
}

#[test]
fn parse_ternary_expr() {
    let prog = parse("fn f() -> i32 { return x > 0 ? x : 0; }");
    match &prog.items[0].kind {
        ItemKind::Fn { body, .. } => match &body.kind {
            StmtKind::Block(stmts) => match &stmts[0].kind {
                StmtKind::Return(Some(expr)) => {
                    assert!(matches!(expr.kind, ExprKind::Ternary { .. }));
                }
                _ => panic!(),
            },
            _ => panic!(),
        },
        _ => panic!(),
    }
}

// ---------------------------------------------------------------------------
// Error recovery
// ---------------------------------------------------------------------------

#[test]
fn parse_error_recovery_continues_past_bad_stmt() {
    // The `????` is an unexpected expression; the parser should recover and
    // still parse the second function.
    let src = "fn bad() -> void { ????; } fn good() -> void {}";
    let (tokens, _) = Lexer::new(src).tokenize();
    let (program, errors) = Parser::new(tokens).parse();
    assert!(!errors.is_empty(), "expected at least one error");
    // The second (good) function should still be in the program.
    assert!(program.items.iter().any(|i| i.name() == Some("good")));
}
