//! A ring method that changes its ring (03 ▸ ring: `push`, `pop`,
//! `clear`) is a write to the ring's place, so on a read-only parameter it
//! is D-PARAM-READONLY just as `h = []` is (03 ▸ Parameters). A call
//! statement's receiver base is resolved here too, for the effect pass.

/// The methods of `ring<T, N>` that change the ring, and those that read
/// it (03 ▸ ring).
pub const RING_WRITES: &[&str] = &["push", "pop", "clear"];
pub const RING_READS: &[&str] = &["size", "top"];

/// Every member of a ring, each a call, in 03's order (03 ▸ ring).
pub(crate) const CALLS: &[&str] = &["push", "pop", "top", "size", "clear"];

/// The remedy for a ring member that is no call: what a ring has.
pub(crate) const MEMBERS_REMEDY: &str = "a ring has push, pop, top, size and clear, each a call";

/// D-OPTIONAL-RESULT's remedy where local `name` would hold `value`, a
/// ring's `T?` (rulings ▸ Seventy-third round 7: unwrapped by `let … else`,
/// 03:40, or given a default), `default` the default for `T` where one
/// reads naturally. Shared with the elaborator (elab/stmts.rs), so both
/// word it alike.
pub(crate) fn held_remedy(name: &str, value: &str, default: Option<&str>) -> String {
    let unwrap = format!("unwrap it: let {name} = {value} else {{ … }}");
    match default {
        Some(d) => format!("{unwrap}, or give a default: let {name} = {value} ?? {d}"),
        None => unwrap,
    }
}
