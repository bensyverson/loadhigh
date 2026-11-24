//! `rand`'s bounds are whole numbers (04 §6 ▸ `rand`, Revision 1760): a
//! `px` or `fx` bound is D-TYPE-MISMATCH at that bound, because neither
//! executor draws a fixed-point number. The draw's own type is the
//! integer one; builtin_calls.rs ▸ rand types it so beside a fixed-point
//! place too, and the place then refuses it.

use ldh_ir::ast::Type;
use ldh_tables::Scalar;

use super::report::{Expected, Repair, Shape};
use super::{Elab, Site, Val, Work};

impl<'a> Elab<'a, '_> {
    /// The poison for a `rand` one of whose typed bounds `l` and `r` is
    /// fixed point, after reporting the first such bound; None where both
    /// are not.
    pub(super) fn rand_fixed_bound(&mut self, l: &Val, r: &Val) -> Option<Val> {
        let (bound, param) = [(l, "a"), (r, "b")].into_iter().find(
            |(v, _)| matches!(v, Val::Typed(e) if matches!(e.ty, Type::Scalar(s) if s.fixed())),
        )?;
        let Val::Typed(e) = bound else { return None };
        // `round(x) as u8` is the conversion every fixed-point remedy
        // teaches; the draw's width is the author's to choose.
        let why = self.mismatch(
            Expected::Integer,
            &Work::Known(e.ty.clone()),
            e.origin,
            &Site::argument(param, "rand"),
            (Repair::Rounded(Scalar::U8), Shape::of(&e.kind)),
        );
        Some(Val::unknown(e.origin, why))
    }
}
