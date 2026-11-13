//! A typed value meeting its want (part 12 ▸ Typing, judge 1): the
//! implicit conversions, each an explicit node, and the refusals. No other
//! conversion is implicit.

use ldh_ir::ast::{Conversion, Expr as Typed, Type};
use ldh_tables::Scalar;

use super::decls::int_ty;
use super::fit::convert;
use super::report::{Expected, Repair, Shape};
use super::{Elab, Site, Val, Want, Work};

impl<'a> Elab<'a, '_> {
    #[inline(never)]
    pub(super) fn fit_typed(&mut self, e: Typed, want: &Want) -> Val {
        let site = match want {
            Want::Exactly(_, s) | Want::Bool(s) | Want::Integer(s) | Want::Unsigned(s) => s,
            Want::Nothing => return Val::Typed(e),
        };
        // A call with no result is D-NO-RESULT, today's checker's and no
        // judge's, and nothing more (rulings ▸ Fifty-eighth round).
        if e.ty == Type::Unit && !matches!(want, Want::Exactly(Type::Unit, _)) {
            let why = self.elsewhere(e.origin, "a value with no result");
            return Val::unknown(e.origin, why);
        }
        // A chain's optional value is used up where it stands (03:41).
        if let Some(inner) = chained_value(&e.ty) {
            let why = self.optional_result(e.origin, inner, site);
            return Val::unknown(e.origin, why);
        }
        match want {
            Want::Exactly(t, site) if site.emit.is_some() => self.emitted(e, t, site),
            Want::Exactly(t, site) => self.typed_place(e, t, site),
            Want::Bool(site) => match e.ty {
                Type::Scalar(Scalar::Bool) => Val::Typed(e),
                _ => self.refused(e, Expected::Bool, site),
            },
            Want::Integer(site) => self.integer_place(e, false, site),
            Want::Unsigned(site) => self.integer_place(e, true, site),
            Want::Nothing => Val::Typed(e),
        }
    }

    /// `e` where any integer (or only an unsigned one) is expected.
    fn integer_place(&mut self, e: Typed, unsigned: bool, site: &Site) -> Val {
        let e = index_as_integer(e);
        let expected = if unsigned {
            Expected::Unsigned
        } else {
            Expected::Integer
        };
        match e.ty {
            Type::Scalar(s) if s.integer() && !(unsigned && s.signed()) => Val::Typed(e),
            // An `fx` rounds into a `u8`, a `px` into a `u16`, which hold
            // their whole parts (wait_counts.rs).
            Type::Scalar(Scalar::Fx) => {
                self.refused_as(e, expected, Repair::Rounded(Scalar::U8), site)
            }
            Type::Scalar(Scalar::Px) => {
                self.refused_as(e, expected, Repair::Rounded(Scalar::U16), site)
            }
            _ => self.refused(e, expected, site),
        }
    }

    /// `e` where a place of type `t` is expected.
    fn typed_place(&mut self, e: Typed, t: &Type, site: &Site) -> Val {
        if e.ty == *t {
            return Val::Typed(e);
        }
        // A compound assignment's result reports the core form's code in
        // its own wording (rulings ▸ Sixty-seventh round 2).
        if super::compound_report::is_compound(e.origin)
            && let Some(v) = self.compound_store(&e, t, site)
        {
            return v;
        }
        let got = e.ty.clone();
        match (&got, t) {
            (Type::Index(..) | Type::Row(..), Type::Scalar(s)) if s.integer() => {
                self.typed_place(index_as_integer(e), t, site)
            }
            (Type::Scalar(from), Type::Scalar(to)) => self.scalar_into(e, *from, *to, site),
            (Type::Row(table, _), Type::Record(r)) if self.decls.row_record(*table) == Some(*r) => {
                Val::Typed(convert(e, Conversion::RowRecord, t.clone()))
            }
            (Type::Vel2, Type::V2) => Val::Typed(convert(e, Conversion::Vel2ToV2, Type::V2)),
            (Type::V2, Type::Vel2) => {
                self.refused_as(e, Expected::Type(t), Repair::Components, site)
            }
            (Type::Array(_, n), Type::Array(_, m)) if n != m => {
                self.refused_as(e, Expected::Type(t), Repair::Length, site)
            }
            (Type::Kind(k), Type::Protocol(p)) if self.decls.conforms(*k, *p) => Val::Typed(e),
            // A map handle of one tileset where a bare `map` of any is
            // expected: the same handle, so no node (rulings ▸ Sixty-seventh
            // round 9).
            (Type::Map(_), Type::Asset(ldh_ir::ast::AssetKind::Map)) => Val::Typed(e),
            (Type::Protocol(_), Type::Protocol(p)) if self.decls.is_root_protocol(*p) => {
                Val::Typed(e)
            }
            // A pool passed where a protocol's pool parameter is (03 ▸ Pool
            // parameters): its kind conforms, or the parameter is `pool
            // Actor`; a pool parameter is passed on the same way.
            (Type::Pool(k), Type::ProtocolPool(p)) if self.decls.conforms(*k, *p) => Val::Typed(e),
            (Type::ProtocolPool(_), Type::ProtocolPool(p)) if self.decls.is_root_protocol(*p) => {
                Val::Typed(e)
            }
            (Type::Optional(g), Type::Optional(w)) if self.reference_into(g, w) => Val::Typed(e),
            (g, Type::Optional(w)) if g == &**w || self.reference_into(g, w) => {
                Val::Typed(convert(e, Conversion::Some, t.clone()))
            }
            // A frame or animation named bare that is also a member of the
            // expected type is D-BARE-MEMBER, today's checker's and no
            // judge's (shadows_frame.rs): no second error.
            (Type::Frame(_) | Type::Anim(_), t)
                if self.decls.member(t, self.text(e.origin)).is_some() =>
            {
                let why = self.elsewhere(e.origin, "a frame named like a member");
                Val::unknown(e.origin, why)
            }
            (Type::Optional(g), w) if self.reference_into(g, w) || **g == *w => {
                // Never unwrapped here: `if let` and `guard let` bind a plain
                // reference (rulings ▸ Seventy-sixth round 1). Today's
                // checker judges a named optional passed or stored so not
                // at all (a pool's subscript and a chain are
                // chain_misuse.rs ▸ optional_reference_escapes'), so the
                // refusal waits on a ruling; a defect keeps the typed AST
                // from a program today's checker accepts.
                let why = self.defect(
                    e.origin,
                    "an optional reference where a plain one is expected: today's checker does \
                     not judge it"
                        .to_owned(),
                );
                Val::unknown(e.origin, why)
            }
            _ => self.refused(e, Expected::Type(t), site),
        }
    }

    /// Whether a reference of type `g` stands where reference type `w` is
    /// expected: a kind where a protocol it conforms to is (a reference is
    /// one reference whatever it is seen as, so no node), any protocol
    /// where the root `Actor` is.
    fn reference_into(&self, g: &Type, w: &Type) -> bool {
        match (g, w) {
            (Type::Kind(k), Type::Protocol(p)) => self.decls.conforms(*k, *p),
            (Type::Protocol(_), Type::Protocol(p)) => self.decls.is_root_protocol(*p),
            _ => false,
        }
    }

    /// A number of type `from` where one of type `to` is expected (04 §6).
    fn scalar_into(&mut self, e: Typed, from: Scalar, to: Scalar, site: &Site) -> Val {
        let t = Type::Scalar(to);
        match (from, to) {
            (f, w) if f.integer() && w.integer() => {
                // Into any integer holding all its values, whatever the
                // signedness (rulings ▸ Fifty-ninth round 1).
                if int_ty(f).fits_in(int_ty(w)) {
                    Val::Typed(convert(e, Conversion::Widen, t))
                } else {
                    let clamp =
                        crate::narrowing::int_clamp(self.text(e.origin), int_ty(f), int_ty(w));
                    self.narrowed(e, (f, w), &clamp, site)
                }
            }
            (Scalar::Fx, Scalar::Px) => Val::Typed(convert(e, Conversion::Widen, t)),
            (Scalar::Px, Scalar::Fx) => {
                // fx's greatest value written exactly (write.rs).
                let clamp = format!("clamp({}, -128, 127.99609375)", self.text(e.origin));
                self.narrowed(e, (from, to), &clamp, site)
            }
            (Scalar::Bool, w) if w.integer() => {
                self.refused_as(e, Expected::Type(&t), Repair::ExactAs(w), site)
            }
            (f, w) if f.fixed() && w.integer() => {
                self.refused_as(e, Expected::Type(&t), Repair::Rounded(w), site)
            }
            _ => self.refused(e, Expected::Type(&t), site),
        }
    }

    /// An `emit`'s value against its payload type `t`: the same type, as
    /// two typed values of one event's `emit`s must be (events.rs ▸
    /// admit; 04 Revision 38), so no conversion is inserted.
    fn emitted(&mut self, e: Typed, t: &Type, site: &Site) -> Val {
        if e.ty == *t {
            Val::Typed(e)
        } else {
            self.refused(e, Expected::Type(t), site)
        }
    }

    fn narrowed(
        &mut self,
        e: Typed,
        (from, to): (Scalar, Scalar),
        clamp: &str,
        site: &Site,
    ) -> Val {
        let why = self.narrowing((from.name(), to.name()), e.origin, site, clamp);
        Val::unknown(e.origin, why)
    }

    fn refused(&mut self, e: Typed, want: Expected<'_>, site: &Site) -> Val {
        let repair = self.repair(want, &Work::Known(e.ty.clone()));
        self.refused_as(e, want, repair, site)
    }

    fn refused_as(&mut self, e: Typed, want: Expected<'_>, repair: Repair, site: &Site) -> Val {
        let shape = Shape::of(&e.kind);
        let why = self.mismatch(
            want,
            &Work::Known(e.ty.clone()),
            e.origin,
            site,
            (repair, shape),
        );
        Val::unknown(e.origin, why)
    }
}

/// The value type of a chain's optional value: an optional of anything but
/// a reference or a `Dir`, which are storable (chain_misuse.rs ▸
/// is_chained_value), a frame or an animation.
pub(super) fn chained_value(t: &Type) -> Option<&Type> {
    match t {
        Type::Optional(inner) => match &**inner {
            Type::Kind(_) | Type::Protocol(_) | Type::Dir | Type::Frame(_) | Type::Anim(_) => None,
            inner => Some(inner),
        },
        _ => None,
    }
}

/// `e` read as its integer where it is an `Index` or `Row`.
fn index_as_integer(e: Typed) -> Typed {
    match e.ty {
        Type::Index(_, w) | Type::Row(_, w) => {
            convert(e, Conversion::IndexInt, Type::Scalar(w.scalar()))
        }
        _ => e,
    }
}
