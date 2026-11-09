//! The asset manifest: resolves names to files, computes handles and calls
//! gbcli for conversion.
//!
//! A host crate: one of the three that may touch files, gbcli and the clock
//! (design part 07 ▸ Portability).

#[cfg(test)]
mod tests {
    #[test]
    fn crate_builds() {}
}
