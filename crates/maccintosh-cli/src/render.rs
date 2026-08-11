//! Renders [`Diagnostics`] to stderr in a readable, coloured format.
//!
//! Output format:
//! ```text
//! src/main.macc:3:5: error[lex]: unexpected character '$'
//! src/main.macc:7:1: error[parse]: expected `{` but found `}`
//! ```

use colored::Colorize;
use maccintosh_core::{Diagnostic, Diagnostics, Severity};

/// Prints all diagnostics in `diag` to stderr.
pub fn render_diagnostics(diag: &Diagnostics) {
    for d in diag.all() {
        render_one(d);
    }
}

fn render_one(d: &Diagnostic) {
    // Build the location prefix
    let mut loc = String::new();
    if let Some(file) = &d.file {
        loc.push_str(&file.display().to_string());
        if let Some(span) = &d.span {
            if !span.is_synthetic() {
                loc.push_str(&format!(":{}:{}", span.line, span.col));
            }
        }
        loc.push_str(": ");
    }

    // Colour the severity label
    let label = match d.severity {
        Severity::Error   => format!("error[{}]", d.kind).red().bold().to_string(),
        Severity::Warning => format!("warning[{}]", d.kind).yellow().bold().to_string(),
        Severity::Note    => format!("note[{}]", d.kind).cyan().to_string(),
    };

    eprintln!("{}{}: {}", loc, label, d.message);
}
