//! Unified diagnostic (error/warning/note) system.
//!
//! Every compiler phase produces its own error type. This module converts all
//! of them into a common [`Diagnostic`] so the CLI and any tooling layer deal
//! with a single type.

use maccintosh_ast::Span;
use std::fmt;
use std::path::PathBuf;

/// The severity of a diagnostic message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// An informational note (never causes compilation to fail).
    Note,
    /// A warning (compilation continues, but something looks suspicious).
    Warning,
    /// A hard error (compilation cannot produce output).
    Error,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Severity::Note    => write!(f, "note"),
            Severity::Warning => write!(f, "warning"),
            Severity::Error   => write!(f, "error"),
        }
    }
}

/// The phase that produced a diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagnosticKind {
    Lex,
    Parse,
    Codegen,
    Link,
    Io,
}

impl fmt::Display for DiagnosticKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiagnosticKind::Lex     => write!(f, "lex"),
            DiagnosticKind::Parse   => write!(f, "parse"),
            DiagnosticKind::Codegen => write!(f, "codegen"),
            DiagnosticKind::Link    => write!(f, "link"),
            DiagnosticKind::Io      => write!(f, "io"),
        }
    }
}

/// A single compiler diagnostic (error, warning, or note).
#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub severity: Severity,
    pub kind:     DiagnosticKind,
    pub message:  String,
    /// The source location, if known.
    pub span:     Option<Span>,
    /// The source file, if known.
    pub file:     Option<PathBuf>,
}

impl Diagnostic {
    pub fn error(kind: DiagnosticKind, message: impl Into<String>) -> Self {
        Self { severity: Severity::Error, kind, message: message.into(), span: None, file: None }
    }

    pub fn warning(kind: DiagnosticKind, message: impl Into<String>) -> Self {
        Self { severity: Severity::Warning, kind, message: message.into(), span: None, file: None }
    }

    pub fn with_span(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }

    pub fn with_file(mut self, file: impl Into<PathBuf>) -> Self {
        self.file = Some(file.into());
        self
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Format: `path:line:col: severity[kind]: message`
        if let Some(path) = &self.file {
            write!(f, "{}:", path.display())?;
        }
        if let Some(span) = &self.span {
            if !span.is_synthetic() {
                write!(f, "{}:{}:", span.line, span.col)?;
            }
        }
        write!(f, " {}[{}]: {}", self.severity, self.kind, self.message)
    }
}

/// A collected set of diagnostics from one or more compilation phases.
#[derive(Debug, Default)]
pub struct Diagnostics {
    items: Vec<Diagnostic>,
}

impl Diagnostics {
    pub fn new() -> Self { Self::default() }

    pub fn push(&mut self, d: Diagnostic) {
        self.items.push(d);
    }

    pub fn extend(&mut self, iter: impl IntoIterator<Item = Diagnostic>) {
        self.items.extend(iter);
    }

    /// Returns `true` if there are any error-severity diagnostics.
    pub fn has_errors(&self) -> bool {
        self.items.iter().any(|d| d.is_error())
    }

    /// Total count of all diagnostics.
    pub fn len(&self) -> usize { self.items.len() }

    pub fn is_empty(&self) -> bool { self.items.is_empty() }

    /// Returns only the error diagnostics.
    pub fn errors(&self) -> impl Iterator<Item = &Diagnostic> {
        self.items.iter().filter(|d| d.is_error())
    }

    /// Returns all diagnostics in insertion order.
    pub fn all(&self) -> &[Diagnostic] { &self.items }

    /// Converts lexer errors to [`Diagnostic`]s and appends them.
    pub fn add_lex_errors(
        &mut self,
        errors: Vec<maccintosh_lexer::LexError>,
        file: Option<&std::path::Path>,
    ) {
        for e in errors {
            let span = e.span();
            let mut d = Diagnostic::error(DiagnosticKind::Lex, e.to_string())
                .with_span(span);
            if let Some(p) = file { d = d.with_file(p); }
            self.push(d);
        }
    }

    /// Converts parser errors to [`Diagnostic`]s and appends them.
    pub fn add_parse_errors(
        &mut self,
        errors: Vec<maccintosh_parser::ParseError>,
        file: Option<&std::path::Path>,
    ) {
        for e in errors {
            let span = e.span();
            let mut d = Diagnostic::error(DiagnosticKind::Parse, e.to_string())
                .with_span(span);
            if let Some(p) = file { d = d.with_file(p); }
            self.push(d);
        }
    }

    /// Converts codegen errors to [`Diagnostic`]s and appends them.
    pub fn add_codegen_errors(
        &mut self,
        errors: Vec<maccintosh_codegen::CodegenError>,
        file: Option<&std::path::Path>,
    ) {
        for e in errors {
            let span = match &e {
                maccintosh_codegen::CodegenError::UndefinedSymbol { span, .. } => Some(*span),
                maccintosh_codegen::CodegenError::ArgCountMismatch { span, .. } => Some(*span),
                maccintosh_codegen::CodegenError::InvalidType      { span, .. } => Some(*span),
                maccintosh_codegen::CodegenError::DivisionByZero   { span }     => Some(*span),
                maccintosh_codegen::CodegenError::RegisterExhausted{ span }     => Some(*span),
                maccintosh_codegen::CodegenError::Unsupported      { span, .. } => Some(*span),
                maccintosh_codegen::CodegenError::Internal { .. }               => None,
            };
            let mut d = Diagnostic::error(DiagnosticKind::Codegen, e.to_string());
            if let Some(s) = span { d = d.with_span(s); }
            if let Some(p) = file { d = d.with_file(p); }
            self.push(d);
        }
    }

    /// Converts a linker error to a [`Diagnostic`] and appends it.
    pub fn add_link_error(&mut self, e: maccintosh_linker::LinkerError) {
        self.push(Diagnostic::error(DiagnosticKind::Link, e.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_errors_with_error() {
        let mut d = Diagnostics::new();
        d.push(Diagnostic::error(DiagnosticKind::Lex, "bad char"));
        assert!(d.has_errors());
    }

    #[test]
    fn has_errors_warning_only() {
        let mut d = Diagnostics::new();
        d.push(Diagnostic::warning(DiagnosticKind::Parse, "unused var"));
        assert!(!d.has_errors());
    }

    #[test]
    fn display_with_span() {
        let span = Span::new(0, 5, 3, 7);
        let d = Diagnostic::error(DiagnosticKind::Lex, "bad char").with_span(span);
        let s = d.to_string();
        assert!(s.contains("3:7"));
        assert!(s.contains("error"));
    }

    #[test]
    fn display_with_file() {
        let d = Diagnostic::error(DiagnosticKind::Parse, "oops")
            .with_file("src/main.macc");
        let s = d.to_string();
        assert!(s.contains("src/main.macc"));
    }

    #[test]
    fn errors_iterator() {
        let mut d = Diagnostics::new();
        d.push(Diagnostic::error(DiagnosticKind::Lex, "e1"));
        d.push(Diagnostic::warning(DiagnosticKind::Parse, "w1"));
        d.push(Diagnostic::error(DiagnosticKind::Codegen, "e2"));
        assert_eq!(d.errors().count(), 2);
    }
}
