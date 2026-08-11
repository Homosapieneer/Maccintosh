//! Convenience function for compiling a source file to a binary on disk.
//!
//! [`compile_source`] is the highest-level entry point. It reads the source
//! file, runs the pipeline, writes the output file, and returns a
//! [`Diagnostics`] collection so the caller can render any messages.

use std::fs;
use std::path::Path;

use log::info;

use crate::{
    diagnostic::{Diagnostic, DiagnosticKind, Diagnostics},
    options::CompileOptions,
    pipeline::Pipeline,
};

/// Reads all input files listed in `opts`, compiles them, and writes the
/// result to `opts.output_file`.
///
/// Returns a [`Diagnostics`] set. If [`Diagnostics::has_errors`] is `false`,
/// the output file was written successfully.
pub fn compile_source(opts: &CompileOptions) -> Diagnostics {
    let mut diag = Diagnostics::new();

    if opts.input_files.is_empty() {
        diag.push(Diagnostic::error(DiagnosticKind::Io, "no input files"));
        return diag;
    }

    // For now we compile each file independently and link them all together.
    // A future version will support proper multi-file linking.
    //
    // Current behaviour: concatenate all source files and compile as one unit.
    let mut combined_source = String::new();
    for path in &opts.input_files {
        match fs::read_to_string(path) {
            Ok(src) => {
                combined_source.push_str(&src);
                combined_source.push('\n');
            }
            Err(e) => {
                diag.push(Diagnostic::error(
                    DiagnosticKind::Io,
                    format!("could not read '{}': {}", path.display(), e),
                ));
            }
        }
    }

    if diag.has_errors() {
        return diag;
    }

    let pipeline = Pipeline::new(opts.clone());
    let file_hint = opts.input_files.first().map(|p| p.as_path());
    let result = pipeline.compile_str(&combined_source, file_hint);

    // Collect diagnostics from the pipeline
    for d in result.diagnostics.all() {
        diag.push(d.clone());
    }

    if diag.has_errors() {
        return diag;
    }

    // Write the output file
    if let Some(bytes) = result.binary {
        if let Err(e) = write_output(&opts.output_file, &bytes) {
            diag.push(Diagnostic::error(
                DiagnosticKind::Io,
                format!("could not write '{}': {}", opts.output_file.display(), e),
            ));
            return diag;
        }
        info!(
            "wrote {} ({} bytes)",
            opts.output_file.display(),
            bytes.len()
        );
        // Set executable permission bits on Unix-like systems.
        // On Windows this is a no-op since the file will be used on macOS.
        set_executable(&opts.output_file);
    } else if let Some(json) = result.ast_json {
        if let Err(e) = fs::write(&opts.output_file, json.as_bytes()) {
            diag.push(Diagnostic::error(
                DiagnosticKind::Io,
                format!("could not write AST JSON: {e}"),
            ));
        }
    } else if let Some(json) = result.tokens_json {
        if let Err(e) = fs::write(&opts.output_file, json.as_bytes()) {
            diag.push(Diagnostic::error(
                DiagnosticKind::Io,
                format!("could not write token JSON: {e}"),
            ));
        }
    }

    diag
}

/// Writes `bytes` to `path`, creating parent directories as needed.
fn write_output(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(path, bytes)
}

/// Sets the executable bit on the output file (Unix/macOS only).
/// On Windows this is intentionally a no-op.
fn set_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(path) {
            let mut perms = meta.permissions();
            perms.set_mode(perms.mode() | 0o111); // add +x for user/group/other
            let _ = fs::set_permissions(path, perms);
        }
    }
    // On Windows we do nothing -- the output is a macOS binary anyway.
    let _ = path;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::{NamedTempFile, TempDir};

    fn write_temp(content: &str) -> NamedTempFile {
        let mut f = NamedTempFile::new().unwrap();
        write!(f, "{}", content).unwrap();
        f
    }

    #[test]
    fn compile_source_no_inputs() {
        let opts = CompileOptions::default();
        let diag = compile_source(&opts);
        assert!(diag.has_errors());
        assert!(diag.errors().any(|d| d.message.contains("no input files")));
    }

    #[test]
    fn compile_source_missing_file() {
        let mut opts = CompileOptions::default();
        opts.input_files = vec![std::path::PathBuf::from("nonexistent_file_xyz.macc")];
        let diag = compile_source(&opts);
        assert!(diag.has_errors());
    }

    #[test]
    fn compile_source_writes_output() {
        let src  = write_temp("fn main() -> void {}");
        let out_dir = TempDir::new().unwrap();
        let out_path = out_dir.path().join("out.bin");

        let mut opts = CompileOptions::for_file(src.path());
        opts.output_file = out_path.clone();

        let diag = compile_source(&opts);
        assert!(!diag.has_errors(), "{:?}", diag.all());
        assert!(out_path.exists(), "output file was not created");
        let bytes = fs::read(&out_path).unwrap();
        // Verify Mach-O magic at start of file
        assert_eq!(&bytes[0..4], &0xFEED_FACFu32.to_le_bytes());
    }
}
