//! `none` as an operand where no type or optional meets it (review rv63 F5
//! and F6), worded as today's checker words it (none_operand.rs): beside a
//! literal, which has no type of its own, it is expected as a number (an
//! integer under a bitwise operator or `%`); beside another `none` in a
//! comparison as an optional, at the right side; under any other operator
//! at the left side alone; as a shift's value, as an integer. Each was
//! D-ANNOTATION-NEEDED with an example naming a kind the program never
//! declared (`let w: Walker? = none`), or, on a shift's left, words calling
//! `none` a fixed-point literal.

use ldh_diag::Code;
use ldh_ir::ast::{Origin, Type};

use super::operands::At;
use super::{Elab, Lit, Reported, Val};
use crate::none_operand::{NONE_AS_INTEGER, NONE_BESIDE_NONE, untyped_want};

/// The type `none` is expected as beside a typed partner of type `t` that
/// no other row gives it one: `t` itself, for a value with no none (a
/// `bool`, an enum, a record, a union, text, an array, a tile kind, a map,
/// an animation); for a reference that is not optional, its optional,
/// since testing it is D-NEVER-NONE's (today's flow walk, optional_conds.rs),
/// not a mismatch. None for a pool, which is pool_params.rs's, and for no
/// value.
pub(super) fn none_partner(t: &Type) -> Option<Type> {
    match t {
        Type::Unit | Type::Optional(_) | Type::Pool(_) | Type::ProtocolPool(_) => None,
        Type::Kind(_) | Type::Protocol(_) => Some(Type::Optional(Box::new(t.clone()))),
        t => Some(t.clone()),
    }
}

impl<'a> Elab<'a, '_> {
    /// Two literals `a` and `b` under `at`, one of them `none` at least.
    #[inline(never)]
    pub(super) fn fold_none(
        &mut self,
        at: &At,
        (a, ao): (Lit, Origin),
        (b, bo): (Lit, Origin),
    ) -> Val {
        let why = match (a, b) {
            (Lit::None, Lit::None) if at.compares() => self.none_mismatch(
                bo,
                ("an optional", "a comparison with none".to_owned()),
                NONE_BESIDE_NONE,
            ),
            (Lit::None, _) => self.none_beside_literal(at, ao, bo),
            _ => self.none_beside_literal(at, bo, ao),
        };
        Val::unknown(at.whole, why)
    }

    /// `l op r`, both waiting, an `if` of literals among them and `none`
    /// in either: a side that is `none` itself is refused once, beside the
    /// other as a literal; else each `none` among an `if`'s values, as
    /// today's checker reports each (none_operand.rs ▸ none_values).
    #[inline(never)]
    pub(super) fn none_pending(&mut self, at: &At, l: Val, r: Val) -> Val {
        let (lo, ro) = (l.origin(), r.origin());
        if let Val::Lit { lit: Lit::None, .. } = l {
            let why = self.none_beside_literal(at, lo, ro);
            return Val::unknown(at.whole, why);
        }
        if let Val::Lit { lit: Lit::None, .. } = r {
            let why = self.none_beside_literal(at, ro, lo);
            return Val::unknown(at.whole, why);
        }
        let mut first = None;
        for (side, partner) in [(l, ro), (r, lo)] {
            let Val::Pending(p) = side else {
                continue;
            };
            let mut leaf = |s: &mut Self, lit: Lit, o: Origin| {
                if lit != Lit::None {
                    return Val::Lit { lit, origin: o };
                }
                let why = s.none_beside_literal(at, o, partner);
                first.get_or_insert(why);
                Val::unknown(o, why)
            };
            let _ = self.map_pending_each(*p, at.whole, &mut leaf);
        }
        match first {
            Some(why) => Val::unknown(at.whole, why),
            None => {
                let why = self.defect(at.whole, "a none among values not found".to_owned());
                Val::unknown(at.whole, why)
            }
        }
    }

    /// `none` at `none` beside the literal (or `none`) at `partner`.
    fn none_beside_literal(&mut self, at: &At, none: Origin, partner: Origin) -> Reported {
        let (want, remedy) = untyped_want(at.op);
        let place = if at.compares() {
            format!("a comparison with {}", self.text(partner))
        } else {
            format!("operand of {}", at.text)
        };
        self.none_mismatch(none, (want, place), remedy)
    }

    /// `none` at `none` as a shift's value.
    #[inline(never)]
    pub(super) fn shifted_none(&mut self, at: &At, none: Origin) -> Val {
        let place = format!("operand of {}", at.text);
        let why = self.none_mismatch(none, ("an integer", place), NONE_AS_INTEGER);
        Val::unknown(at.whole, why)
    }

    /// D-TYPE-MISMATCH at `none`, expected as `want` in `place`.
    pub(super) fn none_mismatch(
        &mut self,
        none: Origin,
        (want, place): (&str, String),
        remedy: &str,
    ) -> Reported {
        let d = self
            .catalog(
                Code::TypeMismatch,
                none,
                &[
                    ("want", want),
                    ("place", &place),
                    ("got", "none"),
                    ("expr", "none"),
                ],
            )
            .with_remedy(remedy);
        self.report(d)
    }
}
