//! # maccintosh
//!
//! The Maccintosh command-line compiler driver.
//!
//! ```text
//! USAGE:
//!   maccintosh build [OPTIONS] <FILE>...
//!   maccintosh check [OPTIONS] <FILE>...
//!   maccintosh dump-ast [OPTIONS] <FILE>
//!   maccintosh dump-tokens [OPTIONS] <FILE>
//!   maccintosh clean
//!   maccintosh version
//! ```

mod cli;
mod render;

fn main() {
    // Initialise logging. MACCINTOSH_LOG (or RUST_LOG) controls the filter.
    env_logger::Builder::from_env(
        env_logger::Env::new()
            .filter_or("MACCINTOSH_LOG", "warn"),
    )
    .format_timestamp(None)
    .init();

    let exit_code = cli::run();
    std::process::exit(exit_code);
}
