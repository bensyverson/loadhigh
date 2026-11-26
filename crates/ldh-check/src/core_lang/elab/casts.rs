//! Casts, `e as T` and `e as! T` (04 §6; design part 12 ▸ Positions: an
//! operand that is not a literal is `Nothing`, a literal is judged against
//! the target, 03:21, so `300 as u16` and `-1 as i8` are clean and `~0 as
//! u8` is 255), and the written types a cast names.

use ldh_diag::Code;
use ldh_ir::ast::{Cast, Check, Conversion, Expr as Typed, ExprKind as TKind, Origin, Span, Type};
use ldh_syntax::ast::{CastKind, TypeRef};
use ldh_tables::{Scalar, Value};

use super::super::tree::Expr;
use super::work::Upstream;
use super::{Elab, Lit, Reported, Site, Val, Want};
use crate::symbols::TypeError;

impl<'a> Elab<'a, '_> {
    #[inline(never)]
    pub(super) fn cast(
        &mut self,
        origin: Origin,
        kind: CastKind,
        x: &Expr<'a>,
        ty: Option<TypeRef<'a>>,
    ) -> Val {
        let target = match ty.map(|t| self.written_type(t, origin)) {
            Some(Ok(t)) => t,
            Some(Err(why)) => {
                let _ = self.synth(x);
                return Val::unknown(origin, why);
            }
            None => {
                let _ = self.synth(x);
                return Val::unknown(origin, Reported::upstream(Upstream::Parser));
            }
        };
        let check = match kind {
            CastKind::Checked => Check::Checked,
            CastKind::Wrapping => Check::Unchecked,
        };
        let v = self.synth(x);
        match v {
            Val::Lit { lit, origin: at } => self.cast_literal(origin, (lit, at), &target, check),
            // An `if` of literals is cast value by value, each as a literal
            // operand is (rulings ▸ Sixty-third round): `as` refuses a
            // value the target does not hold, `as!` takes its low bits.
            // A value set, or an `if` holding one: each distinct value
            // judged so, then its exact value converted.
            v if v.holds_set() && matches!(target, Type::Scalar(s) if s != Scalar::Bool) => {
                for lit in super::operands::literals(&v) {
                    let at = v.origin();
                    if let u @ Val::Unknown { .. } =
                        self.cast_literal(at, (lit, at), &target, check)
                    {
                        return u;
                    }
                }
                let v = self.settle(v);
                self.cast_value(origin, v, &target, check)
            }
            Val::Pending(p) if matches!(target, Type::Scalar(s) if s != Scalar::Bool) => {
                let mut leaf = |s: &mut Self, lit: Lit, at: Origin| {
                    s.cast_literal(at, (lit, at), &target, check)
                };
                self.map_pending_each(*p, origin, &mut leaf)
            }
            Val::Typed(e) => self.cast_typed(origin, e, &target, check),
            // Its type is the target whatever the operand is, so what
            // meets it is still judged (review rv70 F4): an Error node of
            // the target's type.
            Val::Unknown { why, .. } => Val::Typed(self.error_expr_of(origin, target, why)),
            v => {
                let v = self.settle(v);
                self.cast_value(origin, v, &target, check)
            }
        }
    }

    /// A literal operand, judged against the target (03:21).
    fn cast_literal(
        &mut self,
        origin: Origin,
        (lit, at): (Lit, Origin),
        target: &Type,
        check: Check,
    ) -> Val {
        let waiting = Val::Lit { lit, origin: at };
        match (lit, target) {
            (Lit::Int(x), Type::Scalar(s)) if s.integer() => {
                if (s.lo()..=s.hi()).contains(&x) || check == Check::Unchecked {
                    // `as!` takes the low bits (Value::new wraps).
                    return Val::Typed(Typed {
                        ty: target.clone(),
                        origin,
                        kind: TKind::Const(Value::new(x, *s)),
                    });
                }
                let why = self.cast_range(at, *s);
                Val::unknown(origin, why)
            }
            // An integer literal into fixed point, judged against the
            // target as 03:21 says (`200 as fx` is refused).
            (Lit::Int(x), Type::Scalar(s)) if s.fixed() => {
                let raw = x.checked_mul(256).filter(|r| (s.lo()..=s.hi()).contains(r));
                match raw {
                    Some(r) => Val::Typed(Typed {
                        ty: target.clone(),
                        origin,
                        kind: TKind::Const(Value::new(r, *s)),
                    }),
                    None if check == Check::Unchecked => Val::Typed(Typed {
                        ty: target.clone(),
                        origin,
                        kind: TKind::Const(Value::new(x.wrapping_mul(256), *s)),
                    }),
                    None => {
                        let why = self.cast_range(at, *s);
                        Val::unknown(origin, why)
                    }
                }
            }
            (Lit::Not(_), Type::Scalar(s)) if s.integer() => {
                let text = self.text(origin);
                let v = self.fit(waiting, &Want::Exactly(target.clone(), Site::cast(text)));
                retarget(v, origin)
            }
            (Lit::Fixed(_) | Lit::Exact(_), Type::Scalar(s)) if s.fixed() => {
                let text = self.text(origin);
                let v = self.fit(waiting, &Want::Exactly(target.clone(), Site::cast(text)));
                retarget(v, origin)
            }
            _ => {
                let v = self.settle(waiting);
                self.cast_value(origin, v, target, check)
            }
        }
    }

    fn cast_value(&mut self, origin: Origin, v: Val, target: &Type, check: Check) -> Val {
        match v {
            Val::Typed(e) => self.cast_typed(origin, e, target, check),
            Val::Unknown { why, .. } => Val::unknown(origin, why),
            v => {
                let why = self.defect(v.origin(), "a cast operand left untyped".to_owned());
                Val::unknown(origin, why)
            }
        }
    }

    /// A typed operand converted to `target` by the conversion 04 §6 gives
    /// the pair.
    fn cast_typed(&mut self, origin: Origin, e: Typed, target: &Type, check: Check) -> Val {
        if let Some(inner) = super::fit_typed::chained_value(&e.ty) {
            let mut site = Site::cast(self.text(origin));
            site.misuse = "converted with as".to_owned();
            let why = self.optional_result(e.origin, inner, &site);
            return Val::unknown(origin, why);
        }
        let int = |t: &Type| matches!(t, Type::Scalar(s) if s.integer());
        let number = |t: &Type| matches!(t, Type::Scalar(s) if *s != Scalar::Bool);
        let tag = |t: &Type| matches!(t, Type::Index(..) | Type::Row(..));
        let cast = match (&e.ty, target) {
            (f, t) if number(f) && number(t) => Cast::Number,
            (Type::Scalar(Scalar::Bool), t) if int(t) => Cast::BoolInt,
            // 0 or 1 in fixed point (Ben's ruling of 2026-11-13).
            (Type::Scalar(Scalar::Bool), Type::Scalar(s)) if s.fixed() => Cast::BoolFixed,
            (Type::Enum(_) | Type::Dir | Type::Index(..) | Type::Row(..) | Type::Frame(_), t)
                if int(t) =>
            {
                Cast::TagInt
            }
            // `k as hero`: frame `k` of sprite `hero`, the interpreter's
            // check where `k` is no constant (03 ▸ Tile kinds and frames).
            (f, Type::Frame(sprite)) if int(f) => {
                return self.int_to_frame(origin, e, *sprite, target, check);
            }
            // Another array's index or table's row is the integer it is
            // (question 332's remedy, `i as big.Index`).
            (f, Type::Index(..)) if int(f) || tag(f) => Cast::IntIndex,
            (f, Type::Row(..)) if int(f) || tag(f) => Cast::IntRow,
            // `k as Dir` too (03 ▸ Numbers: "`7 as Dir` included").
            (f, Type::Enum(_) | Type::Dir) if int(f) => Cast::IntEnum,
            (Type::Row(table, _), Type::Record(r)) if self.decls.row_record(*table) == Some(*r) => {
                return Val::Typed(Typed {
                    ty: target.clone(),
                    origin,
                    kind: TKind::Convert {
                        conversion: Conversion::RowRecord,
                        value: Box::new(e),
                    },
                });
            }
            (f, t) if f == t => return Val::Typed(e),
            // An `as` 04 §6 gives no conversion for (part 12 Revision 46).
            (_, t) => {
                let why = self.no_conversion(origin, &e, t);
                return Val::unknown(origin, why);
            }
        };
        Val::Typed(Typed {
            ty: target.clone(),
            origin,
            kind: TKind::Convert {
                conversion: Conversion::Cast { cast, check },
                value: Box::new(e),
            },
        })
    }

    /// `e as hero`, `e` an integer: a constant `e` the sprite's frames do
    /// not reach is D-LITERAL-RANGE, one inside them is the frame itself
    /// (`hero.b`), and any other `e` is a conversion the interpreter checks
    /// against the frame count. `as!` judges no constant.
    fn int_to_frame(
        &mut self,
        origin: Origin,
        e: Typed,
        sprite: ldh_ir::ast::AssetId,
        target: &Type,
        check: Check,
    ) -> Val {
        let name = self.decls.assets.name(sprite.0);
        let count = self.decls.members.get(name).map_or(0, Vec::len);
        if check == Check::Checked
            && let TKind::Const(v) = &e.kind
        {
            let k = v.raw();
            match u16::try_from(k).ok().filter(|&k| usize::from(k) < count) {
                Some(frame) => {
                    return Val::Typed(Typed {
                        ty: target.clone(),
                        origin,
                        kind: TKind::Frame { sprite, frame },
                    });
                }
                None => {
                    let at = self.parenthesized_origin(e.origin);
                    let text = self.text(at);
                    let ty = format!("a frame of {name}");
                    // A sprite's declaration lists at least one frame.
                    let max = count.saturating_sub(1).to_string();
                    let d = self
                        .catalog(
                            Code::LiteralRange,
                            at,
                            &[
                                ("value", text),
                                ("ty", ty.as_str()),
                                ("max", max.as_str()),
                                ("place", "a cast"),
                            ],
                        )
                        .with_remedy(format!("use a frame from 0 to {max}, or name more frames"));
                    return Val::unknown(origin, self.report(d));
                }
            }
        }
        Val::Typed(Typed {
            ty: target.clone(),
            origin,
            kind: TKind::Convert {
                conversion: Conversion::Cast {
                    cast: Cast::IntFrame,
                    check,
                },
                value: Box::new(e),
            },
        })
    }

    /// D-LITERAL-RANGE at a literal operand of `as` its target `s` does not
    /// hold (literal_fit.rs ▸ cast).
    fn cast_range(&mut self, at: Origin, s: Scalar) -> Reported {
        let at = self.parenthesized_origin(at);
        let text = self.text(at);
        let old = match s {
            Scalar::Fx => crate::ty::Ty::Fx,
            Scalar::Px => crate::ty::Ty::Px,
            s => crate::ty::Ty::Int(super::decls::int_ty(s)),
        };
        let (ty, max) = crate::write::range_words(&old);
        let d = self
            .catalog(
                Code::LiteralRange,
                at,
                &[
                    ("value", text),
                    ("ty", &ty),
                    ("max", &max),
                    ("place", "a cast"),
                ],
            )
            .with_remedy(format!(
                "write as! {ty} to take the low bits, or a value the type holds"
            ));
        self.report(d)
    }

    /// Written type `t` as ldh-ir's (check.rs ▸ resolve_type, whose rules
    /// symbols.rs holds): D-UNKNOWN-NAME for a name no type has,
    /// D-OPTIONAL-VALUE for `T?` on a value type. Resolved against the
    /// file's own `use` lines (decl_types.rs).
    pub(super) fn written_type(&mut self, t: TypeRef<'a>, at: Origin) -> Result<Type, Reported> {
        if let Some(why) = self.ambiguous_type(t, at) {
            return Err(why);
        }
        let ty = match self.syms_here().resolve_type(t) {
            Ok(crate::ty::Ty::Unknown) => self.syms_here().typed_index(t),
            Ok(ty) => Some(ty),
            Err(TypeError::Unknown { name, start, end }) => {
                let (fields, locals) = self.body_names();
                let locals: Vec<&str> = locals.iter().map(String::as_str).collect();
                let head = (name, span_at(at, start, end));
                return Err(self.undeclared_type(t, head, at, &fields, &locals));
            }
            Err(TypeError::OptionalValue { text, start, end }) => {
                let d = self.catalog(
                    Code::OptionalValue,
                    span_at(at, start, end),
                    &[("ty", text)],
                );
                return Err(self.report(d));
            }
        };
        if let Some(t) = ty.as_ref().and_then(|t| self.decls.ty(t)) {
            return Ok(t);
        }
        // A length no type holds, in a local's or a cast's written type as
        // in a declaration's (review rv84a F5).
        match self.overlong_length(t, at) {
            Some(why) => Err(why),
            None => Err(self.defect(
                at,
                format!(
                    "a written type ldh-ir cannot say: {}",
                    t.syntax().text().trim()
                ),
            )),
        }
    }
}

/// `v`, a literal fitted to a cast's target, at the cast's origin.
fn retarget(v: Val, origin: Origin) -> Val {
    match v {
        Val::Typed(mut e) => {
            e.origin = origin;
            Val::Typed(e)
        }
        v => v,
    }
}

pub(super) fn span_at(o: Origin, start: usize, end: usize) -> Origin {
    Origin {
        span: Span {
            start: start as u32,
            end: end as u32,
        },
        ..o
    }
}
