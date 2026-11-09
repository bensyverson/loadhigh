//! The `Target` enum and each target's profile (screen, RAM regions, OAM
//! limits, banks, B and E, palettes, frame rate): the one source for check,
//! budget and the interpreter.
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

#[cfg(test)]
mod tests {
    #[test]
    fn crate_builds() {}
}
