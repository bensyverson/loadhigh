//! Places and writes: what may be assigned (D-LET-REASSIGNED,
//! D-PARAM-READONLY, D-ROM-WRITE, D-PROTOCOL-FIELD-READONLY) and whether a
//! value fits where it goes (D-NARROWING, D-LITERAL-RANGE,
//! W-INEXACT-LITERAL).

use ldh_syntax::ast::{AssignStmt, BinOp, Expr, Place, PlaceSeg};

use crate::check::{Checker, LocalKind, Owner};
use crate::program::Resolution;
use crate::symbols::Def;
use crate::ty::{AssetKind, Ty};
use crate::{binary, builtins};

impl<'a> Checker<'a, '_> {
    pub fn assign(&mut self, a: AssignStmt<'a>) {
        let Some(place) = a.place() else { return };
        let mut target = self.place(place, true);
        let Some(value) = a.value() else { return };
        if let Some(op) = a.op() {
            // `x op= v` reads `x` too.
            self.register_place_read(place);
            self.compound_literal_target(place, &mut target);
            // `x op= v` is `x = x op v`, so the value is an operand of `op`:
            // against an integer place a literal (or `rand`) takes the
            // place's type, as a literal operand takes the other operand's
            // (04 ▸ 6); against any other, nothing expects a type, so
            // `spot += .up` on a `v2` asks for one. A bitwise operator's
            // operands must be integers. The other operators' results are
            // not typed against the place yet. A tuple added to a `v2` or
            // `vel2` takes its type (rulings ▸ Forty-third round 4).
            let v = match target {
                Ty::Int(_) => self.expr_expecting(value, &target),
                Ty::V2 | Ty::Vel2 if crate::tuples::is_tuple(value) => {
                    self.expr_expecting(value, &target)
                }
                _ => self.expr(value),
            };
            if self.compound_none(&target, value) {
                return;
            }
            let parts = [(Some(place.0), &target), (Some(value.syntax()), &v)];
            if self.optional_operand_nodes(&parts) {
                return;
            }
            if binary::is_bitwise(op) || op == BinOp::Rem {
                // `x %= e` runs in `x`'s type (04 ▸ 6, compound
                // assignment), so only a fixed-point place has no remainder.
                let v = if op == BinOp::Rem { &Ty::Unknown } else { &v };
                self.integer_operands(op, [(Some(place.0), &target), (Some(value.syntax()), v)]);
            }
            return;
        }
        let v = self.assigned_value(place, value, &target);
        let write = crate::literal_widen::Widening::Assign(a.0.text().trim());
        self.promote_by_assignment(place, &v, &mut target, write);
        self.value_into(&target, &v, value);
    }

    /// Types a place; with `write`, checks that it may be written.
    pub fn place(&mut self, p: Place<'a>, write: bool) -> Ty {
        let Some(base) = p.base() else {
            return Ty::Unknown;
        };
        self.shadows_frame(base);
        let segs = p.segments();
        let key = self.key(p.0);
        let text = p.0.text();
        let ty;
        if let Some(l) = self.local(base.text).cloned() {
            ty = l.ty.clone();
            let res = if matches!(l.kind, LocalKind::Param { .. }) {
                Resolution::Param
            } else {
                Resolution::Local
            };
            self.out.resolutions.insert(key, res);
            if write && !segs.is_empty() && matches!(l.ty, Ty::Row(..)) {
                return self.row_local_write(p, &l);
            }
            // A write to a `let`, a binder or a read-only parameter is the
            // elaborator's (`place`: D-LET-REASSIGNED, D-PARAM-READONLY).
        } else if let Some(t) = self.owner_field(base.text) {
            self.out.resolutions.insert(key, Resolution::OwnerField);
            ty = t;
        } else if let (Owner::Actor(k), true) = (self.owner, base.text == "self") {
            self.out.resolutions.insert(key, Resolution::Builtin);
            ty = Ty::Kind(k.to_owned());
        } else if let (Owner::Actor(_), Some(t)) = (self.owner, self.own_actor_field(base.text)) {
            self.out.resolutions.insert(key, Resolution::ActorField);
            ty = t;
        } else if let Some(def) = self.syms.def(base.text) {
            self.out.resolutions.insert(key, Resolution::Item(def));
            ty = match def {
                // The elaborator's D-LET-REASSIGNED and D-ROM-WRITE.
                Def::Const if write => Ty::Unknown,
                Def::Table if write && !segs.is_empty() => return Ty::Unknown,
                Def::Kind => {
                    if let Some(PlaceSeg::Field(f)) = segs.first()
                        && f.text != "alive"
                    {
                        let verb = if write { "written" } else { "read" };
                        let access = format!("{text} {verb}");
                        self.single_kind(base.text, p.0, &access, Some(f.text));
                    }
                    Ty::Kind(base.text.to_owned())
                }
                // `road[0] = 1`: a raster is no array (raster.rs).
                // The elaborator's D-TYPE-MISMATCH.
                Def::Raster if matches!(segs.first(), Some(PlaceSeg::Index(_))) => {
                    return self.walk_segments(Ty::Unknown, &segs, text, p.0.range().0, write);
                }
                Def::Module if segs.is_empty() => return self.module_as_value(base),
                Def::Module => return self.std_place(base.text, &segs, text, p.0, write),
                Def::Imported if write => self.imported_place(base),
                Def::Scene => {
                    let Some(PlaceSeg::Field(f)) = segs.first() else {
                        return Ty::Unknown;
                    };
                    let t = self.checked_scene_field(base.text, *f);
                    return self.walk_segments(t, &segs[1..], text, p.0.range().0, write);
                }
                Def::Asset(AssetKind::Sprite) => {
                    if let Some(t) = self.sprite_place(base.text, &segs, p.0) {
                        let start = p.0.range().0;
                        return self.walk_segments(t, &segs[1..], text, start, write);
                    }
                    self.def_value(def, base, p.0)
                }
                d => self.def_value(d, base, p.0),
            };
        } else {
            if builtins::value(base.text).is_none() {
                self.unknown(base);
            } else {
                // `camera.x` resolves as the name `camera` does (expr.rs).
                self.out.resolutions.insert(key, Resolution::Builtin);
            }
            if let Some(PlaceSeg::Field(f)) = segs.first()
                && let Some(t) = builtins::member(base.text, f.text)
            {
                return self.walk_segments(t, &segs[1..], text, p.0.range().0, write);
            }
            // `camera.x = 4`: a member of the value's type (builtins.rs).
            ty = builtins::value(base.text).unwrap_or(Ty::Unknown);
        }
        // A place's type entry is its base's, as its resolution is
        // (program.rs), so the effects pass need not work it out again.
        if ty.is_known() {
            self.out.expr_types.insert(key, ty.clone());
        }
        self.walk_segments(ty, &segs, text, p.0.range().0, write)
    }

    pub(crate) fn walk_segments(
        &mut self,
        mut ty: Ty,
        segs: &[PlaceSeg<'a>],
        text: &str,
        place_start: usize,
        mut write: bool,
    ) -> Ty {
        let mut rom = false;
        let mut chained = false;
        // Only the first unchecked link of a place is reported: each later
        // one quotes a longer prefix (review rv31 F9).
        let mut unchecked = false;
        for seg in segs {
            ty = match seg {
                PlaceSeg::Field(f) => {
                    if chained && !unchecked {
                        unchecked = self.place_mid_chain(&ty, *f, text, place_start);
                    }
                    // A row's fields are its table's, in ROM (review rv26 F9;
                    // the elaborator's D-ROM-WRITE).
                    if write && matches!(ty, Ty::Row(..)) {
                        (write, rom) = (false, true);
                    }
                    let present = crate::optional_chain::present(&ty).clone();
                    self.checked_member(if chained { &present } else { &ty }, *f)
                }
                // Through a chain: the member when present (design ▸ P7).
                PlaceSeg::OptField(f) => {
                    chained = true;
                    let link = std::mem::replace(&mut ty, Ty::Unknown);
                    self.place_link(link, *f, text, place_start)
                }
                PlaceSeg::Index(e) => {
                    self.place_index(*e);
                    crate::optional_chain::element(&ty)
                }
            };
        }
        if rom { Ty::Unknown } else { ty }
    }

    /// A value `e`, of type `v`, held in a place of type `target`: the
    /// checks no judge owns, a named optional reference passed or stored
    /// where a plain one is expected (optional_escapes.rs), each value of an
    /// `if` alone. Whether it fits is the elaborator's (`fit`).
    pub fn value_into(&mut self, target: &Ty, v: &Ty, e: Expr<'a>) {
        if self.optional_result(v, e) || self.arms_into(target, v, e) {
            return;
        }
        self.optional_reference_escapes(target, v, e);
    }
}

/// D-LITERAL-RANGE's ranges, which an `emit`'s literal is held to as well
/// (events.rs). Whether integer literal `x` is a value of `t`; None where
/// `t` is not a number type.
pub(crate) fn holds_int(t: &Ty, x: i64) -> Option<bool> {
    match t {
        Ty::Int(it) => Some(it.holds(x)),
        // An integer too large to count in 256ths fits no fixed-point type.
        _ => holds_fixed(t, x.checked_mul(256).unwrap_or(i64::MAX)),
    }
}

/// Whether a fixed-point value of `num` 256ths is a value of `t`, which is
/// `fx` (8.8 bits) or `px` (16.8 bits); None for any other type.
pub(crate) fn holds_fixed(t: &Ty, num: i64) -> Option<bool> {
    let bits = match t {
        Ty::Fx => 16,
        Ty::Px => 24,
        _ => return None,
    };
    Some(-(1i64 << (bits - 1)) <= num && num < (1i64 << (bits - 1)))
}

/// Number type `t`'s name and greatest value, as D-LITERAL-RANGE writes
/// them.
pub(crate) fn range_words(t: &Ty) -> (String, String) {
    match t {
        Ty::Int(it) => (it.to_string(), it.max().to_string()),
        Ty::Fx => ("fx".into(), "127.996".into()),
        _ => ("px".into(), "32,767.996".into()),
    }
}

/// Fixed-point literal `lit` in 256ths, rounded; `i64::MAX`, which no type
/// holds, for one too large to count in 256ths; None for text that is not
/// a plain decimal, whose value is not judged.
pub(crate) fn fixed_num(lit: &str) -> Option<i64> {
    match fixed_value(lit)? {
        FixedValue::Rounded(v) => Some(v.num),
        FixedValue::Huge => Some(i64::MAX),
    }
}

/// A fixed-point literal in 256ths: the rounded value, the other 256th
/// next to the literal's exact value, and whether the literal is exact.
struct Fixed {
    num: i64,
}

/// What a fixed-point literal's text denotes.
enum FixedValue {
    Rounded(Fixed),
    /// Outside `px`, the widest fixed-point type, so out of range for any.
    Huge,
}

/// A decimal literal, negated by any leading `-` (02 ▸ Literals: negative
/// by unary minus), rounded by ldh-tables, which owns the rule (04 ▸ 6,
/// literals). None for text that is not a plain decimal, such as `-(0.5)`.
fn fixed_value(lit: &str) -> Option<FixedValue> {
    let mut digits = lit.trim();
    let mut negative = false;
    while let Some(rest) = digits.strip_prefix('-') {
        negative = !negative;
        digits = rest.trim_start();
    }
    let text = if negative {
        format!("-{digits}")
    } else {
        digits.to_owned()
    };
    match ldh_tables::fixed_literal(&text, ldh_tables::Scalar::Px) {
        Ok(v) => Some(FixedValue::Rounded(Fixed { num: v.raw })),
        Err(ldh_tables::LiteralError::OutOfRange) => Some(FixedValue::Huge),
        Err(_) => None,
    }
}

/// The integer fixed-point literal `lit` rounds to, half away from zero as
/// `round` rounds (04 §6); None where `lit` is no single literal `px` holds.
pub(crate) fn rounded_integer(lit: &str) -> Option<i64> {
    match fixed_value(lit)? {
        FixedValue::Rounded(v) => {
            let n = (v.num.abs() + 128) / 256;
            Some(if v.num < 0 { -n } else { n })
        }
        FixedValue::Huge => None,
    }
}

/// `n`/256 as an exact decimal.
pub(crate) fn decimal(n: i64) -> String {
    let sign = if n < 0 { "-" } else { "" };
    let n = n.unsigned_abs();
    let (whole, rem) = (n / 256, n % 256);
    if rem == 0 {
        return format!("{sign}{whole}.0");
    }
    let digits = format!("{:08}", rem * 100_000_000 / 256);
    format!("{sign}{whole}.{}", digits.trim_end_matches('0'))
}
