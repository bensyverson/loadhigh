//! Method calls that are no ring's: a named stream's `bag.rand(a, b)` (04 ▸
//! 6, `rand` streams), typed as `rand(a, b)` is (builtin_calls.rs) and
//! drawing from the stream `bag`, so its call is `Builtin::Rand(Some(bag))`;
//! and a ring's method name called on a value of another type, which names
//! nothing (D-UNKNOWN-NAME, `u8.push is not declared`, as today's checker
//! words it: ring_method.rs ▸ method_on_scalar). An rng's or a raster's
//! other method names nothing too (review rv67c F3; no_value.rs). A
//! stream's `bag.reseed(n)` sets its state (04 ▸ 6, `rand` streams,
//! Revision 1554): `n` a `u16`, no result, a constant 0 D-RNG-SEED-ZERO
//! (rulings ▸ Hundred-twenty-eighth round 2).

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Builtin, Callee as IrCallee, ExprKind as TKind, RngId, Type};

use super::super::resolve::Res;
use super::super::tree::{Call, Expr, ExprKind, Ident, Place, PlaceBase};
use super::builtin_calls::typed_call;
use super::call_args::written_value;
use super::no_value::{RAND, RESEED};
use super::{Elab, Reported, Site, Val, Want};
use crate::symbols::Def;

impl<'a> Elab<'a, '_> {
    /// `stream.rand(…)`, `stream` an `rng` declaration's name.
    #[inline(never)]
    pub(super) fn stream_rand(&mut self, c: &Call<'a>, stream: &str, want: &Want) -> Val {
        let Some(id) = self.decls.rngs.id(stream) else {
            return self.not_callable(c, "an rng with no id");
        };
        match self.builtin_call(c, "rand", want) {
            Val::Typed(mut e) => {
                if let TKind::Call(call) = &mut e.kind {
                    call.callee = IrCallee::Builtin(Builtin::Rand(Some(RngId(id))));
                }
                Val::Typed(e)
            }
            v => v,
        }
    }

    /// `stream.reseed(n)`, `stream` an `rng` declaration's name: `n` is a
    /// `u16` (03 Revision 1553), and a constant 0 is D-RNG-SEED-ZERO in its
    /// third wording, kept whatever else is reported. A statement: its
    /// result is `()`, which no value position takes.
    #[inline(never)]
    pub(super) fn stream_reseed(&mut self, c: &Call<'a>, stream: &str) -> Val {
        let Some(id) = self.decls.rngs.id(stream) else {
            return self.not_callable(c, "an rng with no id");
        };
        let args: Vec<&Expr<'a>> = c.args.iter().filter_map(written_value).collect();
        if args.len() != c.args.len() || !c.unbound.is_empty() {
            return self.not_callable(c, "an & argument of reseed");
        }
        let [seed] = args.as_slice() else {
            return self.arg_count(c.origin, &format!("{stream}.{RESEED}"), 1, &args);
        };
        let want = Want::Exactly(Type::U16, Site::argument("n", RESEED));
        let seed = match self.check(seed, &want) {
            Val::Typed(t) => t,
            Val::Unknown { why, .. } => return Val::unknown(c.origin, why),
            v => return v,
        };
        if self.wrapped_value(&seed) == Some(0) {
            self.seed_zero(stream, seed.origin);
        }
        typed_call(c.origin, Builtin::Reseed(RngId(id)), Type::Unit, vec![seed])
    }

    /// D-RNG-SEED-ZERO at `stream.reseed(…)`'s constant seed of 0, written
    /// at `at`, with the suggestion that writes 1 for it: another state,
    /// so a suggestion, as at a `seeded 0` (diagnostics audit ▸ Part 1).
    fn seed_zero(&mut self, stream: &str, at: ldh_ir::ast::Origin) {
        let written = self.text(at);
        let span = self.span(at.file.0, at.span);
        let d = Diagnostic::from_catalog_alternative(
            Code::RngSeedZero,
            1,
            span.clone(),
            &[("stream", stream), ("seed", written)],
        )
        .expect("08's third wording, filled with its holes")
        .with_remedy(format!(
            "reseed it with any other value, such as {stream}.{RESEED}(1)"
        ));
        let d = d.clone().with_suggestion(span, written, "1").unwrap_or(d);
        let _ = self.report_kept(d);
    }

    /// D-UNKNOWN-NAME at method `m`, a ring's method's name, called on a
    /// receiver of type `ty`, which is no ring and has no methods.
    #[inline(never)]
    pub(super) fn no_such_method(&mut self, ty: &Type, m: Ident<'a>) -> Reported {
        let name = format!("{}.{}", self.decls.name(ty), m.text);
        let at = self.token_origin(m.span);
        self.unknown_named(&name, &[], at)
    }

    /// Call `c` of method `m` on `name`, declared as `def`, an rng or a
    /// raster, which has no method `m` (an rng's `rand` is stream_rand's):
    /// its arguments are typed, and the call is D-UNKNOWN-NAME at `m`
    /// (no_value.rs).
    #[inline(never)]
    pub(super) fn no_member_call(
        &mut self,
        c: &Call<'a>,
        name: &str,
        def: Def,
        m: Ident<'a>,
    ) -> Val {
        let at = self.token_origin(m.span);
        let Some(why) = self.no_such_member(name, def, m, at) else {
            return self.not_callable(c, "a method of an rng or a raster");
        };
        self.drop_args(c);
        Val::unknown(c.origin, why)
    }

    /// `bag.rand(…)` or `bag.m(…)` as a call statement, callee place `p`
    /// with method `m`, `bag` an rng or a raster: as the same call in an
    /// expression is (calls.rs ▸ member_call). None for any other place.
    #[inline(never)]
    pub(super) fn stream_place_call(
        &mut self,
        c: &Call<'a>,
        p: &Place<'a>,
        m: Ident<'a>,
        want: &Want,
    ) -> Option<Val> {
        let (PlaceBase::Name(id), [_]) = (p.base, p.segs.as_slice()) else {
            return None;
        };
        let res = *self.names.by_origin.get(&p.origin)?;
        let Res::Item(def @ (Def::Rng | Def::Raster | Def::Event)) = res else {
            return None;
        };
        self.resolved(p.origin, res);
        if def == Def::Rng && m.text == RAND {
            return Some(self.stream_rand(c, id.text, want));
        }
        if def == Def::Rng && m.text == RESEED {
            return Some(self.stream_reseed(c, id.text));
        }
        Some(self.no_member_call(c, id.text, def, m))
    }

    /// `base.m(…)`, `m` no ring's method and `base` no declaration that
    /// has methods: where `base` is a local or a parameter an earlier error
    /// left Unknown (`let b = bag`, then `b.rand(0, 9)`), that error's
    /// token; otherwise a defect. Only a binding is read here, since
    /// reading any other base may report it anew (`oam` alone is
    /// D-TYPE-AS-VALUE, `oam.drawn_within(…)` the defect).
    #[inline(never)]
    pub(super) fn no_ring_method(&mut self, c: &Call<'a>, base: &Expr<'a>, m: Ident<'a>) -> Val {
        let binding = matches!(base.kind, ExprKind::Name(_))
            && matches!(
                self.names.by_origin.get(&base.origin),
                Some(
                    Res::Local(_) | Res::Temp(_) | Res::Param(_) | Res::Item(Def::Var | Def::Const)
                )
            );
        if binding {
            match self.synth(base) {
                Val::Unknown { why, .. } => {
                    self.drop_args(c);
                    return Val::unknown(c.origin, why);
                }
                // A method no type has (`pos.len()`; question 432).
                Val::Typed(t) => {
                    if let Some(why) = self.no_method_on(&t.ty, m) {
                        self.drop_args(c);
                        return Val::unknown(c.origin, why);
                    }
                }
                _ => {}
            }
        }
        self.not_callable(c, "a method call")
    }
}
