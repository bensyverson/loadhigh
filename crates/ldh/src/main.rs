//! `ldh`, the thin executable: argv to [`ldh::run`] to output; it holds no
//! decisions (design part 07 ▸ Rust workspace).

use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = ldh::run(&args);
    // A closed pipe (`ldh help | head`) is not an error worth a panic.
    let _ = std::io::stdout().write_all(out.stdout.as_bytes());
    let _ = std::io::stderr().write_all(out.stderr.as_bytes());
    ExitCode::from(out.exit.code())
}
