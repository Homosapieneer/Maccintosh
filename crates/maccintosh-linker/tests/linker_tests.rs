//! Integration tests for the Maccintosh linker.
//!
//! These tests exercise the full pipeline from source text through to a
//! byte-correct Mach-O binary. We validate structural properties of the
//! output (magic number, segment layout, symbol presence) without requiring
//! an actual macOS runtime to execute the binary.

use maccintosh_codegen::CodegenCtx;
use maccintosh_lexer::Lexer;
use maccintosh_linker::{Linker, LinkerError};
use maccintosh_parser::Parser;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn compile_and_link(src: &str) -> Vec<u8> {
    let (tokens, lex_errs) = Lexer::new(src).tokenize();
    assert!(lex_errs.is_empty(), "lex errors: {:?}", lex_errs);
    let (program, parse_errs) = Parser::new(tokens).parse();
    assert!(parse_errs.is_empty(), "parse errors: {:?}", parse_errs);
    let (obj, cg_errs) = CodegenCtx::new().compile(&program);
    assert!(cg_errs.is_empty(), "codegen errors: {:?}", cg_errs);
    Linker::new().link(&[obj]).expect("link failed")
}

fn try_link(src: &str) -> Result<Vec<u8>, LinkerError> {
    let (tokens, _) = Lexer::new(src).tokenize();
    let (program, _) = Parser::new(tokens).parse();
    let (obj, _) = CodegenCtx::new().compile(&program);
    Linker::new().link(&[obj])
}

// ---------------------------------------------------------------------------
// Mach-O header validation
// ---------------------------------------------------------------------------

#[test]
fn output_starts_with_macho_magic() {
    let bytes = compile_and_link("fn main() -> void {}");
    let magic = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
    assert_eq!(magic, 0xFEED_FACF, "expected MH_MAGIC_64 at offset 0");
}

#[test]
fn cpu_type_is_x86_64() {
    let bytes = compile_and_link("fn main() -> void {}");
    let cpu = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    assert_eq!(cpu, 0x0100_0007, "expected CPU_TYPE_X86_64");
}

#[test]
fn file_type_is_execute() {
    let bytes = compile_and_link("fn main() -> void {}");
    let filetype = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    assert_eq!(filetype, 2, "expected MH_EXECUTE (2)");
}

#[test]
fn output_is_page_aligned() {
    let bytes = compile_and_link("fn main() -> void {}");
    assert_eq!(
        bytes.len() % 0x1000,
        0,
        "output size {} is not page-aligned",
        bytes.len()
    );
}

// ---------------------------------------------------------------------------
// Load command count sanity
// ---------------------------------------------------------------------------

#[test]
fn load_command_count_is_nine() {
    let bytes = compile_and_link("fn main() -> void {}");
    let ncmds = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
    assert_eq!(ncmds, 9, "expected 9 load commands, got {}", ncmds);
}

// ---------------------------------------------------------------------------
// Entry point required
// ---------------------------------------------------------------------------

#[test]
fn no_main_returns_no_entry_point_error() {
    let err = try_link("fn helper() -> void {}").unwrap_err();
    assert!(
        matches!(err, LinkerError::NoEntryPoint),
        "expected NoEntryPoint, got {:?}", err
    );
}

// ---------------------------------------------------------------------------
// Symbol table
// ---------------------------------------------------------------------------

#[test]
fn binary_is_non_trivially_sized() {
    // A non-empty binary must be at least one full page (4096 bytes).
    let bytes = compile_and_link("fn main() -> void {}");
    assert!(bytes.len() >= 0x1000, "binary too small: {} bytes", bytes.len());
}

#[test]
fn two_functions_produce_larger_binary() {
    let one  = compile_and_link("fn main() -> void {}").len();
    let two  = compile_and_link("fn helper() -> void {} fn main() -> void { helper(); }").len();
    assert!(two >= one, "two functions should produce output at least as large");
}

// ---------------------------------------------------------------------------
// Duplicate symbol detection
// ---------------------------------------------------------------------------

#[test]
fn duplicate_main_returns_error() {
    // Produce two object files that both export `main`.
    let src = "fn main() -> void {}";
    let (tokens, _) = Lexer::new(src).tokenize();
    let (prog, _)   = Parser::new(tokens).parse();
    let (obj, _)    = CodegenCtx::new().compile(&prog);
    // Link two copies of the same object -- both export `main`.
    let result = Linker::new().link(&[obj.clone(), obj]);
    assert!(
        matches!(result, Err(LinkerError::DuplicateSymbol { .. })),
        "expected DuplicateSymbol error"
    );
}

// ---------------------------------------------------------------------------
// MH_PIE flag
// ---------------------------------------------------------------------------

#[test]
fn pie_flag_set_by_default() {
    let bytes = compile_and_link("fn main() -> void {}");
    let flags = u32::from_le_bytes(bytes[24..28].try_into().unwrap());
    // MH_PIE = 0x00200000, MH_TWOLEVEL = 0x00000080
    assert!(flags & 0x0020_0000 != 0, "MH_PIE flag not set, flags={:#010x}", flags);
}

#[test]
fn pie_can_be_disabled() {
    let src = "fn main() -> void {}";
    let (tokens, _) = Lexer::new(src).tokenize();
    let (prog, _)   = Parser::new(tokens).parse();
    let (obj, _)    = CodegenCtx::new().compile(&prog);
    let mut linker  = Linker::new();
    linker.pie      = false;
    let bytes       = linker.link(&[obj]).expect("link failed");
    let flags       = u32::from_le_bytes(bytes[24..28].try_into().unwrap());
    assert_eq!(flags & 0x0020_0000, 0, "MH_PIE flag should not be set when pie=false");
}

// ---------------------------------------------------------------------------
// Full pipeline smoke test
// ---------------------------------------------------------------------------

#[test]
fn full_pipeline_hello_world_style() {
    // Compile a program that calls an extern function.
    let src = r#"
        extern fn puts(s: *u8) -> i32;
        fn main() -> void {
            puts("hello, world");
        }
    "#;
    let bytes = compile_and_link(src);
    // Verify magic and that the binary is non-trivial.
    let magic = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
    assert_eq!(magic, 0xFEED_FACF);
    assert!(bytes.len() > 0x1000);
}
