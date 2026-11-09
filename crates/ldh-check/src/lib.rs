//! Resolution, types, effects (writes, reads, waits) and CFG checks, producing
//! the typed AST and diagnostics.
//!
//! [`check`] takes a program's parsed files and gives a [`CheckedProgram`]
//! (the declarations, the type of every expression, what every name
//! resolves to) and the diagnostics of name resolution and the type system
//! of design part 03. Effects and the CFG checks (part 2) are a later pass
//! over the same program.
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

use ldh_diag::Diagnostic;
use ldh_syntax::Parse;

mod builtins;
mod check;
mod exclusivity;
mod expr;
mod items;
mod members;
mod patterns;
mod program;
mod symbols;
pub mod ty;
mod write;

pub use program::{CheckedProgram, NodeKey, Resolution};
pub use symbols::{CallableSig, Def, FieldSig, KindSig, Symbols, VariantSig};

/// The result of checking a program: the typed program and its diagnostics,
/// in file order, then source order.
pub struct Checked<'a> {
    pub program: CheckedProgram<'a>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Resolves and types the program `files` make up (already parsed; their
/// syntax errors are theirs to report).
pub fn check(files: &[Parse]) -> Checked<'_> {
    let symbols = Symbols::collect(files);
    let writes = exclusivity::param_writes(&symbols, files);
    let mut out = check::Output::default();
    for (i, parse) in files.iter().enumerate() {
        let mut checker = check::Checker::new(&symbols, parse, i, &mut out, &writes);
        for item in parse.file().items() {
            checker.item(&item);
        }
    }
    let mut diagnostics = out.diags;
    diagnostics.sort_by(|a, b| {
        (&a.primary.file, a.primary.start).cmp(&(&b.primary.file, b.primary.start))
    });
    diagnostics.dedup();
    Checked {
        program: CheckedProgram {
            files,
            symbols,
            expr_types: out.expr_types,
            resolutions: out.resolutions,
        },
        diagnostics,
    }
}
