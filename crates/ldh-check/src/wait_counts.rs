//! A `wait N`'s count (04 §4: `wait N`, N ≥ 1, counts ticks; leaf
//! `1RMWGH`): an unsigned integer. A count of another type is
//! D-TYPE-MISMATCH (a signed one could be negative, which no tick count
//! is), and a negative constant or one past `u32` D-LITERAL-RANGE; a
//! constant 0 is D-WAIT-ZERO (review rv28 F4). Each is the elaborator's
//! (elab/stmt_leaves.rs ▸ wait_stmt, elab/moved_forms.rs ▸ wait_zero_rule);
//! the walk only types the count's parts.

use ldh_diag::Diagnostic;

/// D-LITERAL-RANGE's remedy for a count of ticks past `u32`, in `wait`
/// and in a handler's `every` (every_zero.rs).
pub(crate) fn count_past_u32(d: Diagnostic) -> Diagnostic {
    d.with_remedy("write a count from 1 to 4294967295")
}
