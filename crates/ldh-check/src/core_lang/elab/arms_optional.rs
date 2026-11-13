//! An `if`'s two values under `Nothing` where one is a storable optional,
//! an actor reference's or a `Dir`'s (the optional-chaining design ▸ P2),
//! and the other its plain value or `none`: they meet in the optional,
//! as the plain value fits a place of that type (review rv64b S1: `if c !=
//! none { c } else { d }` with `c: Ball?`, `d: Ball` was D-TYPE-MISMATCH
//! at `d`). A chain's optional value beside a plain one is
//! operands_arms.rs's (03 ▸ Optional references, Revision 83).

use ldh_ir::ast::Type;

use super::{Elab, Lit, Site, Val, Want};

/// Whether `t` is a value whose optional is storable.
fn storable(t: &Type) -> bool {
    matches!(
        t,
        Type::Kind(_) | Type::Protocol(_) | Type::Dir | Type::Frame(_) | Type::Anim(_)
    )
}

/// The storable optional `x` and `y` meet in, where one is that optional
/// or a storable value and the other is the same, its plain value or
/// `none`; None for any other pair.
pub(super) fn storable_meet(x: &Val, y: &Val) -> Option<Type> {
    let ty = |v: &Val| match v {
        Val::Typed(e) => Some(e.ty.clone()),
        _ => None,
    };
    let none = |v: &Val| matches!(v, Val::Lit { lit: Lit::None, .. });
    let plain = |t: Type| match t {
        Type::Optional(inner) if storable(&inner) => Some(*inner),
        t if storable(&t) => Some(t),
        _ => None,
    };
    let opt = |t: Type| Type::Optional(Box::new(t));
    match (ty(x), ty(y)) {
        (Some(a), Some(b)) if a != b => {
            let (pa, pb) = (plain(a)?, plain(b)?);
            (pa == pb).then(|| opt(pa))
        }
        (Some(a), None) if none(y) => plain(a).map(opt),
        (None, Some(b)) if none(x) => plain(b).map(opt),
        _ => None,
    }
}

impl<'a> Elab<'a, '_> {
    /// Values `x` and `y` met in `opt`, from [`storable_meet`]: each fitted
    /// to it, which makes a plain value optional and types `none`.
    #[inline(never)]
    pub(super) fn meet_storable(&mut self, x: Val, y: Val, opt: Type) -> (Val, Val) {
        let x = self.fit(x, &Want::Exactly(opt.clone(), Site::arm("then")));
        let y = self.fit(y, &Want::Exactly(opt, Site::arm("else")));
        (x, y)
    }
}
