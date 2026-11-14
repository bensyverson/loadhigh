//! Test tooling: a home-grown program fuzzer (leaf 3hCllf). No dependency
//! beyond the workspace's own crates: [`rng`] is a seeded SplitMix64,
//! [`mutate`] swaps literals, types, operators, optional and pool forms in a
//! program's tokens so most mutants still parse and resolve, [`minimize`]
//! shrinks a failing program by lines and then by tokens, [`props`] judges
//! one program against the properties checker and interpreter must keep,
//! [`key`] groups its failures by class (a diagnostic's catalog template,
//! with the program's own text and names abstracted), and [`campaign`]
//! runs a fixed number of cases from a fixed seed.
//!
//! The properties, in order of value: (1) a program `ldh check` accepts has
//! a typed AST and runs in ldh-interp with no Unsupported stop (other than
//! the constructs [`props::NOT_YET_BUILT`] names) and no panic; (2) the
//! typed AST keeps design part 12 ▸ The typed AST's guarantees
//! ([`typed_ast`]). A third, that today's checker and the elaborator agree,
//! was retired at the cut-over, when the checker became the elaborator.
//!
//! A core crate: it takes source text in and hands structures out, so the
//! interpreter-versus-ROM oracle can reuse it; the tests that read the
//! corpus from disk live in `crates/ldh/tests/it/fuzz/`.

// The I/O lints: clippy.toml lists the std I/O surface, and forbid keeps any
// inner allow from switching them off (crates/ldh/tests/core_crates_do_no_io/).
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

pub mod campaign;
pub mod key;
pub mod minimize;
pub mod mutate;
mod mutate_forms;
pub mod props;
pub mod rng;
mod tokens;
mod typed_assets;
pub mod typed_ast;
mod typed_fit;
mod typed_stmt;

pub use campaign::{Campaign, Find, Report, SeedProgram};
pub use minimize::minimize;
pub use mutate::{Edit, MutationKind, edits, mutate, mutate_once};
pub use props::{Failure, Property, judge};
pub use rng::Rng;
