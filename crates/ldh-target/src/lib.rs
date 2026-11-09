//! The `Target` enum and each target's profile (screen, RAM regions, OAM
//! limits, banks, B and E, palettes, frame rate): the one source for check,
//! budget and the interpreter.
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no threads
//! and no wall clock (design part 07 ▸ Portability).

#[cfg(test)]
mod tests {
    #[test]
    fn crate_builds() {}
}
