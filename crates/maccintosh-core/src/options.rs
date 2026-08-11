//! Compilation options.
//!
//! [`CompileOptions`] is the single place where all tunable aspects of a
//! compilation are configured. It is created by the CLI layer and passed
//! unchanged into [`Pipeline`].

use std::path::PathBuf;

/// What the compiler should produce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputKind {
    /// A runnable Mach-O executable (default).
    Executable,
    /// Stop after codegen; write a raw object file instead of linking.
    Object,
    /// Stop after parsing; emit the AST as JSON.
    AstJson,
    /// Stop after lexing; emit the token stream as JSON.
    Tokens,
}

impl Default for OutputKind {
    fn default() -> Self { OutputKind::Executable }
}

/// Optimisation level (maps to future backend passes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OptLevel {
    /// No optimisation (fastest compile, best debug info).
    None   = 0,
    /// Basic peephole optimisation.
    Basic  = 1,
    /// Full optimisation (slower compile).
    Full   = 2,
}

impl Default for OptLevel {
    fn default() -> Self { OptLevel::None }
}

impl std::fmt::Display for OptLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OptLevel::None  => write!(f, "O0"),
            OptLevel::Basic => write!(f, "O1"),
            OptLevel::Full  => write!(f, "O2"),
        }
    }
}

/// All options that control a single compilation.
#[derive(Debug, Clone)]
pub struct CompileOptions {
    /// Source files to compile (at least one required for non-check modes).
    pub input_files: Vec<PathBuf>,

    /// Where to write the output. Defaults to `a.out` for executables.
    pub output_file: PathBuf,

    /// What kind of output to produce.
    pub output_kind: OutputKind,

    /// Optimisation level.
    pub opt_level: OptLevel,

    /// Emit position-independent code (PIE). Defaults to `true`.
    pub pie: bool,

    /// Minimum macOS deployment target.
    /// Packed as `major << 16 | minor << 8 | patch`.
    pub min_macos: u32,

    /// Keep intermediate files (object files, AST JSON) for debugging.
    pub keep_intermediates: bool,

    /// Verbose / progress output.
    pub verbose: bool,

    /// Additional library search paths passed to the linker.
    pub lib_search_paths: Vec<PathBuf>,

    /// Libraries to link against (e.g. `["c", "m"]`).
    pub link_libs: Vec<String>,
}

impl CompileOptions {
    /// Creates a minimal options set for compiling one file to `a.out`.
    pub fn for_file(input: impl Into<PathBuf>) -> Self {
        Self {
            input_files:        vec![input.into()],
            output_file:        PathBuf::from("a.out"),
            output_kind:        OutputKind::Executable,
            opt_level:          OptLevel::None,
            pie:                true,
            min_macos:          0x000C_0000, // 12.0.0
            keep_intermediates: false,
            verbose:            false,
            lib_search_paths:   Vec::new(),
            link_libs:          Vec::new(),
        }
    }
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            input_files:        Vec::new(),
            output_file:        PathBuf::from("a.out"),
            output_kind:        OutputKind::default(),
            opt_level:          OptLevel::default(),
            pie:                true,
            min_macos:          0x000C_0000,
            keep_intermediates: false,
            verbose:            false,
            lib_search_paths:   Vec::new(),
            link_libs:          Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_output_is_executable() {
        let opts = CompileOptions::default();
        assert_eq!(opts.output_kind, OutputKind::Executable);
    }

    #[test]
    fn for_file_sets_input() {
        let opts = CompileOptions::for_file("main.macc");
        assert_eq!(opts.input_files[0], PathBuf::from("main.macc"));
    }

    #[test]
    fn opt_level_ordering() {
        assert!(OptLevel::None < OptLevel::Basic);
        assert!(OptLevel::Basic < OptLevel::Full);
    }
}
