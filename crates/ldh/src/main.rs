//! `ldh`, the thin executable: argv to [`ldh::run`] to output; it holds no
//! decisions (design part 07 ▸ Rust workspace).

use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    // As the OS gives them: an argument that is not UTF-8 is ldh::run's
    // usage error, where std::env::args would panic.
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let out = ldh::run(&args);
    // A closed pipe (`ldh help | head`) is not an error worth a panic.
    let _ = std::io::stdout().write_all(out.stdout.as_bytes());
    let _ = std::io::stderr().write_all(out.stderr.as_bytes());
    ExitCode::from(out.exit.code())
}
