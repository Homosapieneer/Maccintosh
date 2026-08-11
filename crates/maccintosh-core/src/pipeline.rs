//! The compilation pipeline.
//!
//! [`Pipeline`] runs the full lex -> parse -> codegen -> link sequence for a
//! single source string. It is the single entry point that the CLI and test
//! harnesses call.

use log::{debug, info};

use maccintosh_codegen::CodegenCtx;
use maccintosh_lexer::Lexer;
use maccintosh_linker::Linker;
use maccintosh_parser::Parser;

use crate::{
    diagnostic::Diagnostics,
    options::{CompileOptions, OutputKind},
};

/// The output of a successful (or partially successful) compilation.
#[derive(Debug)]
pub struct CompilationResult {
    /// The final binary bytes. `None` if compilation stopped before linking
    /// (e.g. `OutputKind::AstJson`) or if errors prevented output.
    pub binary: Option<Vec<u8>>,

    /// The AST serialised as JSON. `None` unless `OutputKind::AstJson`.
    pub ast_json: Option<String>,

    /// The token list serialised as JSON. `None` unless `OutputKind::Tokens`.
    pub tokens_json: Option<String>,

    /// All diagnostics collected across every phase.
    pub diagnostics: Diagnostics,
}

impl CompilationResult {
    /// Returns `true` if the compilation produced a usable binary.
    pub fn succeeded(&self) -> bool {
        !self.diagnostics.has_errors() && self.binary.is_some()
    }
}

/// The orchestrating compilation pipeline.
pub struct Pipeline {
    opts: CompileOptions,
}

impl Pipeline {
    pub fn new(opts: CompileOptions) -> Self {
        Self { opts }
    }

    /// Compiles `source` (the text content of one `.macc` file) and returns a
    /// [`CompilationResult`]. The `file_hint` is used only for diagnostic
    /// messages; it can be `None` for in-memory sources.
    pub fn compile_str(
        &self,
        source: &str,
        file_hint: Option<&std::path::Path>,
    ) -> CompilationResult {
        let mut diag = Diagnostics::new();

        // ----------------------------------------------------------------
        // Phase 1: Lex
        // ----------------------------------------------------------------
        info!("lexing source ({} bytes)", source.len());
        let (tokens, lex_errors) = Lexer::new(source).tokenize();
        debug!("produced {} tokens, {} errors", tokens.len(), lex_errors.len());
        diag.add_lex_errors(lex_errors, file_hint);

        if diag.has_errors() {
            return CompilationResult { binary: None, ast_json: None, tokens_json: None, diagnostics: diag };
        }

        // Token dump mode
        if self.opts.output_kind == OutputKind::Tokens {
            let json = tokens_to_json(&tokens);
            return CompilationResult {
                binary: None, ast_json: None,
                tokens_json: Some(json), diagnostics: diag,
            };
        }

        // ----------------------------------------------------------------
        // Phase 2: Parse
        // ----------------------------------------------------------------
        info!("parsing token stream");
        let (program, parse_errors) = Parser::new(tokens).parse();
        debug!("produced {} top-level items, {} errors", program.items.len(), parse_errors.len());
        diag.add_parse_errors(parse_errors, file_hint);

        if diag.has_errors() {
            return CompilationResult { binary: None, ast_json: None, tokens_json: None, diagnostics: diag };
        }

        // AST dump mode
        if self.opts.output_kind == OutputKind::AstJson {
            let json = match serde_json_program(&program) {
                Ok(j) => j,
                Err(e) => {
                    diag.push(crate::diagnostic::Diagnostic::error(
                        crate::diagnostic::DiagnosticKind::Io,
                        format!("AST serialisation failed: {e}"),
                    ));
                    return CompilationResult { binary: None, ast_json: None, tokens_json: None, diagnostics: diag };
                }
            };
            return CompilationResult {
                binary: None, ast_json: Some(json), tokens_json: None, diagnostics: diag,
            };
        }

        // ----------------------------------------------------------------
        // Phase 3: Codegen
        // ----------------------------------------------------------------
        info!("generating code");
        let (obj, cg_errors) = CodegenCtx::new().compile(&program);
        debug!("text section: {} bytes", obj.text.len());
        diag.add_codegen_errors(cg_errors, file_hint);

        if diag.has_errors() {
            return CompilationResult { binary: None, ast_json: None, tokens_json: None, diagnostics: diag };
        }

        // Object-file-only mode: skip linking
        if self.opts.output_kind == OutputKind::Object {
            // Return the raw text bytes as the "binary" (useful for testing)
            return CompilationResult {
                binary: Some(obj.text.bytes.clone()),
                ast_json: None, tokens_json: None, diagnostics: diag,
            };
        }

        // ----------------------------------------------------------------
        // Phase 4: Link
        // ----------------------------------------------------------------
        info!("linking");
        let mut linker  = Linker::new();
        linker.pie       = self.opts.pie;
        linker.min_macos = self.opts.min_macos;

        match linker.link(&[obj]) {
            Ok(binary) => {
                info!("output: {} bytes", binary.len());
                CompilationResult {
                    binary: Some(binary),
                    ast_json: None, tokens_json: None, diagnostics: diag,
                }
            }
            Err(e) => {
                diag.add_link_error(e);
                CompilationResult { binary: None, ast_json: None, tokens_json: None, diagnostics: diag }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Serialisation helpers
// ---------------------------------------------------------------------------

/// Serialises a token stream to a simple JSON array of `{kind, span}` objects.
fn tokens_to_json(tokens: &[maccintosh_lexer::Token]) -> String {
    let mut out = String::from("[\n");
    for (i, tok) in tokens.iter().enumerate() {
        let comma = if i + 1 < tokens.len() { "," } else { "" };
        out.push_str(&format!(
            "  {{\"kind\": \"{}\", \"line\": {}, \"col\": {}}}{}\n",
            tok.kind, tok.span.line, tok.span.col, comma
        ));
    }
    out.push(']');
    out
}

/// Serialises the AST program to JSON via serde_json.
fn serde_json_program(program: &maccintosh_ast::Program) -> Result<String, String> {
    serde_json::to_string_pretty(program).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::CompileOptions;

    fn pipeline() -> Pipeline {
        Pipeline::new(CompileOptions::default())
    }

    #[test]
    fn compile_empty_main_succeeds() {
        let result = pipeline().compile_str("fn main() -> void {}", None);
        assert!(!result.diagnostics.has_errors(), "{:?}", result.diagnostics.all());
        assert!(result.binary.is_some());
    }

    #[test]
    fn lex_error_stops_pipeline() {
        let result = pipeline().compile_str("fn main() -> void { $ }", None);
        assert!(result.diagnostics.has_errors());
        assert!(result.binary.is_none());
    }

    #[test]
    fn parse_error_stops_pipeline() {
        let result = pipeline().compile_str("fn ()", None);
        assert!(result.diagnostics.has_errors());
        assert!(result.binary.is_none());
    }

    #[test]
    fn no_main_gives_link_error() {
        let result = pipeline().compile_str("fn helper() -> void {}", None);
        assert!(result.diagnostics.has_errors());
        let has_link = result.diagnostics.errors().any(|d| {
            matches!(d.kind, crate::diagnostic::DiagnosticKind::Link)
        });
        assert!(has_link, "expected a link error, got: {:?}", result.diagnostics.all());
    }

    #[test]
    fn ast_json_mode_returns_json() {
        let mut opts = CompileOptions::default();
        opts.output_kind = crate::options::OutputKind::AstJson;
        let result = Pipeline::new(opts).compile_str("fn main() -> void {}", None);
        assert!(!result.diagnostics.has_errors());
        assert!(result.ast_json.is_some());
        let json = result.ast_json.unwrap();
        assert!(json.contains("main"), "json should contain function name 'main'");
    }

    #[test]
    fn token_dump_mode_returns_json() {
        let mut opts = CompileOptions::default();
        opts.output_kind = crate::options::OutputKind::Tokens;
        let result = Pipeline::new(opts).compile_str("fn main() -> void {}", None);
        assert!(!result.diagnostics.has_errors());
        assert!(result.tokens_json.is_some());
    }

    #[test]
    fn object_mode_returns_text_bytes() {
        let mut opts = CompileOptions::default();
        opts.output_kind = crate::options::OutputKind::Object;
        let result = Pipeline::new(opts).compile_str("fn main() -> void {}", None);
        assert!(!result.diagnostics.has_errors());
        assert!(result.binary.is_some());
    }
}
