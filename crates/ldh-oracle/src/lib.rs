//! Drives gbcli by its protocol and compares traces.
//!
//! A host crate: one of the three that may touch files, gbcli and the clock
//! (design part 07 ▸ Portability). Comparison ([`compare`]) is
//! target-neutral, over ldh-ir's trace types; the harness ([`gbcli`]) is
//! the `dmg` target's, and turns a ROM run into those types (07 ▸ Rust
//! workspace, the target seam).

mod compare;
pub mod gbcli;

pub use compare::{
    Comparison, Divergence, FieldValue, PathDivergence, Scope, compare, flatten, owner_of,
    scoped_by,
};
