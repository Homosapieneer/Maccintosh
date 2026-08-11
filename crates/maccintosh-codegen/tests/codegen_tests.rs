//! Integration tests for the Maccintosh code generator.
//!
//! These tests exercise the full pipeline: source -> lex -> parse -> codegen.
//! We assert on the structure of the produced ObjectFile rather than on exact
//! byte sequences (which would be fragile against minor encoding tweaks).

use maccintosh_codegen::CodegenCtx;
use maccintosh_lexer::Lexer;
use maccintosh_parser::Parser;

fn compile(src: &str) -> maccintosh_codegen::ObjectFile {
    let (tokens, lex_errs) = Lexer::new(src).tokenize();
    assert!(lex_errs.is_empty(), "lex errors: {:?}", lex_errs);
    let (program, parse_errs) = Parser::new(tokens).parse();
    assert!(parse_errs.is_empty(), "parse errors: {:?}", parse_errs);
    let (obj, codegen_errs) = CodegenCtx::new().compile(&program);
    assert!(codegen_errs.is_empty(), "codegen errors: {:?}", codegen_errs);
    obj
}

// ---------------------------------------------------------------------------
// Basic sanity
// ---------------------------------------------------------------------------

#[test]
fn empty_function_produces_text_bytes() {
    let obj = compile("fn empty() -> void {}");
    assert!(!obj.text.is_empty(), "expected non-empty text section");
}

#[test]
fn function_exported_by_name() {
    let obj = compile("fn my_func() -> void {}");
    assert!(
        obj.exports.iter().any(|e| e.name == "my_func"),
        "my_func not in exports: {:?}", obj.exports.iter().map(|e| &e.name).collect::<Vec<_>>()
    );
}

#[test]
fn multiple_functions_all_exported() {
    let obj = compile("fn a() -> void {} fn b() -> void {} fn c() -> void {}");
    for name in ["a", "b", "c"] {
        assert!(obj.exports.iter().any(|e| e.name == name), "{} not exported", name);
    }
}

#[test]
fn extern_fn_added_to_imports() {
    let obj = compile("extern fn puts(s: *u8) -> i32; fn main() -> void {}");
    assert!(obj.imports.contains(&"puts".to_string()), "puts not in imports: {:?}", obj.imports);
}

// ---------------------------------------------------------------------------
// Text section grows with complexity
// ---------------------------------------------------------------------------

#[test]
fn function_with_return_larger_than_empty() {
    let empty_size = compile("fn f() -> void {}").text.len();
    let ret_size   = compile("fn f() -> i32 { return 42; }").text.len();
    assert!(ret_size >= empty_size, "function with return should have >= bytes");
}

#[test]
fn function_with_if_larger_than_plain() {
    let plain_size = compile("fn f() -> i32 { return 0; }").text.len();
    let if_size    = compile("fn f() -> i32 { if x { return 1; } return 0; }").text.len();
    assert!(if_size > plain_size);
}

// ---------------------------------------------------------------------------
// Relocation entries
// ---------------------------------------------------------------------------

#[test]
fn call_to_extern_emits_relocation() {
    let obj = compile("extern fn puts(s: *u8) -> i32; fn main() -> void { puts(null); }");
    let has_puts_reloc = obj.text.relocs.iter().any(|r| r.symbol == "puts");
    assert!(has_puts_reloc, "expected a relocation for puts, got: {:?}",
        obj.text.relocs.iter().map(|r| &r.symbol).collect::<Vec<_>>());
}

#[test]
fn string_literal_emits_rodata_and_relocation() {
    let obj = compile(r#"fn f() -> void { let s = "hello"; }"#);
    assert!(!obj.rodata.is_empty(), "expected rodata for string literal");
    let has_rip_reloc = !obj.text.relocs.is_empty();
    assert!(has_rip_reloc, "expected RIP-relative relocation for string");
}

// ---------------------------------------------------------------------------
// Stack frame & locals
// ---------------------------------------------------------------------------

#[test]
fn local_variable_does_not_error() {
    let _ = compile("fn f() -> void { let x: i32 = 10; }");
}

#[test]
fn multiple_locals_do_not_error() {
    let _ = compile("fn f() -> void { let a: i32 = 1; let b: i32 = 2; let c: i32 = 3; }");
}

// ---------------------------------------------------------------------------
// Arithmetic & operators
// ---------------------------------------------------------------------------

#[test]
fn arithmetic_expression_does_not_error() {
    let _ = compile("fn f() -> i32 { return 1 + 2 * 3 - 4; }");
}

#[test]
fn comparison_does_not_error() {
    let _ = compile("fn f() -> bool { return 1 < 2; }");
}

#[test]
fn unary_neg_does_not_error() {
    let _ = compile("fn f() -> i32 { return -42; }");
}

// ---------------------------------------------------------------------------
// Control flow
// ---------------------------------------------------------------------------

#[test]
fn while_loop_does_not_error() {
    let _ = compile("fn f() -> void { while true { break; } }");
}

#[test]
fn if_else_does_not_error() {
    let _ = compile("fn f(x: i32) -> i32 { if x { return 1; } else { return 0; } }");
}

#[test]
fn sizeof_expr_does_not_error() {
    let _ = compile("fn f() -> void { let s = sizeof(i32); }");
}
