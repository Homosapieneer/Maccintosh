//! Integration tests for the Maccintosh lexer.
//!
//! These tests drive the full [`Lexer::tokenize`] pipeline on real source
//! strings and assert that the correct token sequence (and errors) come out.

use maccintosh_lexer::{Lexer, TokenKind};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn lex(src: &str) -> Vec<TokenKind> {
    let (tokens, errors) = Lexer::new(src).tokenize();
    assert!(errors.is_empty(), "unexpected lex errors: {:?}", errors);
    tokens.into_iter().map(|t| t.kind).collect()
}

fn lex_kinds_no_eof(src: &str) -> Vec<TokenKind> {
    let mut kinds = lex(src);
    assert_eq!(kinds.last(), Some(&TokenKind::Eof));
    kinds.pop();
    kinds
}

fn lex_errors(src: &str) -> Vec<maccintosh_lexer::LexError> {
    let (_tokens, errors) = Lexer::new(src).tokenize();
    errors
}

// ---------------------------------------------------------------------------
// Keywords
// ---------------------------------------------------------------------------

#[test]
fn lex_all_keywords() {
    let src = "fn extern let mut if else while for do loop break continue \
               return struct type global pub as sizeof switch case default \
               true false null void bool char \
               i8 i16 i32 i64 u8 u16 u32 u64 f32 f64";
    let kinds = lex_kinds_no_eof(src);
    assert!(kinds.contains(&TokenKind::Fn));
    assert!(kinds.contains(&TokenKind::Extern));
    assert!(kinds.contains(&TokenKind::Let));
    assert!(kinds.contains(&TokenKind::Mut));
    assert!(kinds.contains(&TokenKind::If));
    assert!(kinds.contains(&TokenKind::Else));
    assert!(kinds.contains(&TokenKind::While));
    assert!(kinds.contains(&TokenKind::For));
    assert!(kinds.contains(&TokenKind::Do));
    assert!(kinds.contains(&TokenKind::Loop));
    assert!(kinds.contains(&TokenKind::Break));
    assert!(kinds.contains(&TokenKind::Continue));
    assert!(kinds.contains(&TokenKind::Return));
    assert!(kinds.contains(&TokenKind::Struct));
    assert!(kinds.contains(&TokenKind::Type));
    assert!(kinds.contains(&TokenKind::Global));
    assert!(kinds.contains(&TokenKind::Pub));
    assert!(kinds.contains(&TokenKind::As));
    assert!(kinds.contains(&TokenKind::SizeOf));
    assert!(kinds.contains(&TokenKind::True));
    assert!(kinds.contains(&TokenKind::False));
    assert!(kinds.contains(&TokenKind::Null));
    assert!(kinds.contains(&TokenKind::I32));
    assert!(kinds.contains(&TokenKind::F64));
}

// ---------------------------------------------------------------------------
// Numeric literals
// ---------------------------------------------------------------------------

#[test]
fn lex_decimal_integer() {
    assert_eq!(lex_kinds_no_eof("42"), vec![TokenKind::LitInt(42)]);
}

#[test]
fn lex_negative_is_minus_then_int() {
    // The lexer does not produce negative literals; that is the parser's job.
    assert_eq!(
        lex_kinds_no_eof("-1"),
        vec![TokenKind::Minus, TokenKind::LitInt(1)]
    );
}

#[test]
fn lex_unsigned_suffix() {
    assert_eq!(lex_kinds_no_eof("99u"), vec![TokenKind::LitUInt(99)]);
}

#[test]
fn lex_hex_literal() {
    assert_eq!(lex_kinds_no_eof("0xFF"), vec![TokenKind::LitInt(255)]);
}

#[test]
fn lex_binary_literal() {
    assert_eq!(lex_kinds_no_eof("0b1010"), vec![TokenKind::LitInt(10)]);
}

#[test]
fn lex_octal_literal() {
    assert_eq!(lex_kinds_no_eof("0o17"), vec![TokenKind::LitInt(15)]);
}

#[test]
fn lex_float_f64() {
    assert_eq!(lex_kinds_no_eof("3.14"), vec![TokenKind::LitF64(3.14)]);
}

#[test]
fn lex_float_f32() {
    assert_eq!(lex_kinds_no_eof("1.5f"), vec![TokenKind::LitF32(1.5f32)]);
}

#[test]
fn lex_float_scientific() {
    assert_eq!(
        lex_kinds_no_eof("1e3"),
        vec![TokenKind::LitF64(1000.0)]
    );
}

#[test]
fn lex_numeric_underscores() {
    assert_eq!(
        lex_kinds_no_eof("1_000_000"),
        vec![TokenKind::LitInt(1_000_000)]
    );
}

// ---------------------------------------------------------------------------
// String literals
// ---------------------------------------------------------------------------

#[test]
fn lex_simple_string() {
    assert_eq!(
        lex_kinds_no_eof(r#""hello""#),
        vec![TokenKind::LitStr("hello".into())]
    );
}

#[test]
fn lex_string_escape_sequences() {
    assert_eq!(
        lex_kinds_no_eof(r#""\n\t\\\"" "#),
        vec![TokenKind::LitStr("\n\t\\\"".into())]
    );
}

#[test]
fn lex_string_hex_escape() {
    assert_eq!(
        lex_kinds_no_eof(r#""\x41""#), // 'A'
        vec![TokenKind::LitStr("A".into())]
    );
}

#[test]
fn lex_string_unicode_escape() {
    assert_eq!(
        lex_kinds_no_eof(r#""\u{1F600}""#),
        vec![TokenKind::LitStr("\u{1F600}".into())]
    );
}

#[test]
fn lex_unterminated_string_error() {
    let errors = lex_errors("\"not closed");
    assert!(!errors.is_empty());
    assert!(matches!(
        errors[0],
        maccintosh_lexer::LexError::UnterminatedString { .. }
    ));
}

// ---------------------------------------------------------------------------
// Char literals
// ---------------------------------------------------------------------------

#[test]
fn lex_simple_char() {
    assert_eq!(lex_kinds_no_eof("'a'"), vec![TokenKind::LitChar('a')]);
}

#[test]
fn lex_char_newline_escape() {
    assert_eq!(lex_kinds_no_eof(r"'\n'"), vec![TokenKind::LitChar('\n')]);
}

// ---------------------------------------------------------------------------
// Operators and punctuation
// ---------------------------------------------------------------------------

#[test]
fn lex_compound_assign_operators() {
    let src = "+= -= *= /= %= &= |= ^= <<= >>=";
    let kinds = lex_kinds_no_eof(src);
    assert_eq!(kinds, vec![
        TokenKind::PlusEq,
        TokenKind::MinusEq,
        TokenKind::StarEq,
        TokenKind::SlashEq,
        TokenKind::PercentEq,
        TokenKind::AmpEq,
        TokenKind::PipeEq,
        TokenKind::CaretEq,
        TokenKind::LtLtEq,
        TokenKind::GtGtEq,
    ]);
}

#[test]
fn lex_arrow() {
    assert_eq!(lex_kinds_no_eof("->"), vec![TokenKind::Arrow]);
}

#[test]
fn lex_double_colon() {
    assert_eq!(lex_kinds_no_eof("::"), vec![TokenKind::ColonColon]);
}

#[test]
fn lex_ellipsis() {
    assert_eq!(lex_kinds_no_eof("..."), vec![TokenKind::DotDotDot]);
}

// ---------------------------------------------------------------------------
// Comments
// ---------------------------------------------------------------------------

#[test]
fn line_comment_skipped() {
    let kinds = lex_kinds_no_eof("1 // this is a comment\n2");
    assert_eq!(kinds, vec![TokenKind::LitInt(1), TokenKind::LitInt(2)]);
}

#[test]
fn block_comment_skipped() {
    let kinds = lex_kinds_no_eof("1 /* foo\nbar */ 2");
    assert_eq!(kinds, vec![TokenKind::LitInt(1), TokenKind::LitInt(2)]);
}

#[test]
fn unterminated_block_comment_error() {
    let errors = lex_errors("/* never closed");
    assert!(!errors.is_empty());
    assert!(matches!(
        errors[0],
        maccintosh_lexer::LexError::UnterminatedBlockComment { .. }
    ));
}

// ---------------------------------------------------------------------------
// Span tracking
// ---------------------------------------------------------------------------

#[test]
fn span_line_and_col() {
    let src = "fn main";
    let (tokens, _) = Lexer::new(src).tokenize();
    let fn_tok = &tokens[0];
    assert_eq!(fn_tok.span.line, 1);
    assert_eq!(fn_tok.span.col,  1);

    let main_tok = &tokens[1];
    assert_eq!(main_tok.span.line, 1);
    assert_eq!(main_tok.span.col,  4);
}

#[test]
fn span_tracks_newlines() {
    let src = "a\nb";
    let (tokens, _) = Lexer::new(src).tokenize();
    assert_eq!(tokens[0].span.line, 1);
    assert_eq!(tokens[1].span.line, 2);
    assert_eq!(tokens[1].span.col,  1);
}

// ---------------------------------------------------------------------------
// Full snippet
// ---------------------------------------------------------------------------

#[test]
fn lex_function_declaration() {
    let src = "fn add(x: i32, y: i32) -> i32 { return x + y; }";
    let (tokens, errors) = Lexer::new(src).tokenize();
    assert!(errors.is_empty());
    let kinds: Vec<_> = tokens.iter().map(|t| &t.kind).collect();

    assert!(matches!(kinds[0], TokenKind::Fn));
    assert!(matches!(kinds[1], TokenKind::Ident(s) if s == "add"));
    assert!(matches!(kinds[2], TokenKind::LParen));
    // ...spot check the rest
    let last = kinds.last().unwrap();
    assert!(matches!(last, TokenKind::Eof));
}
