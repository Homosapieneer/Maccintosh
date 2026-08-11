//! End-to-end integration tests for the full Maccintosh pipeline.
//!
//! These tests drive the full lex -> parse -> codegen -> link sequence through
//! [`Pipeline`] and assert on:
//!
//! * Successful compilation (no diagnostics, binary produced)
//! * Correct Mach-O magic in the output
//! * Specific error conditions surfacing as the right diagnostic kind
//! * Various language features not caught by individual unit tests

use maccintosh_core::{
    diagnostic::DiagnosticKind,
    options::{CompileOptions, OptLevel, OutputKind},
    pipeline::Pipeline,
    CompilationResult,
};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn pipeline_default() -> Pipeline {
    Pipeline::new(CompileOptions::default())
}

fn pipeline_with(output_kind: OutputKind) -> Pipeline {
    let mut opts = CompileOptions::default();
    opts.output_kind = output_kind;
    Pipeline::new(opts)
}

fn compile_ok(src: &str) -> CompilationResult {
    let r = pipeline_default().compile_str(src, None);
    assert!(
        !r.diagnostics.has_errors(),
        "unexpected errors: {:?}",
        r.diagnostics.all()
    );
    r
}

fn compile_err(src: &str) -> CompilationResult {
    let r = pipeline_default().compile_str(src, None);
    assert!(r.diagnostics.has_errors(), "expected errors but got none");
    r
}

fn macho_magic(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[0..4].try_into().unwrap())
}

// ---------------------------------------------------------------------------
// Happy-path: various programs that must compile cleanly
// ---------------------------------------------------------------------------

#[test]
fn compile_minimal_main() {
    let r = compile_ok("fn main() -> void {}");
    let bin = r.binary.unwrap();
    assert_eq!(macho_magic(&bin), 0xFEED_FACF);
}

#[test]
fn compile_return_constant() {
    let r = compile_ok("fn main() -> i32 { return 42; }");
    assert!(r.binary.is_some());
}

#[test]
fn compile_arithmetic() {
    let r = compile_ok("fn main() -> i32 { return 1 + 2 * 3 - 4 / 2; }");
    assert!(r.binary.is_some());
}

#[test]
fn compile_local_variables() {
    let r = compile_ok(
        "fn main() -> i32 {
             let x: i32 = 10;
             let y: i32 = 20;
             return x + y;
         }",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_if_else() {
    let r = compile_ok(
        "fn main() -> i32 {
             let x: i32 = 5;
             if x > 3 { return 1; } else { return 0; }
         }",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_while_loop() {
    let r = compile_ok(
        "fn main() -> i32 {
             let i: i32 = 0;
             while i < 10 { i += 1; }
             return i;
         }",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_for_loop() {
    let r = compile_ok(
        "fn main() -> i32 {
             let s: i32 = 0;
             for let i: i32 = 0; i < 5; i += 1 { s += i; }
             return s;
         }",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_nested_functions() {
    let r = compile_ok(
        "fn add(a: i32, b: i32) -> i32 { return a + b; }
         fn main() -> i32 { return add(3, 4); }",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_recursive_function() {
    let r = compile_ok(
        "fn fib(n: i32) -> i32 {
             if n <= 1 { return n; }
             return fib(n - 1) + fib(n - 2);
         }
         fn main() -> i32 { return fib(10); }",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_extern_call() {
    let r = compile_ok(
        r#"extern fn puts(s: *u8) -> i32;
           fn main() -> void { puts("hello"); }"#,
    );
    // `puts` should appear in the imports list of the object, which the linker
    // keeps as an undefined symbol. The binary should still be produced.
    assert!(r.binary.is_some());
}

#[test]
fn compile_bool_expressions() {
    let r = compile_ok(
        "fn main() -> i32 {
             let t: bool = true;
             let f: bool = false;
             if t && !f { return 1; }
             return 0;
         }",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_comparison_operators() {
    let r = compile_ok(
        "fn main() -> i32 {
             let a: i32 = 5;
             let b: i32 = 10;
             if a < b { return 1; }
             if a <= b { return 1; }
             if b > a { return 1; }
             if b >= a { return 1; }
             if a != b { return 1; }
             return 0;
         }",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_unary_operators() {
    let r = compile_ok(
        "fn main() -> i32 {
             let x: i32 = -5;
             let y: i32 = ~0;
             let b: bool = !false;
             return 0;
         }",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_nested_if_else_chain() {
    let r = compile_ok(
        "fn classify(x: i32) -> i32 {
             if x < 0 { return -1; }
             else if x == 0 { return 0; }
             else { return 1; }
         }
         fn main() -> i32 { return classify(5); }",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_ternary_expression() {
    let r = compile_ok(
        "fn main() -> i32 {
             let x: i32 = 7;
             let y: i32 = x > 5 ? 1 : 0;
             return y;
         }",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_sizeof_expressions() {
    let r = compile_ok(
        "fn main() -> void {
             let s1 = sizeof(i32);
             let s2 = sizeof(i64);
             let s3 = sizeof(bool);
         }",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_multiple_return_paths() {
    let r = compile_ok(
        "fn abs(x: i32) -> i32 {
             if x < 0 { return -x; }
             return x;
         }
         fn main() -> i32 { return abs(-42); }",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_struct_type_declaration() {
    // Structs at the top level should parse and codegen without errors
    // (no code emission needed for type-only items).
    let r = compile_ok(
        "struct Point { x: f64, y: f64 }
         fn main() -> void {}",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_type_alias() {
    let r = compile_ok(
        "type Byte = u8;
         fn main() -> void {}",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_global_variable() {
    let r = compile_ok(
        "global mut counter: i32;
         fn main() -> void {}",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_hex_and_binary_literals() {
    let r = compile_ok(
        "fn main() -> i32 {
             let a: i32 = 0xFF;
             let b: i32 = 0b1010;
             let c: i32 = 0o17;
             return a + b + c;
         }",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_string_literal_local() {
    let r = compile_ok(
        r#"fn main() -> void {
               let s = "hello, world";
           }"#,
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_do_while() {
    let r = compile_ok(
        "fn main() -> i32 {
             let i: i32 = 0;
             do { i += 1; } while i < 5;
             return i;
         }",
    );
    assert!(r.binary.is_some());
}

#[test]
fn compile_loop_with_break() {
    let r = compile_ok(
        "fn main() -> i32 {
             let i: i32 = 0;
             loop { i += 1; if i >= 5 { break; } }
             return i;
         }",
    );
    assert!(r.binary.is_some());
}

// ---------------------------------------------------------------------------
// Error conditions
// ---------------------------------------------------------------------------

#[test]
fn error_undefined_variable() {
    let r = compile_err(
        "fn main() -> i32 { return undefined_var; }",
    );
    // Should be a codegen error (undefined symbol)
    let has_codegen = r.diagnostics.errors().any(|d| {
        matches!(d.kind, DiagnosticKind::Codegen)
    });
    assert!(has_codegen, "expected codegen error, got: {:?}", r.diagnostics.all());
}

#[test]
fn error_no_main_function() {
    let r = compile_err("fn helper() -> void {}");
    let has_link = r.diagnostics.errors().any(|d| {
        matches!(d.kind, DiagnosticKind::Link)
    });
    assert!(has_link, "expected link error for missing main, got: {:?}", r.diagnostics.all());
}

#[test]
fn error_invalid_character() {
    let r = compile_err("fn main() -> void { $ }");
    let has_lex = r.diagnostics.errors().any(|d| {
        matches!(d.kind, DiagnosticKind::Lex)
    });
    assert!(has_lex, "expected lex error, got: {:?}", r.diagnostics.all());
}

#[test]
fn error_malformed_function() {
    let r = compile_err("fn () {}");
    let has_parse = r.diagnostics.errors().any(|d| {
        matches!(d.kind, DiagnosticKind::Parse)
    });
    assert!(has_parse, "expected parse error, got: {:?}", r.diagnostics.all());
}

#[test]
fn error_unterminated_string() {
    let r = compile_err(r#"fn main() -> void { let s = "not closed; }"#);
    assert!(r.diagnostics.has_errors());
}

// ---------------------------------------------------------------------------
// Output modes
// ---------------------------------------------------------------------------

#[test]
fn ast_json_mode_contains_program_fields() {
    let r = pipeline_with(OutputKind::AstJson)
        .compile_str("fn main() -> void {}", None);
    assert!(!r.diagnostics.has_errors());
    let json = r.ast_json.expect("ast_json should be Some");
    assert!(json.contains("items"), "expected 'items' field in AST JSON");
    assert!(json.contains("main"),  "expected function name 'main' in AST JSON");
}

#[test]
fn token_dump_mode_is_valid_json_array() {
    let r = pipeline_with(OutputKind::Tokens)
        .compile_str("fn main() -> void {}", None);
    assert!(!r.diagnostics.has_errors());
    let json = r.tokens_json.expect("tokens_json should be Some");
    assert!(json.trim_start().starts_with('['), "token dump should be a JSON array");
    assert!(json.contains("fn"),   "expected fn token");
    assert!(json.contains("main"), "expected identifier token");
}

#[test]
fn object_mode_produces_non_empty_bytes() {
    let r = pipeline_with(OutputKind::Object)
        .compile_str("fn main() -> void {}", None);
    assert!(!r.diagnostics.has_errors());
    let bytes = r.binary.expect("object mode should produce binary");
    assert!(!bytes.is_empty());
}

// ---------------------------------------------------------------------------
// Binary layout spot-checks
// ---------------------------------------------------------------------------

#[test]
fn output_is_page_aligned() {
    let r = compile_ok("fn main() -> void {}");
    let bin = r.binary.unwrap();
    assert_eq!(bin.len() % 0x1000, 0, "output must be page-aligned");
}

#[test]
fn output_cpu_type_x86_64() {
    let r = compile_ok("fn main() -> void {}");
    let bin = r.binary.unwrap();
    let cpu = u32::from_le_bytes(bin[4..8].try_into().unwrap());
    assert_eq!(cpu, 0x0100_0007);
}

#[test]
fn output_pie_flag_set() {
    let r = compile_ok("fn main() -> void {}");
    let bin = r.binary.unwrap();
    let flags = u32::from_le_bytes(bin[24..28].try_into().unwrap());
    assert!(flags & 0x0020_0000 != 0, "MH_PIE should be set by default");
}

#[test]
fn larger_program_produces_larger_binary() {
    let small = compile_ok("fn main() -> void {}").binary.unwrap();
    let big   = compile_ok(
        "fn a() -> i32 { return 1; }
         fn b() -> i32 { return 2; }
         fn c() -> i32 { return 3; }
         fn main() -> i32 { return a() + b() + c(); }",
    ).binary.unwrap();
    assert!(big.len() >= small.len(),
        "program with more functions should produce >= bytes");
}

// ---------------------------------------------------------------------------
// Span tracking in diagnostics
// ---------------------------------------------------------------------------

#[test]
fn lex_error_has_line_info() {
    let r = pipeline_default().compile_str("fn main() -> void {\n  $\n}", None);
    let err = r.diagnostics.errors().next().expect("expected at least one error");
    if let Some(span) = err.span {
        assert_eq!(span.line, 2, "error should point to line 2");
    }
}
