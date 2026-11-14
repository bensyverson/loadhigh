//! `none` as a plain binary operand where no optional meets it (`n +
//! none`, `n == none`, `b && none`, `n << none`, `3 + none`, `none <<
//! n`, `none == none`): D-TYPE-MISMATCH at the `none`, worded as the
//! elaborator words each (part 12 ▸ Typing; leaf `U1MzwO`; review rv63 F4
//! to F7). 08 Revision 116 refused the compound form, `n += none`
//! (mismatch.rs ▸ compound_none). Beside a typed value `none` is expected
//! as that value's type (a scaled vector's component for `p * none`), as
//! a `bool` under `&&` or `||`, as an unsigned count on a shift's right
//! and an integer on its left; beside a literal, which has no type of its
//! own, as a number (an integer under a bitwise operator or `%`); beside
//! another `none` in a comparison, as an optional. An `if` of literals
//! standing as an operand has each `none` among its values judged so.

use ldh_syntax::ast::BinOp;

/// The remedy for `none` as an operand of `&&` or `||`, in both checkers:
/// 08's "convert it (as)" cannot be followed, since no `as` turns `none`
/// into a `bool`.
pub(crate) const NONE_IN_LOGIC: &str = "write a bool here; none is no bool";

/// The remedy for `none` as a shift's count (`n << none`, `n <<= none`),
/// in both checkers: no `as` turns `none` into a number either.
/// The remedy for `none` killed (`kill none`, or a `none` value of a
/// kill's `if` or `??`: review rv66b F3, F4).
pub(crate) const NONE_KILLED: &str = "kill an actor here; none is no actor";

/// What `kill none` expects, and where, as D-TYPE-MISMATCH names them.
pub(crate) const KILL_WANTS: (&str, &str) = ("an actor", "kill");

pub(crate) const NONE_AS_COUNT: &str = "write an unsigned integer here; none is no number";

/// The remedy for `none` where an integer is expected: a shift's value, or
/// an operand of a bitwise operator or `%` beside a literal or `none`.
pub(crate) const NONE_AS_INTEGER: &str = "write an integer here; none is no number";

/// The remedy for `none` beside a literal or `none` under arithmetic or a
/// comparison, where a number is expected.
pub(crate) const NONE_AS_NUMBER: &str = "write a number here; none is no number";

/// The remedy for `none` compared with `none`: only an optional is
/// compared with `none`, and two nones are always equal.
pub(crate) const NONE_BESIDE_NONE: &str =
    "compare an optional with none; two nones are always equal";

/// Whether `place` is an operand of `&&` or `||`, as both checkers word it.
pub(crate) fn logic_operand(place: &str) -> bool {
    matches!(place, "operand of &&" | "operand of ||")
}

/// Whether `place` is a shift's count (`count of <<`, `count of >>=`), as
/// both checkers word it.
pub(crate) fn shift_count(place: &str) -> bool {
    place.starts_with("count of <<") || place.starts_with("count of >>")
}

/// What `none` is expected as where neither a type nor an optional meets
/// it under `op`, with its remedy: an integer under a shift, a bitwise
/// operator or `%`, else a number.
pub(crate) fn untyped_want(op: BinOp) -> (&'static str, &'static str) {
    match op {
        BinOp::Shl | BinOp::Shr | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Rem => {
            ("an integer", NONE_AS_INTEGER)
        }
        _ => ("a number", NONE_AS_NUMBER),
    }
}
