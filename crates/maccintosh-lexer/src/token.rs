//! Token types.
//!
//! [`TokenKind`] is an exhaustive enumeration of every token the lexer can
//! produce. [`Token`] bundles a `TokenKind` with the source [`Span`] that
//! produced it.

use maccintosh_ast::Span;
use std::fmt;

/// A single lexed token.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

impl Token {
    pub fn new(kind: TokenKind, span: Span) -> Self {
        Self { kind, span }
    }

    /// Returns `true` if this token is the end-of-file sentinel.
    pub fn is_eof(&self) -> bool {
        self.kind == TokenKind::Eof
    }
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} @ {}", self.kind, self.span)
    }
}

/// Every distinct token kind that MacC source can contain.
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // -----------------------------------------------------------------------
    // Literals
    // -----------------------------------------------------------------------
    /// An integer literal: `42`, `0xFF`, `0b1010`, `0o77`
    LitInt(i64),
    /// An unsigned integer literal (suffix `u`): `42u`
    LitUInt(u64),
    /// A 32-bit float literal (suffix `f`): `1.5f`
    LitF32(f32),
    /// A 64-bit float literal: `3.14`
    LitF64(f64),
    /// A boolean literal: `true` / `false`
    LitBool(bool),
    /// A string literal: `"hello\n"`
    LitStr(String),
    /// A character literal: `'a'`
    LitChar(char),

    // -----------------------------------------------------------------------
    // Identifiers
    // -----------------------------------------------------------------------
    /// A user-defined identifier.
    Ident(String),

    // -----------------------------------------------------------------------
    // Keywords
    // -----------------------------------------------------------------------
    As,
    Bool,
    Break,
    Case,
    Char,
    Continue,
    Default,
    Do,
    Else,
    Extern,
    F32,
    F64,
    False,
    Fn,
    For,
    Global,
    I8,
    I16,
    I32,
    I64,
    If,
    Let,
    Loop,
    Mut,
    Null,
    Pub,
    Return,
    SizeOf,
    Struct,
    Switch,
    True,
    Type,
    U8,
    U16,
    U32,
    U64,
    Void,
    While,

    // -----------------------------------------------------------------------
    // Punctuation
    // -----------------------------------------------------------------------
    LParen,       // (
    RParen,       // )
    LBrace,       // {
    RBrace,       // }
    LBracket,     // [
    RBracket,     // ]
    Semicolon,    // ;
    Comma,        // ,
    Dot,          // .
    DotDotDot,    // ...
    Arrow,        // ->
    Colon,        // :
    ColonColon,   // ::
    Question,     // ?
    At,           // @
    Hash,         // #
    Tilde,        // ~

    // -----------------------------------------------------------------------
    // Operators (single)
    // -----------------------------------------------------------------------
    Eq,           // =
    Bang,         // !
    Lt,           // <
    Gt,           // >
    Plus,         // +
    Minus,        // -
    Star,         // *
    Slash,        // /
    Percent,      // %
    Amp,          // &
    Pipe,         // |
    Caret,        // ^

    // -----------------------------------------------------------------------
    // Operators (double)
    // -----------------------------------------------------------------------
    EqEq,         // ==
    BangEq,       // !=
    LtEq,         // <=
    GtEq,         // >=
    LtLt,         // <<
    GtGt,         // >>
    AmpAmp,       // &&
    PipePipe,     // ||
    PlusPlus,     // ++
    MinusMinus,   // --

    // -----------------------------------------------------------------------
    // Compound assignment
    // -----------------------------------------------------------------------
    PlusEq,       // +=
    MinusEq,      // -=
    StarEq,       // *=
    SlashEq,      // /=
    PercentEq,    // %=
    AmpEq,        // &=
    PipeEq,       // |=
    CaretEq,      // ^=
    LtLtEq,       // <<=
    GtGtEq,       // >>=

    // -----------------------------------------------------------------------
    // Special
    // -----------------------------------------------------------------------
    /// End-of-file sentinel. Always the last token in any stream.
    Eof,
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenKind::LitInt(v)    => write!(f, "{}", v),
            TokenKind::LitUInt(v)   => write!(f, "{}u", v),
            TokenKind::LitF32(v)    => write!(f, "{}f", v),
            TokenKind::LitF64(v)    => write!(f, "{}", v),
            TokenKind::LitBool(v)   => write!(f, "{}", v),
            TokenKind::LitStr(v)    => write!(f, "\"{}\"", v.escape_default()),
            TokenKind::LitChar(v)   => write!(f, "'{}'", v.escape_default()),
            TokenKind::Ident(v)     => write!(f, "{}", v),
            TokenKind::Eof          => write!(f, "<eof>"),
            // Keywords -- just show the source spelling
            TokenKind::As        => write!(f, "as"),
            TokenKind::Bool      => write!(f, "bool"),
            TokenKind::Break     => write!(f, "break"),
            TokenKind::Case      => write!(f, "case"),
            TokenKind::Char      => write!(f, "char"),
            TokenKind::Continue  => write!(f, "continue"),
            TokenKind::Default   => write!(f, "default"),
            TokenKind::Do        => write!(f, "do"),
            TokenKind::Else      => write!(f, "else"),
            TokenKind::Extern    => write!(f, "extern"),
            TokenKind::F32       => write!(f, "f32"),
            TokenKind::F64       => write!(f, "f64"),
            TokenKind::False     => write!(f, "false"),
            TokenKind::Fn        => write!(f, "fn"),
            TokenKind::For       => write!(f, "for"),
            TokenKind::Global    => write!(f, "global"),
            TokenKind::I8        => write!(f, "i8"),
            TokenKind::I16       => write!(f, "i16"),
            TokenKind::I32       => write!(f, "i32"),
            TokenKind::I64       => write!(f, "i64"),
            TokenKind::If        => write!(f, "if"),
            TokenKind::Let       => write!(f, "let"),
            TokenKind::Loop      => write!(f, "loop"),
            TokenKind::Mut       => write!(f, "mut"),
            TokenKind::Null      => write!(f, "null"),
            TokenKind::Pub       => write!(f, "pub"),
            TokenKind::Return    => write!(f, "return"),
            TokenKind::SizeOf    => write!(f, "sizeof"),
            TokenKind::Struct    => write!(f, "struct"),
            TokenKind::Switch    => write!(f, "switch"),
            TokenKind::True      => write!(f, "true"),
            TokenKind::Type      => write!(f, "type"),
            TokenKind::U8        => write!(f, "u8"),
            TokenKind::U16       => write!(f, "u16"),
            TokenKind::U32       => write!(f, "u32"),
            TokenKind::U64       => write!(f, "u64"),
            TokenKind::Void      => write!(f, "void"),
            TokenKind::While     => write!(f, "while"),
            // Punctuation
            TokenKind::LParen     => write!(f, "("),
            TokenKind::RParen     => write!(f, ")"),
            TokenKind::LBrace     => write!(f, "{{"),
            TokenKind::RBrace     => write!(f, "}}"),
            TokenKind::LBracket   => write!(f, "["),
            TokenKind::RBracket   => write!(f, "]"),
            TokenKind::Semicolon  => write!(f, ";"),
            TokenKind::Comma      => write!(f, ","),
            TokenKind::Dot        => write!(f, "."),
            TokenKind::DotDotDot  => write!(f, "..."),
            TokenKind::Arrow      => write!(f, "->"),
            TokenKind::Colon      => write!(f, ":"),
            TokenKind::ColonColon => write!(f, "::"),
            TokenKind::Question   => write!(f, "?"),
            TokenKind::At         => write!(f, "@"),
            TokenKind::Hash       => write!(f, "#"),
            TokenKind::Tilde      => write!(f, "~"),
            TokenKind::Eq         => write!(f, "="),
            TokenKind::Bang       => write!(f, "!"),
            TokenKind::Lt         => write!(f, "<"),
            TokenKind::Gt         => write!(f, ">"),
            TokenKind::Plus       => write!(f, "+"),
            TokenKind::Minus      => write!(f, "-"),
            TokenKind::Star       => write!(f, "*"),
            TokenKind::Slash      => write!(f, "/"),
            TokenKind::Percent    => write!(f, "%"),
            TokenKind::Amp        => write!(f, "&"),
            TokenKind::Pipe       => write!(f, "|"),
            TokenKind::Caret      => write!(f, "^"),
            TokenKind::EqEq       => write!(f, "=="),
            TokenKind::BangEq     => write!(f, "!="),
            TokenKind::LtEq       => write!(f, "<="),
            TokenKind::GtEq       => write!(f, ">="),
            TokenKind::LtLt       => write!(f, "<<"),
            TokenKind::GtGt       => write!(f, ">>"),
            TokenKind::AmpAmp     => write!(f, "&&"),
            TokenKind::PipePipe   => write!(f, "||"),
            TokenKind::PlusPlus   => write!(f, "++"),
            TokenKind::MinusMinus => write!(f, "--"),
            TokenKind::PlusEq     => write!(f, "+="),
            TokenKind::MinusEq    => write!(f, "-="),
            TokenKind::StarEq     => write!(f, "*="),
            TokenKind::SlashEq    => write!(f, "/="),
            TokenKind::PercentEq  => write!(f, "%="),
            TokenKind::AmpEq      => write!(f, "&="),
            TokenKind::PipeEq     => write!(f, "|="),
            TokenKind::CaretEq    => write!(f, "^="),
            TokenKind::LtLtEq     => write!(f, "<<="),
            TokenKind::GtGtEq     => write!(f, ">>="),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maccintosh_ast::Span;

    fn syn() -> Span { Span::synthetic() }

    #[test]
    fn eof_is_eof() {
        let t = Token::new(TokenKind::Eof, syn());
        assert!(t.is_eof());
    }

    #[test]
    fn non_eof_is_not_eof() {
        let t = Token::new(TokenKind::LitInt(1), syn());
        assert!(!t.is_eof());
    }

    #[test]
    fn display_keyword() {
        assert_eq!(TokenKind::Fn.to_string(), "fn");
        assert_eq!(TokenKind::Return.to_string(), "return");
    }

    #[test]
    fn display_operator() {
        assert_eq!(TokenKind::LtLtEq.to_string(), "<<=");
        assert_eq!(TokenKind::PipePipe.to_string(), "||");
    }
}
