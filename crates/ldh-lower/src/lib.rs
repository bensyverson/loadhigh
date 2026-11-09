//! Lowers the typed AST to LIR: layouts, schedules, banks and the pattern
//! table.
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no threads
//! and no wall clock (design part 07 ▸ Portability).

#[cfg(test)]
mod tests {
    #[test]
    fn crate_builds() {}
}
