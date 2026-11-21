//! Turns the CST into canonical text (design part 08 ▸ `ldh fmt`: one
//! canonical form).
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no threads
//! and no wall clock (design part 07 ▸ Portability).

// The I/O lints: clippy.toml lists the std I/O surface, and forbid keeps any
// inner allow from switching them off (crates/ldh/tests/core_crates_do_no_io/).
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

mod flat;
mod layout;
mod lines;
mod render;
mod space;
mod verify;

use ldh_diag::Diagnostic;

/// Why a file was not formatted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FmtError {
    /// The file has syntax errors, or a field after a handler or the
    /// script (D-ORDER): the
    /// formatter writes nothing and reports them.
    Diagnostics(Vec<Diagnostic>),
    /// The formatter's own output failed its check against the source (a
    /// bug in the formatter, never in the program): nothing is written.
    Internal(String),
}

/// The canonical form of `source`, the text of the file `file` names
/// (used in the diagnostics' spans). A file that does not parse, or that
/// puts a field after a handler or the script, is refused with its
/// diagnostics.
pub fn format(file: &str, source: &str) -> Result<String, FmtError> {
    let parse = ldh_syntax::parse(file, source);
    if !parse.errors().is_empty() {
        return Err(FmtError::Diagnostics(parse.errors().to_vec()));
    }
    // The checker's rule (ldh-syntax member_order.rs): the formatter never
    // reorders members, since handler order is semantic.
    let order = ldh_syntax::member_order(&parse);
    if !order.is_empty() {
        return Err(FmtError::Diagnostics(order));
    }
    let toks = flat::flatten(parse.root(), source);
    let text = layout::layout(lines::lines(&toks, source));
    verify::verify(&parse, &text).map_err(FmtError::Internal)?;
    Ok(text)
}
