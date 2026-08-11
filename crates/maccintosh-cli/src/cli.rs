//! Clap command definitions and dispatch.

use std::path::PathBuf;
use std::process;

use clap::{ArgAction, Args, Parser, Subcommand, ValueEnum};
use colored::Colorize;

use maccintosh_core::{
    compile::compile_source,
    options::{CompileOptions, OptLevel, OutputKind},
    pipeline::Pipeline,
};

use crate::render::render_diagnostics;

// ---------------------------------------------------------------------------
// Top-level CLI
// ---------------------------------------------------------------------------

/// Maccintosh -- a Windows-to-macOS cross-compiler.
#[derive(Parser, Debug)]
#[command(
    name = "maccintosh",
    version = env!("CARGO_PKG_VERSION"),
    about = "Compile MacC source files into native macOS Mach-O binaries, from Windows.",
    long_about = None,
    propagate_version = true,
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Compile one or more source files into a native macOS executable.
    Build(BuildArgs),
    /// Type-check and parse without producing output (dry-run).
    Check(CheckArgs),
    /// Dump the AST of a source file as JSON.
    DumpAst(DumpAstArgs),
    /// Dump the token stream of a source file as JSON.
    DumpTokens(DumpTokensArgs),
    /// Remove build artifacts from the current directory.
    Clean(CleanArgs),
    /// Print version information and target details.
    Version,
}

// ---------------------------------------------------------------------------
// Subcommand argument structs
// ---------------------------------------------------------------------------

#[derive(Args, Debug)]
pub struct BuildArgs {
    /// Source file(s) to compile.
    #[arg(required = true, value_name = "FILE")]
    pub files: Vec<PathBuf>,

    /// Output file path.
    #[arg(short, long, value_name = "FILE", default_value = "a.out")]
    pub output: PathBuf,

    /// Optimisation level.
    #[arg(short = 'O', long, value_name = "LEVEL", default_value = "0")]
    pub opt: OptLevelArg,

    /// Disable position-independent executable (PIE).
    #[arg(long, action = ArgAction::SetTrue)]
    pub no_pie: bool,

    /// Minimum macOS deployment target (e.g. "12.0", "13.2").
    #[arg(long, value_name = "VERSION", default_value = "12.0")]
    pub min_macos: String,

    /// Verbose output.
    #[arg(short, long, action = ArgAction::SetTrue)]
    pub verbose: bool,
}

#[derive(Args, Debug)]
pub struct CheckArgs {
    /// Source file(s) to check.
    #[arg(required = true, value_name = "FILE")]
    pub files: Vec<PathBuf>,

    /// Verbose output.
    #[arg(short, long, action = ArgAction::SetTrue)]
    pub verbose: bool,
}

#[derive(Args, Debug)]
pub struct DumpAstArgs {
    /// Source file to parse.
    #[arg(required = true, value_name = "FILE")]
    pub file: PathBuf,

    /// Output file (default: stdout).
    #[arg(short, long, value_name = "FILE")]
    pub output: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct DumpTokensArgs {
    /// Source file to lex.
    #[arg(required = true, value_name = "FILE")]
    pub file: PathBuf,

    /// Output file (default: stdout).
    #[arg(short, long, value_name = "FILE")]
    pub output: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct CleanArgs {
    /// Also remove the output binary (default: `a.out`).
    #[arg(long, value_name = "FILE", default_value = "a.out")]
    pub output: PathBuf,
}

/// Optimisation level argument (maps to [`OptLevel`]).
#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptLevelArg {
    #[value(name = "0")] O0,
    #[value(name = "1")] O1,
    #[value(name = "2")] O2,
}

impl From<OptLevelArg> for OptLevel {
    fn from(a: OptLevelArg) -> Self {
        match a {
            OptLevelArg::O0 => OptLevel::None,
            OptLevelArg::O1 => OptLevel::Basic,
            OptLevelArg::O2 => OptLevel::Full,
        }
    }
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

/// Parses CLI arguments, dispatches to the correct handler, and returns an
/// exit code (0 = success, 1 = user error / compile failure).
pub fn run() -> i32 {
    let cli = Cli::parse();
    match cli.command {
        Command::Build(args)       => cmd_build(args),
        Command::Check(args)       => cmd_check(args),
        Command::DumpAst(args)     => cmd_dump_ast(args),
        Command::DumpTokens(args)  => cmd_dump_tokens(args),
        Command::Clean(args)       => cmd_clean(args),
        Command::Version           => cmd_version(),
    }
}

// ---------------------------------------------------------------------------
// Command handlers
// ---------------------------------------------------------------------------

fn cmd_build(args: BuildArgs) -> i32 {
    if args.verbose {
        println!("{} {} file(s) -> {}",
            "building".green().bold(),
            args.files.len(),
            args.output.display());
    }

    let opts = CompileOptions {
        input_files:  args.files,
        output_file:  args.output,
        output_kind:  OutputKind::Executable,
        opt_level:    args.opt.into(),
        pie:          !args.no_pie,
        min_macos:    parse_macos_version(&args.min_macos),
        verbose:      args.verbose,
        ..CompileOptions::default()
    };

    let diag = compile_source(&opts);
    render_diagnostics(&diag);

    if diag.has_errors() {
        eprintln!("{}: compilation failed with {} error(s)",
            "error".red().bold(),
            diag.errors().count());
        1
    } else {
        if opts.verbose {
            println!("{}", "done.".green().bold());
        }
        0
    }
}

fn cmd_check(args: CheckArgs) -> i32 {
    // Check mode: lex + parse + codegen but do not link or write any file.
    let mut combined = String::new();
    for path in &args.files {
        match std::fs::read_to_string(path) {
            Ok(src) => { combined.push_str(&src); combined.push('\n'); }
            Err(e)  => {
                eprintln!("{}: {}: {}", "error".red().bold(), path.display(), e);
                return 1;
            }
        }
    }

    let opts = CompileOptions {
        output_kind: OutputKind::Object, // stop before linking
        verbose:     args.verbose,
        ..CompileOptions::default()
    };
    let result = Pipeline::new(opts).compile_str(
        &combined,
        args.files.first().map(|p| p.as_path()),
    );
    render_diagnostics(&result.diagnostics);

    if result.diagnostics.has_errors() {
        eprintln!("{}: check failed", "error".red().bold());
        1
    } else {
        println!("{}", "ok -- no errors found.".green());
        0
    }
}

fn cmd_dump_ast(args: DumpAstArgs) -> i32 {
    let src = match std::fs::read_to_string(&args.file) {
        Ok(s)  => s,
        Err(e) => {
            eprintln!("{}: {}: {}", "error".red().bold(), args.file.display(), e);
            return 1;
        }
    };

    let opts = CompileOptions {
        output_kind: OutputKind::AstJson,
        ..CompileOptions::default()
    };
    let result = Pipeline::new(opts).compile_str(&src, Some(args.file.as_path()));
    render_diagnostics(&result.diagnostics);
    if result.diagnostics.has_errors() { return 1; }

    let json = result.ast_json.unwrap_or_default();
    match args.output {
        Some(path) => {
            if let Err(e) = std::fs::write(&path, json.as_bytes()) {
                eprintln!("{}: {}", "error".red().bold(), e);
                return 1;
            }
            println!("wrote AST to {}", path.display());
        }
        None => println!("{}", json),
    }
    0
}

fn cmd_dump_tokens(args: DumpTokensArgs) -> i32 {
    let src = match std::fs::read_to_string(&args.file) {
        Ok(s)  => s,
        Err(e) => {
            eprintln!("{}: {}: {}", "error".red().bold(), args.file.display(), e);
            return 1;
        }
    };

    let opts = CompileOptions {
        output_kind: OutputKind::Tokens,
        ..CompileOptions::default()
    };
    let result = Pipeline::new(opts).compile_str(&src, Some(args.file.as_path()));
    render_diagnostics(&result.diagnostics);
    if result.diagnostics.has_errors() { return 1; }

    let json = result.tokens_json.unwrap_or_default();
    match args.output {
        Some(path) => {
            if let Err(e) = std::fs::write(&path, json.as_bytes()) {
                eprintln!("{}: {}", "error".red().bold(), e);
                return 1;
            }
            println!("wrote tokens to {}", path.display());
        }
        None => println!("{}", json),
    }
    0
}

fn cmd_clean(args: CleanArgs) -> i32 {
    let mut cleaned = 0usize;
    let candidates = [args.output.as_path()];
    for path in &candidates {
        if path.exists() {
            match std::fs::remove_file(path) {
                Ok(())  => { println!("removed {}", path.display()); cleaned += 1; }
                Err(e)  => eprintln!("{}: {}: {}", "warning".yellow().bold(), path.display(), e),
            }
        }
    }
    println!("cleaned {} file(s).", cleaned);
    0
}

fn cmd_version() -> i32 {
    println!(
        "{} {} ({})",
        "maccintosh".cyan().bold(),
        env!("CARGO_PKG_VERSION"),
        "Windows -> macOS x86-64 cross-compiler"
    );
    println!("  target:     x86_64-apple-macosx");
    println!("  output:     Mach-O 64-bit executable");
    println!("  min-macos:  12.0");
    println!();
    println!("  source:     {}", env!("CARGO_PKG_REPOSITORY"));
    0
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Parses a "MAJOR.MINOR" or "MAJOR.MINOR.PATCH" version string into the
/// packed u32 format used by Mach-O load commands.
fn parse_macos_version(s: &str) -> u32 {
    let parts: Vec<u32> = s.split('.')
        .filter_map(|p| p.parse().ok())
        .collect();
    let major = parts.first().copied().unwrap_or(12) as u32;
    let minor = parts.get(1).copied().unwrap_or(0)  as u32;
    let patch = parts.get(2).copied().unwrap_or(0)  as u32;
    (major << 16) | (minor << 8) | patch
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_macos_version_full() {
        assert_eq!(parse_macos_version("13.2.1"), (13 << 16) | (2 << 8) | 1);
    }

    #[test]
    fn parse_macos_version_short() {
        assert_eq!(parse_macos_version("12.0"), 12 << 16);
    }

    #[test]
    fn parse_macos_version_major_only() {
        assert_eq!(parse_macos_version("14"), 14 << 16);
    }

    #[test]
    fn parse_macos_version_fallback() {
        // Garbage input should not panic; default to 12.0
        assert_eq!(parse_macos_version(""), 12 << 16);
    }
}
