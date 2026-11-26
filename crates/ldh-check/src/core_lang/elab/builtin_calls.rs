//! Built-in calls (05; design part 12 ▸ Typing, Literals): a generic one
//! (`abs`, `floor`, `ceil`, `round`, `min`, `max`) passes its want to a
//! literal argument, so on literals alone it folds exactly (04:82, 04:88)
//! and its result waits for its context as a literal does; `min` and
//! `max` meet their arguments as `+` meets its operands (04 §6, rulings ▸
//! Twenty-ninth round 3); `rand(a, b)` of two literals takes an integer
//! expected type (04:90); a built-in with a fixed signature (builtins.rs ▸
//! signature) binds its arguments as a declared callable's.

use ldh_ir::ast::{
    Arg as IrArg, AssetKind, Builtin, Call as IrCall, Callee as IrCallee, CanvasOp, Expr as Typed,
    ExprKind as TKind, Origin, Type,
};
use ldh_syntax::ast::BinOp as SOp;
use ldh_tables::Scalar;

use super::super::tree::{Call, Expr};
use super::call_args::written_value;
use super::calls::Param;
use super::contextual::target;
use super::operands::{At, Form};
use super::{Elab, Lit, Site, Val, Want};

impl<'a> Elab<'a, '_> {
    #[inline(never)]
    pub(super) fn builtin_call(&mut self, c: &Call<'a>, name: &str, want: &Want) -> Val {
        // `clear`'s layer is its operand, chosen by its argument.
        if name == "clear" && c.unbound.is_empty() {
            let args: Vec<&Expr<'a>> = c.args.iter().filter_map(written_value).collect();
            return self.clear_call(c.origin, &args);
        }
        let Some(builtin) = builtin_of(name) else {
            return self.not_callable(c, &format!("the built-in {name}"));
        };
        // D-TEST-ONLY for a test's observer called elsewhere, its call still
        // typed (`shown` and `played` are `observed`'s).
        if crate::builtins::TEST_ONLY.contains(&name)
            && !matches!(builtin, Builtin::Shown | Builtin::Played)
            && self.frame.region != super::Region::Test
        {
            let _ = self.test_only(name, c.origin);
        }
        if let Some((params, ret)) = crate::builtins::signature(name) {
            return self.signed_builtin(c, builtin, name, (params, ret));
        }
        let args: Vec<&Expr<'a>> = c.args.iter().filter_map(written_value).collect();
        if args.len() != c.args.len() || !c.unbound.is_empty() {
            return self.not_callable(c, &format!("an & argument of {name}"));
        }
        match (builtin, args.as_slice()) {
            (Builtin::Abs | Builtin::Floor | Builtin::Ceil | Builtin::Round, [x]) => {
                self.generic_one(c.origin, builtin, x)
            }
            (Builtin::Sign, [x]) => self.numeric_one(c.origin, builtin, x, Some(Type::I8)),
            (Builtin::Min | Builtin::Max, [a, b]) => self.min_max(c.origin, builtin, (a, b)),
            (Builtin::Min | Builtin::Max, [_, _, _, ..]) => {
                self.min_max_n(c.origin, builtin, &args)
            }
            (Builtin::Rand(_), [a, b]) => self.rand(c.origin, (a, b), want),
            (Builtin::Any | Builtin::All, [p, q]) => self.any_all(c.origin, builtin, (p, q)),
            (Builtin::Shown | Builtin::Played, [x]) => self.observed(c.origin, builtin, name, x),
            (Builtin::Rand(_), _) => self.arg_count(c.origin, name, 2, &args),
            _ => self.not_callable(c, &format!("the built-in {name} with these arguments")),
        }
    }

    /// D-ARG-COUNT: built-in `name`, which takes `takes` arguments, called
    /// with `args` (review rv50 S4: `rand(a, b)` is the only form 02, 03
    /// and 05 give). Each argument is still read, so its names resolve; a
    /// literal alone says nothing more.
    #[inline(never)]
    pub(super) fn arg_count(
        &mut self,
        origin: Origin,
        name: &str,
        takes: usize,
        args: &[&Expr<'a>],
    ) -> Val {
        for a in args {
            // A chain's optional value is refused as any argument is.
            if let Val::Typed(x) = self.synth(a)
                && let Some(inner) = super::fit_typed::chained_value(&x.ty)
            {
                let _ = self.optional_result(x.origin, inner, &Site::argument("x", name));
            }
        }
        let takes = match takes {
            1 => "1 argument".to_owned(),
            n => format!("{n} arguments"),
        };
        let passes = args.len().to_string();
        let d = self.catalog(
            ldh_diag::Code::ArgCount,
            origin,
            &[("callee", name), ("takes", &takes), ("passes", &passes)],
        );
        let why = self.report(d);
        Val::unknown(origin, why)
    }

    /// `shown(t: text) -> bool` or `played(s: sfx) -> bool`, read in a
    /// `test` block only (07 ▸ Tests; D-TEST-ONLY elsewhere).
    #[inline(never)]
    fn observed(&mut self, origin: Origin, b: Builtin, name: &str, x: &Expr<'a>) -> Val {
        let want = match b {
            Builtin::Shown => Type::Text,
            _ => Type::Asset(ldh_ir::ast::AssetKind::Sfx),
        };
        let v = self.check(x, &Want::Exactly(want, Site::argument("a", name)));
        if self.frame.region != super::Region::Test {
            let why = self.test_only(name, origin);
            return Val::unknown(origin, why);
        }
        match v {
            Val::Typed(x) => typed_call(origin, b, Type::BOOL, vec![x]),
            v => self.poisoned_parts(origin, &[v]),
        }
    }

    /// `abs`, `floor`, `ceil` or `round` of `x`: on an integer literal, its
    /// exact value, still a literal (part 12 ▸ The sugar table: `abs` of a
    /// literal); else its operand's type.
    fn generic_one(&mut self, origin: Origin, b: Builtin, x: &Expr<'a>) -> Val {
        let v = self.synth(x);
        if let Val::Lit { lit, .. } = &v
            && let Some(n) = lit.int()
        {
            let folded = match b {
                Builtin::Abs => n.checked_abs(),
                _ => Some(n),
            };
            return match folded {
                Some(n) => Val::Lit {
                    lit: Lit::Int(n),
                    origin,
                },
                None => {
                    let why = self.defect(origin, "abs of the most negative literal".to_owned());
                    Val::unknown(origin, why)
                }
            };
        }
        self.numeric_value(origin, b, v, None)
    }

    fn numeric_one(&mut self, origin: Origin, b: Builtin, x: &Expr<'a>, ret: Option<Type>) -> Val {
        let v = self.synth(x);
        self.numeric_value(origin, b, v, ret)
    }

    /// A one-argument numeric built-in of value `v`: its type, or `ret`.
    fn numeric_value(&mut self, origin: Origin, b: Builtin, v: Val, ret: Option<Type>) -> Val {
        // `none` is no number (review rv64b F6: `abs(none)` asked for an
        // annotation naming an undeclared kind).
        let place = format!("argument of {}", builtin_word(b));
        let remedy = crate::none_operand::NONE_AS_NUMBER;
        if let Some(why) = self.refuse_nones(&v, ("a number", &place), remedy) {
            return Val::unknown(origin, why);
        }
        // An `Index` counts as its integer (03:22).
        let v = match self.settle(v) {
            Val::Typed(x) => Val::Typed(super::operands_pair::as_integer(x)),
            v => v,
        };
        match v {
            Val::Typed(x) if super::fit_typed::chained_value(&x.ty).is_some() => {
                self.chained_argument(origin, b, x)
            }
            Val::Typed(x) if matches!(x.ty, Type::Scalar(s) if s != Scalar::Bool) => {
                let ty = ret.unwrap_or_else(|| x.ty.clone());
                typed_call(origin, b, ty, vec![x])
            }
            Val::Typed(x) => {
                let got = self.decls.name(&x.ty);
                let place = format!("argument of {}", builtin_word(b));
                let text = self.text(x.origin);
                let d = self.catalog(
                    ldh_diag::Code::TypeMismatch,
                    x.origin,
                    &[
                        ("want", "a number"),
                        ("place", &place),
                        ("got", &got),
                        ("expr", text),
                    ],
                );
                let why = self.report(d);
                Val::unknown(origin, why)
            }
            v => self.poisoned_parts(origin, &[v]),
        }
    }

    /// D-OPTIONAL-RESULT: a chain's optional value `x` passed to built-in
    /// `b` (chain_misuse.rs: `passed to abs`).
    pub(super) fn chained_argument(&mut self, origin: Origin, b: Builtin, x: Typed) -> Val {
        let Some(inner) = super::fit_typed::chained_value(&x.ty) else {
            return Val::Typed(x);
        };
        let site = Site::argument("x", builtin_word(b));
        let why = self.optional_result(x.origin, inner, &site);
        Val::unknown(origin, why)
    }

    /// `min(a, b)` or `max(a, b)`: the arguments meet as `+`'s operands do
    /// (one type, a literal adapting to its partner); two integer literals
    /// fold exactly.
    fn min_max(&mut self, origin: Origin, b: Builtin, (a, c): (&Expr<'a>, &Expr<'a>)) -> Val {
        if let Some(v) = self.clamp_whole(origin, b, a, c) {
            return v;
        }
        let l = self.synth(a);
        let r = self.synth_beside(c, &l);
        self.min_max_of(origin, b, l, r)
    }

    /// [`Self::min_max`] of its two arguments' values.
    pub(super) fn min_max_of(&mut self, origin: Origin, b: Builtin, l: Val, r: Val) -> Val {
        if let (Val::Lit { lit: x, .. }, Val::Lit { lit: y, .. }) = (&l, &r)
            && let (Some(x), Some(y)) = (x.int(), y.int())
        {
            let v = if b == Builtin::Min {
                x.min(y)
            } else {
                x.max(y)
            };
            return Val::Lit {
                lit: Lit::Int(v),
                origin,
            };
        }
        // A `none` among two literals is judged beside the other, as a
        // literal operand is (operands_none.rs), not settled first (review
        // rv64b F6: `min(3, none)` asked for an annotation).
        let none = |v: &Val| !super::none_positions::nones(v).is_empty();
        let (l, r) = if l.waiting() && r.waiting() && !none(&l) && !none(&r) {
            (self.settle(l), self.settle(r))
        } else {
            (l, r)
        };
        let at = At {
            whole: origin,
            op: SOp::Add,
            text: builtin_word(b).to_owned(),
            form: Form::Call,
        };
        match self.operands(&at, l, r) {
            Val::Typed(e) => match e.kind {
                TKind::Binary { lhs, rhs, .. } => typed_call(origin, b, e.ty, vec![*lhs, *rhs]),
                _ => {
                    let why = self.defect(origin, format!("{} folded", builtin_word(b)));
                    Val::unknown(origin, why)
                }
            },
            v => self.poisoned_parts(origin, &[v]),
        }
    }

    /// `rand(a, b)` (04:90): two literal bounds take an expected type a
    /// literal stands in for (an integer, fixed point, an `Index`), each
    /// bound checked against it; with no expected type,
    /// D-ANNOTATION-NEEDED; where the expected type is no integer, the
    /// bounds' default, so the place refuses it. A typed bound gives the
    /// bounds' one type, as `+` does.
    fn rand(&mut self, origin: Origin, (a, c): (&Expr<'a>, &Expr<'a>), want: &Want) -> Val {
        let (l, r) = (self.synth(a), self.synth(c));
        if l.waiting() && r.waiting() {
            // Any expected type a literal stands in for (04:92): an
            // integer, fixed point, an `Index` (review rv46 M7).
            let lits: Vec<Lit> = [&l, &r]
                .iter()
                .filter_map(|v| match v {
                    Val::Lit { lit, .. } => Some(*lit),
                    _ => None,
                })
                .collect();
            let int = match (target(want), want) {
                // A draw is whole numbers (04 §6, Revision 1760): into a
                // fixed-point place it is an integer the place then refuses,
                // so its remedy can say how to convert it.
                (Some((Type::Scalar(s), _)), _) if s.fixed() => {
                    super::if_expr::ints_holding(&lits, false).map(Type::Scalar)
                }
                (Some((t @ (Type::Scalar(_) | Type::Index(..)), _)), _) if t != &Type::BOOL => {
                    Some(t.clone())
                }
                (_, Want::Integer(_) | Want::Unsigned(_)) => {
                    super::if_expr::ints_holding(&lits, matches!(want, Want::Unsigned(_)))
                        .map(Type::Scalar)
                }
                (None, Want::Nothing) => {
                    let text = self.text(origin);
                    let why = self.needs_annotation(origin, text, &format!("let r: u8 = {text}"));
                    return Val::unknown(origin, why);
                }
                _ => None,
            };
            let (l, r) = match int {
                Some(t) => {
                    let site = Site::named("argument", "rand", origin.span);
                    let w = Want::Exactly(t, site);
                    (self.fit(l, &w), self.fit(r, &w))
                }
                None => (self.settle(l), self.settle(r)),
            };
            return self.rand_of(origin, l, r);
        }
        self.rand_met(origin, l, r)
    }

    /// `rand(a, b)` written where its place failed: a typed bound is still
    /// judged as in [`Self::rand`]; two literal bounds, which only the
    /// place could type, say nothing more (review rv49 F2).
    pub(super) fn rand_alone(&mut self, c: &Call<'a>) {
        let args: Vec<&Expr<'a>> = c.args.iter().filter_map(written_value).collect();
        let [a, b] = args.as_slice() else {
            let _ = self.builtin_call(c, "rand", &Want::Nothing);
            return;
        };
        let (l, r) = (self.synth(a), self.synth(b));
        if !(l.waiting() && r.waiting()) {
            let _ = self.rand_met(c.origin, l, r);
        }
    }

    /// `rand`'s bounds, one of them typed, meeting as `+`'s operands do.
    fn rand_met(&mut self, origin: Origin, l: Val, r: Val) -> Val {
        if let Some(refused) = self.rand_fixed_bound(&l, &r) {
            return refused;
        }
        let at = At {
            whole: origin,
            op: SOp::Add,
            text: "rand".to_owned(),
            form: Form::Call,
        };
        match self.operands(&at, l, r) {
            Val::Typed(e) => match e.kind {
                TKind::Binary { lhs, rhs, .. } => {
                    typed_call(origin, Builtin::Rand(None), e.ty, vec![*lhs, *rhs])
                }
                _ => {
                    let why = self.defect(origin, "rand folded".to_owned());
                    Val::unknown(origin, why)
                }
            },
            v => self.poisoned_parts(origin, &[v]),
        }
    }

    fn rand_of(&mut self, origin: Origin, l: Val, r: Val) -> Val {
        if let Some(refused) = self.rand_fixed_bound(&l, &r) {
            return refused;
        }
        match (l, r) {
            (Val::Typed(l), Val::Typed(r)) if l.ty == r.ty => {
                let ty = l.ty.clone();
                typed_call(origin, Builtin::Rand(None), ty, vec![l, r])
            }
            (Val::Typed(l), Val::Typed(r)) => {
                let at = At {
                    whole: origin,
                    op: SOp::Add,
                    text: "rand".to_owned(),
                    form: Form::Call,
                };
                match self.operands(&at, Val::Typed(l), Val::Typed(r)) {
                    Val::Typed(e) => match e.kind {
                        TKind::Binary { lhs, rhs, .. } => {
                            typed_call(origin, Builtin::Rand(None), e.ty, vec![*lhs, *rhs])
                        }
                        _ => {
                            let why = self.defect(origin, "rand folded".to_owned());
                            Val::unknown(origin, why)
                        }
                    },
                    v => self.poisoned_parts(origin, &[v]),
                }
            }
            (l, r) => self.poisoned_parts(origin, &[l, r]),
        }
    }

    /// A built-in with a fixed signature: arguments in parameter order,
    /// each `Exactly(parameter type)`.
    fn signed_builtin(
        &mut self,
        c: &Call<'a>,
        b: Builtin,
        name: &str,
        (params, ret): (Vec<crate::symbols::FieldSig<'static>>, crate::ty::Ty),
    ) -> Val {
        // `tile_at`'s result and `settile`'s tile: the map's tile kind
        // (tile_calls.rs), which the signature leaves untyped.
        let tile = match b {
            Builtin::TileAt | Builtin::Settile => match self.map_tile_type(c) {
                Ok(t) => t,
                Err(why) => {
                    for a in &c.args {
                        let _ = self.loose_arg(a);
                    }
                    return Val::unknown(c.origin, why);
                }
            },
            _ => None,
        };
        // `blit` takes a canvas wherever it takes a picture (03 ▸ A canvas).
        let canvas = b == Builtin::Blit && self.canvas_first(c);
        let params: Vec<Param> = params
            .iter()
            .map(|p| Param {
                name: p.name.to_owned(),
                ty: match (b, p.name) {
                    (Builtin::Settile, "tile") => tile.clone(),
                    (Builtin::Blit, "picture") if canvas => Some(Type::Asset(AssetKind::Canvas)),
                    _ => self.decls.ty(&p.ty),
                },
                inout: false,
                default: None,
            })
            .collect();
        let ret = match &ret {
            crate::ty::Ty::Unit => Some(Type::Unit),
            crate::ty::Ty::Record(r) if r == crate::symbols::TILE_PROPS => Some(Type::TileProps),
            _ if b == Builtin::TileAt => tile,
            t => self.decls.ty(t),
        };
        match (self.bound_args(c, name, &params), ret) {
            // A refused argument leaves the declared result (calls.rs ▸
            // declared_call); `tile_at(3, 1, 2)`: no map, so no tile kind,
            // and the argument's refusal is the one error.
            (Err(why), Some(ret)) => Val::Typed(self.error_expr_of(c.origin, ret, why)),
            (Err(why), None) => Val::unknown(c.origin, why),
            (Ok(_), None) => {
                let why = self.defect(
                    c.origin,
                    format!("not yet elaborated: the result of {name}"),
                );
                Val::unknown(c.origin, why)
            }
            (Ok(args), Some(ret)) if b == Builtin::Center => self.centered(c.origin, ret, args),
            (Ok(args), Some(ret)) if b == Builtin::Blit => self.blitted(c.origin, ret, args),
            (Ok(args), Some(ret)) if b == Builtin::Canvas(CanvasOp::Stamp) => {
                self.stamped(c.origin, ret, args)
            }
            (Ok(args), Some(ret)) => Val::Typed(Typed {
                ty: ret,
                origin: c.origin,
                kind: TKind::Call(IrCall {
                    callee: IrCallee::Builtin(b),
                    args,
                }),
            }),
        }
    }
}

pub(super) fn typed_call(origin: Origin, b: Builtin, ty: Type, args: Vec<Typed>) -> Val {
    Val::Typed(Typed {
        ty,
        origin,
        kind: TKind::Call(IrCall {
            callee: IrCallee::Builtin(b),
            args: args.into_iter().map(IrArg::Value).collect(),
        }),
    })
}

/// The built-in callable named `name` (builtins.rs ▸ CALLABLES), except
/// `clamp`, which desugars, and the waits.
fn builtin_of(name: &str) -> Option<Builtin> {
    Some(match name {
        "abs" => Builtin::Abs,
        "sign" => Builtin::Sign,
        "min" => Builtin::Min,
        "max" => Builtin::Max,
        "floor" => Builtin::Floor,
        "ceil" => Builtin::Ceil,
        "round" => Builtin::Round,
        "sin" => Builtin::Sin,
        "cos" => Builtin::Cos,
        "aim" => Builtin::Aim,
        "rand" => Builtin::Rand(None),
        "len" => Builtin::Len,
        "any" => Builtin::Any,
        "all" => Builtin::All,
        "center" => Builtin::Center,
        "shown" => Builtin::Shown,
        "played" => Builtin::Played,
        "tile_at" => Builtin::TileAt,
        "props_at" => Builtin::PropsAt,
        "settile" => Builtin::Settile,
        "clear_edits" => Builtin::ClearEdits,
        "repaint" => Builtin::Repaint,
        "blit" => Builtin::Blit,
        "save" => Builtin::Save,
        "restore" => Builtin::Restore,
        "has_save" => Builtin::HasSave,
        "rotated" => Builtin::Rotated,
        "angle_of" => Builtin::AngleOf,
        "scroll_x_at" => Builtin::ScrollXAt,
        "scroll_y_at" => Builtin::ScrollYAt,
        "show_at" => Builtin::ShowAt,
        _ => return super::canvas_members::built_in(name).map(Builtin::Canvas),
    })
}

pub(super) fn builtin_word(b: Builtin) -> &'static str {
    match b {
        Builtin::Abs => "abs",
        Builtin::Sign => "sign",
        Builtin::Min => "min",
        Builtin::Max => "max",
        Builtin::Floor => "floor",
        Builtin::Ceil => "ceil",
        Builtin::Round => "round",
        Builtin::Rand(_) => "rand",
        _ => "a built-in",
    }
}
