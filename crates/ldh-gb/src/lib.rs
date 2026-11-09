//! Turns LIR into RGBDS assembly text; holds the hardware layer's assembly as
//! embedded files and emits the `.sym`.
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no threads
//! and no wall clock (design part 07 ▸ Portability).

#[cfg(test)]
mod tests {
    #[test]
    fn crate_builds() {}
}
