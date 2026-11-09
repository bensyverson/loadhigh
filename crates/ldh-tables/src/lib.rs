//! The arithmetic primitives (fx and px multiply, `as`, division) and SIN, ATAN
//! and rand: one source for both executors.
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no threads
//! and no wall clock (design part 07 ▸ Portability).

#[cfg(test)]
mod tests {
    #[test]
    fn crate_builds() {}
}
