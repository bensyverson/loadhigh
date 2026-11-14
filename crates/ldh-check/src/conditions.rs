//! Conditions as clauses (rulings ▸ Forty-seventh round 8, 9 and 13; 02 ▸
//! Notes): the `if` statement, whose branches chain clauses, and `guard`.
//!
//! A test is checked as an `if`'s condition was, and `let x = e` as `if
//! let`'s was, each clause seeing the bindings before it. `let b` keeps
//! `b` the optional it is here: the flow walk (optional_flow.rs) unwraps it
//! where the clause holds, the one narrowing left since rulings ▸
//! Seventy-sixth round 1, so a wait ends it (Forty-seventh round 14). A guard's
//! `else` must leave (optional_clauses.rs ▸ else_block), so its bindings
//! and its tests' `K.alive` guards last to the end of the enclosing block.
//! A `let` clause of a value that is never none is D-NEVER-NONE (rulings ▸
//! Forty-ninth round 25), and so is a `none =>` arm of a match on one: the
//! elaborator's (elab/never_none.rs).

use crate::ty::Ty;

/// Why a value of type `v`, which has no none, is never none.
pub(crate) fn value_why(v: &Ty) -> String {
    match v {
        Ty::IntLit(_) | Ty::FixedLit => "it is a number".to_owned(),
        t => format!("its type is {t}"),
    }
}
