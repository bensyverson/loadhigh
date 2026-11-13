//! Places and writes: what may be assigned (D-LET-REASSIGNED,
//! D-PARAM-READONLY, D-ROM-WRITE, D-PROTOCOL-FIELD-READONLY) and whether a
//! value fits where it goes (D-NARROWING, D-LITERAL-RANGE,
//! W-INEXACT-LITERAL).

use ldh_diag::Code;
use ldh_syntax::ast::{AssignStmt, BinOp, Expr, Node, Place, PlaceSeg};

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
            let op_text =
                a.0.tokens()
                    .find(|t| BinOp::of(t.kind).is_some())
                    .map_or("", |t| t.text(a.0.source));
            if self.compound_none((op, op_text), &target, value) {
                return;
            }
            let parts = [(Some(place.0), &target), (Some(value.syntax()), &v)];
            if self.optional_operand_nodes(op, &parts) {
                return;
            }
            self.compound_constant(a, op, &target, &v);
            self.compound_types(a, op, &target, &v);
            if binary::is_bitwise(op) || op == BinOp::Rem {
                // `x %= e` runs in `x`'s type (04 ▸ 6, compound
                // assignment), so only a fixed-point place has no remainder.
                let v = if op == BinOp::Rem { &Ty::Unknown } else { &v };
                self.integer_operands(
                    op,
                    op_text,
                    [(Some(place.0), &target), (Some(value.syntax()), v)],
                );
            }
            return;
        }
        let v = self.assigned_value(place, value, &target);
        let write = crate::literal_widen::Widening::Assign(a.0.text().trim());
        self.promote_by_assignment(place, &v, &mut target, write);
        let what = self.place_kind(place);
        self.check_value(&target, &v, value, what, place.0.text(), a.0);
    }

    /// What a place is, for D-NARROWING and D-TYPE-MISMATCH: a `local`, a
    /// program-wide `var`, or a `field` (rulings ▸ Twenty-fourth round 1).
    fn place_kind(&self, p: Place<'a>) -> &'static str {
        let Some(base) = p.base() else {
            return "field";
        };
        if !p.segments().is_empty() {
            return "field";
        }
        if self.local(base.text).is_some() {
            "local"
        } else if self.owner_field(base.text).is_some() {
            "field"
        } else if self.syms.def(base.text) == Some(Def::Var) {
            "var"
        } else {
            "field"
        }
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
                return self.row_local_write(p, base.text, &l);
            }
            if write && segs.is_empty() && self.unwrapped_by(base.text).is_some() {
                self.unwrapped_reassigned(p.0, base.text);
            } else if write {
                // A write through an actor reference held in the binding
                // reaches the actor, not the binding (rulings ▸ Twenty-fifth
                // round 4).
                let value_write =
                    segs.is_empty() || (is_value_type(&l.ty) && !self.reaches_actor(&l.ty, &segs));
                match l.kind {
                    LocalKind::Let | LocalKind::Binder if value_write => {
                        if !crate::shadow::ON {
                            self.report_at(Code::LetReassigned, p.0, &[("name", base.text)]);
                        }
                    }
                    // 03 ▸ Parameters: passed read-only, so neither a field
                    // nor the parameter itself may be written.
                    LocalKind::Param { inout: false } if value_write => {
                        self.param_readonly(p.0, base.text, &l.ty, text);
                    }
                    _ => {}
                }
            }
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
                Def::Const if write => {
                    if !crate::shadow::ON {
                        self.report_at(Code::LetReassigned, p.0, &[("name", base.text)]);
                    }
                    Ty::Unknown
                }
                Def::Table if write && !segs.is_empty() => {
                    if !crate::shadow::ON {
                        self.report_at(Code::RomWrite, p.0, &[("place", text)]);
                    }
                    return Ty::Unknown;
                }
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
                Def::Raster if matches!(segs.first(), Some(PlaceSeg::Index(_))) => {
                    self.raster_indexed_at(base.text, base.token.start, base.token.end());
                    return self.walk_segments(Ty::Unknown, &segs, text, p.0.range().0, write);
                }
                Def::Module if segs.is_empty() => return self.module_as_value(base),
                Def::Module => return self.std_place(base.text, &segs, text, p.0, write),
                Def::Imported if write => self.imported_place(base, p.0),
                Def::Scene => {
                    let Some(PlaceSeg::Field(f)) = segs.first() else {
                        return Ty::Unknown;
                    };
                    let t = self.checked_scene_field(base.text, *f);
                    return self.walk_segments(t, &segs[1..], text, p.0.range().0, write);
                }
                Def::Asset(AssetKind::Sprite) => {
                    if let Some(t) = self.sprite_place(base.text, &segs, text, p.0, write) {
                        let start = p.0.range().0;
                        return self.walk_segments(t, &segs[1..], text, start, write);
                    }
                    self.def_value(def, base, p.0)
                }
                Def::Asset(AssetKind::Map) => {
                    if write {
                        self.map_place(base.text, &segs, text, p.0);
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
                if write
                    && segs.is_empty()
                    && builtins::READ_ONLY.contains(&base.text)
                    && !crate::shadow::ON
                {
                    self.report_at(Code::BuiltinReadonly, p.0, &[("place", base.text)]);
                }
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

    /// Whether a place of base type `ty` with segments `segs` passes through
    /// an actor reference before its last segment.
    fn reaches_actor(&self, ty: &Ty, segs: &[PlaceSeg<'a>]) -> bool {
        let mut ty = ty.clone();
        for seg in &segs[..segs.len().saturating_sub(1)] {
            ty = match seg {
                PlaceSeg::Field(f) | PlaceSeg::OptField(f) => {
                    self.member_type(crate::optional_chain::present(&ty), f.text)
                }
                PlaceSeg::Index(_) => crate::optional_chain::element(&ty),
            };
            if ty.is_actor_ref() {
                return true;
            }
        }
        false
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
                    // A row's fields are its table's, in ROM (review rv26 F9).
                    if write && matches!(ty, Ty::Row(..)) {
                        let end = place_start + text.trim_end().len();
                        if !crate::shadow::ON {
                            self.report(
                                Code::RomWrite,
                                place_start,
                                end,
                                &[("place", text.trim())],
                            );
                        }
                        (write, rom) = (false, true);
                    }
                    if write
                        && let Ty::Protocol(p) = &ty
                        && self
                            .syms
                            .protocols
                            .get(p.as_str())
                            .is_some_and(|fs| fs.iter().any(|x| x.name == f.text && x.marked))
                    {
                        let start = place_start;
                        let upto = &text[..f.token.end() - place_start];
                        let p = p.clone();
                        if !crate::shadow::ON {
                            self.report(
                                Code::ProtocolFieldReadonly,
                                start,
                                f.token.end(),
                                &[("place", upto), ("protocol", &p)],
                            );
                        }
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
                    self.place_index(&ty, *e, text, place_start);
                    crate::optional_chain::element(&ty)
                }
            };
        }
        if rom { Ty::Unknown } else { ty }
    }

    /// Checks that a value of type `v` (the expression `e`) fits a place of
    /// type `target` named `name`, a `what` (`local`, `var`, `field`, `let`);
    /// `stmt` is the statement, where a narrowing is reported.
    pub fn check_value(
        &mut self,
        target: &Ty,
        v: &Ty,
        e: Expr<'a>,
        what: &str,
        name: &str,
        stmt: Node<'a>,
    ) {
        let lit = e.syntax().text();
        // `fit`'s site (judge emission inventory, write.rs ▸ check_value),
        // which shadow mode gives to the elaborator (review rv47 F3).
        let range = |c: &mut Self, ty: &str, max: &str| {
            let (start, end) = e.syntax().range();
            let args = [("value", lit), ("ty", ty), ("max", max), ("place", name)];
            let d = c.diagnostic(Code::LiteralRange, start, end, &args);
            crate::shadow::judge_site(&mut c.out.diags, d);
        };
        // A typed index is its integer to the number rules; a mismatch names it.
        if self.optional_result(v, e, crate::chain_misuse::Misuse::Stored(name)) {
            return;
        }
        if self.check_arms(target, v, e, what, name, stmt) {
            return;
        }
        let found = v;
        let v = if matches!(target, Ty::Index(..) | Ty::Row(..)) {
            v
        } else {
            v.numeric()
        };
        match (target, v) {
            (Ty::Index(arr, _), Ty::IntLit(x)) => self.index_literal(arr, *x, e, name),
            (Ty::Int(it), Ty::IntLit(x)) if !it.holds(*x) => {
                let (ty, max) = range_words(target);
                let (start, end) = e.syntax().range();
                let d = self
                    .diagnostic(
                        Code::LiteralRange,
                        start,
                        end,
                        &[("value", lit), ("ty", &ty), ("max", &max), ("place", name)],
                    )
                    .with_remedy(binary::int_range_remedy(*x, *it));
                crate::shadow::judge_site(&mut self.out.diags, d);
            }
            (Ty::Fx | Ty::Px, Ty::IntLit(x)) if holds_int(target, *x) == Some(false) => {
                let (ty, max) = range_words(target);
                range(self, &ty, &max)
            }
            (Ty::Fx | Ty::Px, Ty::FixedLit) => {
                let (name, max) = range_words(target);
                // A fixed-point constant is judged by its value, not its
                // name's text (review rv44).
                if let Some(num) = self.fixed_const_num(e) {
                    if holds_fixed(target, num) == Some(false) {
                        range(self, &name, &max)
                    }
                    return;
                }
                match fixed_value(lit) {
                    Some(FixedValue::Rounded(v)) if holds_fixed(target, v.num) == Some(false) => {
                        range(self, &name, &max)
                    }
                    Some(FixedValue::Rounded(v)) if !v.exact => {
                        self.inexact(e.syntax(), lit, &name, &v)
                    }
                    Some(FixedValue::Huge) => range(self, &name, &max),
                    _ => {}
                }
            }
            (Ty::Int(t), Ty::Int(f)) if !f.fits_in(*t) => {
                let (from, to) = (f.to_string(), t.to_string());
                let clamp = crate::narrowing::int_clamp(lit.trim(), *f, *t);
                self.narrowing(stmt, (&from, &to), lit, what, name, &clamp);
            }
            (Ty::Fx, Ty::Px) => {
                // fx's greatest value, 127 + 255/256, written exactly
                // (review rv34's suspected item: 127 cut off the rest).
                let clamp = format!("clamp({}, -128, 127.99609375)", lit.trim());
                self.narrowing(stmt, ("px", "fx"), lit, what, name, &clamp)
            }
            _ => {
                self.check_mismatch(target, found, e, &format!("{what} {name}"));
            }
        }
    }

    fn inexact(&mut self, at: Node<'a>, lit: &str, ty: &str, v: &Fixed) {
        let neighbor = v.neighbor;
        let (value, neighbor_text) = (decimal(v.num), decimal(neighbor));
        let (num, nnum) = (v.num.to_string(), neighbor.to_string());
        let (start, end) = at.range();
        let d = self
            .diagnostic(
                Code::InexactLiteral,
                start,
                end,
                &[
                    ("literal", lit),
                    ("ty", ty),
                    ("value", &value),
                    ("num", &num),
                    ("neighbor", &neighbor_text),
                    ("neighbor_num", &nnum),
                ],
            )
            .with_fix(self.parse.span(start, end), lit, value.clone())
            .expect("W-INEXACT-LITERAL is fixable");
        crate::shadow::judge_site(&mut self.out.diags, d);
    }
}

/// A type a write through a read-only binding would change in place.
fn is_value_type(t: &Ty) -> bool {
    matches!(
        t,
        Ty::Record(_) | Ty::Array(..) | Ty::Ring(..) | Ty::V2 | Ty::Vel2
    )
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
    neighbor: i64,
    exact: bool,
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
        Ok(v) => Some(FixedValue::Rounded(Fixed {
            num: v.raw,
            neighbor: v.neighbor,
            exact: v.exact,
        })),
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
