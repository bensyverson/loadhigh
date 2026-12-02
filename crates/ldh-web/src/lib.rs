//! The interpreter player for a browser: a game's files in memory in, an
//! RGBA frame out, over the same [`ldh_player::Live`] loop `ldh play` runs.
//!
//! The library half ([`Files`], [`Game`]) is safe Rust and holds what the
//! binding needs and nothing a host decides: no clock (the page hands
//! elapsed milliseconds in), no file system (a map of path to bytes), no
//! gbcli (ldh-art converts the art). The [`exports`] module is the
//! C-ABI surface for wasm32: one line each over [`Game`], and the only
//! place this crate uses `unsafe`.
//!
//! No `std::time::Instant` or `SystemTime` anywhere in this crate's path:
//! on wasm32-unknown-unknown they panic at run time, and the lints below
//! forbid them.

// The I/O lints, as the core crates hold them (clippy.toml lists the std I/O
// surface, `Instant` and `SystemTime` among it, which panic on wasm32 at run
// time); forbid keeps any inner allow from switching them off.
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

mod files;
mod game;
mod setup;

// The raw pointers of the wasm boundary need `unsafe`, which the crate's
// own lint table (Cargo.toml) denies everywhere else.
#[allow(unsafe_code)]
pub mod exports;

pub use files::Files;
pub use game::{Game, key_code, key_from_code};
