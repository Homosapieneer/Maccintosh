//! # maccintosh-lexer
//!
//! Tokenizer for the MacC source language.
//!
//! Converts a raw UTF-8 source string into a flat [`Vec<Token>`] with full
//! span information. The lexer is intentionally separate from the parser so
//! that IDE tooling (syntax highlighting, hover) can drive it independently.
//!
//! ## Error handling
//!
//! Lexer errors are collected and returned alongside any tokens that could
//! be produced. This lets the parser continue and gather more diagnostics
//! rather than aborting at the first bad character.
//!
//! ## Usage
//!
//! ```rust
//! use maccintosh_lexer::Lexer;
//!
//! let src = "fn main() -> void { return 0; }";
//! let (tokens, errors) = Lexer::new(src).tokenize();
//! assert!(errors.is_empty());
//! ```

pub mod error;
pub mod token;

pub use error::LexError;
pub use token::{Token, TokenKind};

use maccintosh_ast::Span;

/// The main lexer struct.
///
/// Created with [`Lexer::new`] and consumed by [`Lexer::tokenize`].
pub struct Lexer<'src> {
    src:    &'src str,
    /// Byte position of the current character.
    pos:    usize,
    /// 1-based line counter.
    line:   u32,
    /// 1-based column counter (byte column within the current line).
    col:    u32,
}

impl<'src> Lexer<'src> {
    /// Creates a new lexer for the given source text.
    pub fn new(src: &'src str) -> Self {
        Self { src, pos: 0, line: 1, col: 1 }
    }

    /// Runs the lexer to completion.
    ///
    /// Returns a tuple of `(tokens, errors)`. Even when errors are non-empty,
    /// the token stream may be partial but useful for further phases.
    pub fn tokenize(mut self) -> (Vec<Token>, Vec<LexError>) {
        let mut tokens = Vec::new();
        let mut errors = Vec::new();

        loop {
            self.skip_whitespace_and_comments(&mut errors);

            if self.pos >= self.src.len() {
                let span = Span::new(self.pos, self.pos, self.line, self.col);
                tokens.push(Token::new(TokenKind::Eof, span));
                break;
            }

            match self.next_token() {
                Ok(tok)  => tokens.push(tok),
                Err(err) => {
                    errors.push(err);
                    // Advance past the offending character to avoid an infinite loop.
                    self.advance();
                }
            }
        }

        (tokens, errors)
    }

    // -----------------------------------------------------------------------
    // Internal helpers
    // -----------------------------------------------------------------------

    /// Returns the byte at `pos`, or `\0` if at end-of-file.
    fn current(&self) -> u8 {
        self.src.as_bytes().get(self.pos).copied().unwrap_or(0)
    }

    /// Returns the byte at `pos + 1`, or `\0` if past end-of-file.
    fn peek(&self) -> u8 {
        self.src.as_bytes().get(self.pos + 1).copied().unwrap_or(0)
    }

    /// Returns the byte at `pos + n`, or `\0`.
    fn peek_n(&self, n: usize) -> u8 {
        self.src.as_bytes().get(self.pos + n).copied().unwrap_or(0)
    }

    /// Advances `pos` by one byte and updates line/col tracking.
    fn advance(&mut self) -> u8 {
        let b = self.current();
        self.pos += 1;
        if b == b'\n' {
            self.line += 1;
            self.col   = 1;
        } else {
            self.col += 1;
        }
        b
    }

    /// Returns `true` and advances if the current byte equals `expected`.
    fn eat(&mut self, expected: u8) -> bool {
        if self.current() == expected {
            self.advance();
            true
        } else {
            false
        }
    }

    /// Returns the current source position as a [`Span`] start descriptor.
    fn mark(&self) -> (usize, u32, u32) {
        (self.pos, self.line, self.col)
    }

    /// Builds a [`Span`] from a previously recorded `mark()` call.
    fn span_from(&self, (start, line, col): (usize, u32, u32)) -> Span {
        Span::new(start, self.pos, line, col)
    }

    /// Skips ASCII whitespace and both `//` line comments and `/* */` block
    /// comments. Unterminated block comments append an error.
    fn skip_whitespace_and_comments(&mut self, errors: &mut Vec<LexError>) {
        loop {
            // Whitespace
            while self.pos < self.src.len() && self.current().is_ascii_whitespace() {
                self.advance();
            }

            // Line comment
            if self.current() == b'/' && self.peek() == b'/' {
                while self.pos < self.src.len() && self.current() != b'\n' {
                    self.advance();
                }
                continue;
            }

            // Block comment
            if self.current() == b'/' && self.peek() == b'*' {
                let mark = self.mark();
                self.advance(); // /
                self.advance(); // *
                loop {
                    if self.pos >= self.src.len() {
                        errors.push(LexError::UnterminatedBlockComment {
                            span: self.span_from(mark),
                        });
                        break;
                    }
                    if self.current() == b'*' && self.peek() == b'/' {
                        self.advance(); // *
                        self.advance(); // /
                        break;
                    }
                    self.advance();
                }
                continue;
            }

            break;
        }
    }

    /// Lex the next single token from the current position.
    fn next_token(&mut self) -> Result<Token, LexError> {
        let mark = self.mark();
        let b = self.current();

        // Numeric literals
        if b.is_ascii_digit() || (b == b'.' && self.peek().is_ascii_digit()) {
            return self.lex_number(mark);
        }

        // String literals
        if b == b'"' {
            return self.lex_string(mark);
        }

        // Char literals
        if b == b'\'' {
            return self.lex_char(mark);
        }

        // Identifiers / keywords
        if b.is_ascii_alphabetic() || b == b'_' {
            return Ok(self.lex_ident_or_keyword(mark));
        }

        // Punctuation and operators
        self.advance();
        let kind = match b {
            b'(' => TokenKind::LParen,
            b')' => TokenKind::RParen,
            b'{' => TokenKind::LBrace,
            b'}' => TokenKind::RBrace,
            b'[' => TokenKind::LBracket,
            b']' => TokenKind::RBracket,
            b';' => TokenKind::Semicolon,
            b',' => TokenKind::Comma,
            b'~' => TokenKind::Tilde,
            b'?' => TokenKind::Question,
            b':' => {
                if self.eat(b':') { TokenKind::ColonColon } else { TokenKind::Colon }
            }
            b'.' => {
                if self.current() == b'.' && self.peek() == b'.' {
                    self.advance(); self.advance();
                    TokenKind::DotDotDot
                } else {
                    TokenKind::Dot
                }
            }
            b'=' => {
                if self.eat(b'=') { TokenKind::EqEq }
                else               { TokenKind::Eq }
            }
            b'!' => {
                if self.eat(b'=') { TokenKind::BangEq } else { TokenKind::Bang }
            }
            b'<' => {
                if self.eat(b'<') {
                    if self.eat(b'=') { TokenKind::LtLtEq } else { TokenKind::LtLt }
                } else if self.eat(b'=') {
                    TokenKind::LtEq
                } else {
                    TokenKind::Lt
                }
            }
            b'>' => {
                if self.eat(b'>') {
                    if self.eat(b'=') { TokenKind::GtGtEq } else { TokenKind::GtGt }
                } else if self.eat(b'=') {
                    TokenKind::GtEq
                } else {
                    TokenKind::Gt
                }
            }
            b'+' => {
                if self.eat(b'+') { TokenKind::PlusPlus }
                else if self.eat(b'=') { TokenKind::PlusEq }
                else { TokenKind::Plus }
            }
            b'-' => {
                if self.eat(b'-') { TokenKind::MinusMinus }
                else if self.eat(b'=') { TokenKind::MinusEq }
                else if self.eat(b'>') { TokenKind::Arrow }
                else { TokenKind::Minus }
            }
            b'*' => {
                if self.eat(b'=') { TokenKind::StarEq } else { TokenKind::Star }
            }
            b'/' => {
                if self.eat(b'=') { TokenKind::SlashEq } else { TokenKind::Slash }
            }
            b'%' => {
                if self.eat(b'=') { TokenKind::PercentEq } else { TokenKind::Percent }
            }
            b'&' => {
                if self.eat(b'&') { TokenKind::AmpAmp }
                else if self.eat(b'=') { TokenKind::AmpEq }
                else { TokenKind::Amp }
            }
            b'|' => {
                if self.eat(b'|') { TokenKind::PipePipe }
                else if self.eat(b'=') { TokenKind::PipeEq }
                else { TokenKind::Pipe }
            }
            b'^' => {
                if self.eat(b'=') { TokenKind::CaretEq } else { TokenKind::Caret }
            }
            b'@' => TokenKind::At,
            b'#' => TokenKind::Hash,
            other => {
                return Err(LexError::UnexpectedCharacter {
                    ch:   other as char,
                    span: self.span_from(mark),
                });
            }
        };

        Ok(Token::new(kind, self.span_from(mark)))
    }

    // -----------------------------------------------------------------------
    // Number lexing
    // -----------------------------------------------------------------------

    fn lex_number(&mut self, mark: (usize, u32, u32)) -> Result<Token, LexError> {
        // Hexadecimal: 0x...
        if self.current() == b'0' && (self.peek() == b'x' || self.peek() == b'X') {
            return self.lex_hex(mark);
        }

        // Binary: 0b...
        if self.current() == b'0' && (self.peek() == b'b' || self.peek() == b'B') {
            return self.lex_binary(mark);
        }

        // Octal: 0o...
        if self.current() == b'0' && (self.peek() == b'o' || self.peek() == b'O') {
            return self.lex_octal(mark);
        }

        // Decimal integer or float
        let start = self.pos;
        while self.current().is_ascii_digit() || self.current() == b'_' {
            self.advance();
        }

        let is_float = self.current() == b'.'
            && self.peek() != b'.'  // don't consume range ..
            || self.current() == b'e'
            || self.current() == b'E';

        if is_float {
            if self.current() == b'.' {
                self.advance(); // consume .
                while self.current().is_ascii_digit() || self.current() == b'_' {
                    self.advance();
                }
            }
            if self.current() == b'e' || self.current() == b'E' {
                self.advance();
                if self.current() == b'+' || self.current() == b'-' {
                    self.advance();
                }
                while self.current().is_ascii_digit() {
                    self.advance();
                }
            }
            // Suffix: `f` => f32, no suffix => f64
            let is_f32 = self.eat(b'f') || self.eat(b'F');
            let raw: String = self.src[start..self.pos]
                .chars()
                .filter(|c| *c != '_')
                .collect();
            // Strip trailing 'f'/'F' if present
            let raw = if is_f32 { &raw[..raw.len().saturating_sub(1)] } else { &raw };
            let parsed: f64 = raw.parse().map_err(|_| LexError::InvalidNumericLiteral {
                raw: self.src[start..self.pos].to_string(),
                span: self.span_from(mark),
            })?;
            let kind = if is_f32 {
                TokenKind::LitF32(parsed as f32)
            } else {
                TokenKind::LitF64(parsed)
            };
            return Ok(Token::new(kind, self.span_from(mark)));
        }

        // Unsigned suffix
        let unsigned = self.eat(b'u') || self.eat(b'U');

        let raw: String = self.src[start..self.pos]
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();

        if unsigned {
            let v: u64 = raw.parse().map_err(|_| LexError::InvalidNumericLiteral {
                raw: raw.clone(),
                span: self.span_from(mark),
            })?;
            Ok(Token::new(TokenKind::LitUInt(v), self.span_from(mark)))
        } else {
            let v: i64 = raw.parse().map_err(|_| LexError::InvalidNumericLiteral {
                raw: raw.clone(),
                span: self.span_from(mark),
            })?;
            Ok(Token::new(TokenKind::LitInt(v), self.span_from(mark)))
        }
    }

    fn lex_hex(&mut self, mark: (usize, u32, u32)) -> Result<Token, LexError> {
        self.advance(); // 0
        self.advance(); // x
        let start = self.pos;
        while self.current().is_ascii_hexdigit() || self.current() == b'_' {
            self.advance();
        }
        let unsigned = self.eat(b'u') || self.eat(b'U');
        let raw: String = self.src[start..self.pos]
            .chars()
            .filter(|c| c.is_ascii_hexdigit())
            .collect();
        if raw.is_empty() {
            return Err(LexError::InvalidNumericLiteral {
                raw: "0x".into(),
                span: self.span_from(mark),
            });
        }
        let v = u64::from_str_radix(&raw, 16).map_err(|_| LexError::InvalidNumericLiteral {
            raw: raw.clone(),
            span: self.span_from(mark),
        })?;
        let kind = if unsigned { TokenKind::LitUInt(v) } else { TokenKind::LitInt(v as i64) };
        Ok(Token::new(kind, self.span_from(mark)))
    }

    fn lex_binary(&mut self, mark: (usize, u32, u32)) -> Result<Token, LexError> {
        self.advance(); // 0
        self.advance(); // b
        let start = self.pos;
        while matches!(self.current(), b'0' | b'1' | b'_') {
            self.advance();
        }
        let unsigned = self.eat(b'u') || self.eat(b'U');
        let raw: String = self.src[start..self.pos]
            .chars()
            .filter(|c| *c == '0' || *c == '1')
            .collect();
        if raw.is_empty() {
            return Err(LexError::InvalidNumericLiteral {
                raw: "0b".into(),
                span: self.span_from(mark),
            });
        }
        let v = u64::from_str_radix(&raw, 2).map_err(|_| LexError::InvalidNumericLiteral {
            raw: raw.clone(),
            span: self.span_from(mark),
        })?;
        let kind = if unsigned { TokenKind::LitUInt(v) } else { TokenKind::LitInt(v as i64) };
        Ok(Token::new(kind, self.span_from(mark)))
    }

    fn lex_octal(&mut self, mark: (usize, u32, u32)) -> Result<Token, LexError> {
        self.advance(); // 0
        self.advance(); // o
        let start = self.pos;
        while matches!(self.current(), b'0'..=b'7' | b'_') {
            self.advance();
        }
        let unsigned = self.eat(b'u') || self.eat(b'U');
        let raw: String = self.src[start..self.pos]
            .chars()
            .filter(|c| matches!(*c, '0'..='7'))
            .collect();
        if raw.is_empty() {
            return Err(LexError::InvalidNumericLiteral {
                raw: "0o".into(),
                span: self.span_from(mark),
            });
        }
        let v = u64::from_str_radix(&raw, 8).map_err(|_| LexError::InvalidNumericLiteral {
            raw: raw.clone(),
            span: self.span_from(mark),
        })?;
        let kind = if unsigned { TokenKind::LitUInt(v) } else { TokenKind::LitInt(v as i64) };
        Ok(Token::new(kind, self.span_from(mark)))
    }

    // -----------------------------------------------------------------------
    // String lexing
    // -----------------------------------------------------------------------

    fn lex_string(&mut self, mark: (usize, u32, u32)) -> Result<Token, LexError> {
        self.advance(); // opening "
        let mut s = String::new();

        loop {
            if self.pos >= self.src.len() {
                return Err(LexError::UnterminatedString { span: self.span_from(mark) });
            }
            match self.current() {
                b'"' => {
                    self.advance();
                    break;
                }
                b'\n' => {
                    return Err(LexError::UnterminatedString { span: self.span_from(mark) });
                }
                b'\\' => {
                    let esc = self.lex_escape(mark)?;
                    s.push(esc);
                }
                b => {
                    self.advance();
                    s.push(b as char);
                }
            }
        }

        Ok(Token::new(TokenKind::LitStr(s), self.span_from(mark)))
    }

    // -----------------------------------------------------------------------
    // Char lexing
    // -----------------------------------------------------------------------

    fn lex_char(&mut self, mark: (usize, u32, u32)) -> Result<Token, LexError> {
        self.advance(); // opening '

        if self.pos >= self.src.len() {
            return Err(LexError::UnterminatedChar { span: self.span_from(mark) });
        }

        let ch = if self.current() == b'\\' {
            self.lex_escape(mark)?
        } else {
            let b = self.advance();
            b as char
        };

        if !self.eat(b'\'') {
            return Err(LexError::UnterminatedChar { span: self.span_from(mark) });
        }

        Ok(Token::new(TokenKind::LitChar(ch), self.span_from(mark)))
    }

    // -----------------------------------------------------------------------
    // Escape sequences
    // -----------------------------------------------------------------------

    fn lex_escape(&mut self, mark: (usize, u32, u32)) -> Result<char, LexError> {
        self.advance(); // backslash
        let b = self.advance();
        match b {
            b'n'  => Ok('\n'),
            b't'  => Ok('\t'),
            b'r'  => Ok('\r'),
            b'\\'  => Ok('\\'),
            b'\'' => Ok('\''),
            b'"'  => Ok('"'),
            b'0'  => Ok('\0'),
            b'x'  => {
                // \xHH -- exactly two hex digits
                let hi = self.advance();
                let lo = self.advance();
                if !hi.is_ascii_hexdigit() || !lo.is_ascii_hexdigit() {
                    return Err(LexError::InvalidEscapeSequence {
                        seq:  format!("\\x{}{}", hi as char, lo as char),
                        span: self.span_from(mark),
                    });
                }
                let val = u8::from_str_radix(
                    &format!("{}{}", hi as char, lo as char),
                    16,
                ).unwrap();
                Ok(val as char)
            }
            b'u' => {
                // \u{HHHH} -- unicode code point
                if self.current() != b'{' {
                    return Err(LexError::InvalidEscapeSequence {
                        seq:  "\\u (missing '{')".into(),
                        span: self.span_from(mark),
                    });
                }
                self.advance(); // {
                let start = self.pos;
                while self.current().is_ascii_hexdigit() {
                    self.advance();
                }
                let hex = &self.src[start..self.pos];
                if !self.eat(b'}') {
                    return Err(LexError::InvalidEscapeSequence {
                        seq:  format!("\\u{{{hex}"),
                        span: self.span_from(mark),
                    });
                }
                let code = u32::from_str_radix(hex, 16).map_err(|_| {
                    LexError::InvalidEscapeSequence {
                        seq:  format!("\\u{{{hex}}}"),
                        span: self.span_from(mark),
                    }
                })?;
                char::from_u32(code).ok_or_else(|| LexError::InvalidEscapeSequence {
                    seq:  format!("\\u{{{hex}}}"),
                    span: self.span_from(mark),
                })
            }
            other => Err(LexError::InvalidEscapeSequence {
                seq:  format!("\\{}", other as char),
                span: self.span_from(mark),
            }),
        }
    }

    // -----------------------------------------------------------------------
    // Identifier / keyword lexing
    // -----------------------------------------------------------------------

    fn lex_ident_or_keyword(&mut self, mark: (usize, u32, u32)) -> Token {
        let start = self.pos;
        while self.current().is_ascii_alphanumeric() || self.current() == b'_' {
            self.advance();
        }
        let text = &self.src[start..self.pos];
        let kind = keyword_or_ident(text);
        Token::new(kind, self.span_from(mark))
    }
}

/// Maps an identifier string to its keyword [`TokenKind`], or returns
/// `TokenKind::Ident` if it is not a reserved word.
fn keyword_or_ident(s: &str) -> TokenKind {
    match s {
        "fn"       => TokenKind::Fn,
        "extern"   => TokenKind::Extern,
        "let"      => TokenKind::Let,
        "mut"      => TokenKind::Mut,
        "if"       => TokenKind::If,
        "else"     => TokenKind::Else,
        "while"    => TokenKind::While,
        "for"      => TokenKind::For,
        "do"       => TokenKind::Do,
        "loop"     => TokenKind::Loop,
        "break"    => TokenKind::Break,
        "continue" => TokenKind::Continue,
        "return"   => TokenKind::Return,
        "struct"   => TokenKind::Struct,
        "type"     => TokenKind::Type,
        "global"   => TokenKind::Global,
        "pub"      => TokenKind::Pub,
        "as"       => TokenKind::As,
        "sizeof"   => TokenKind::SizeOf,
        "switch"   => TokenKind::Switch,
        "case"     => TokenKind::Case,
        "default"  => TokenKind::Default,
        "true"     => TokenKind::True,
        "false"    => TokenKind::False,
        "null"     => TokenKind::Null,
        "void"     => TokenKind::Void,
        "bool"     => TokenKind::Bool,
        "char"     => TokenKind::Char,
        "i8"       => TokenKind::I8,
        "i16"      => TokenKind::I16,
        "i32"      => TokenKind::I32,
        "i64"      => TokenKind::I64,
        "u8"       => TokenKind::U8,
        "u16"      => TokenKind::U16,
        "u32"      => TokenKind::U32,
        "u64"      => TokenKind::U64,
        "f32"      => TokenKind::F32,
        "f64"      => TokenKind::F64,
        _          => TokenKind::Ident(s.to_string()),
    }
}
