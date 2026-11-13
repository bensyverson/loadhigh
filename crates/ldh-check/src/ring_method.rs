//! A ring method that changes its ring (03 ▸ ring: `push`, `pop`,
//! `clear`) is a write to the ring's place, so on a read-only parameter it
//! is D-PARAM-READONLY just as `h = []` is (03 ▸ Parameters). A call
//! statement's receiver base is resolved here too, for the effect pass.

use ldh_diag::Code;
use ldh_syntax::ast::{Arg, CallStmt, Expr, Name, Node, Place, PlaceSeg};

use crate::builtins;
use crate::check::{Checker, LocalKind, Owner};
use crate::program::Resolution;
use crate::ty::Ty;

/// The methods of `ring<T, N>` that change the ring, and those that read
/// it (03 ▸ ring).
pub const RING_WRITES: &[&str] = &["push", "pop", "clear"];
pub const RING_READS: &[&str] = &["size", "top"];

/// Whether `e` is a call of a ring's `pop` or `top`, outside a chain (a
/// chain's ring call gives the chain's optional value, chain_misuse.rs).
pub(crate) fn ring_result(e: Expr<'_>) -> bool {
    let Expr::Call(c) = e else { return false };
    let Some(Expr::Field(f)) = c.callee() else {
        return false;
    };
    f.name().is_some_and(|m| matches!(m.text, "pop" | "top")) && !crate::optional_chain::in_chain(e)
}

/// D-OPTIONAL-RESULT's remedy where local `name` would hold `value`, a
/// ring's `T?` (rulings ▸ Seventy-third round 7: unwrapped by `let … else`,
/// 03:40, or given a default), `default` the default for `T` where one
/// reads naturally. Shared with the elaborator (elab/stmts.rs), so both
/// word it alike.
pub(crate) fn held_remedy(name: &str, value: &str, default: Option<&str>) -> String {
    let unwrap = format!("unwrap it: let {name} = {value} else {{ … }}");
    match default {
        Some(d) => format!("{unwrap}, or give a default: let {name} = {value} ?? {d}"),
        None => unwrap,
    }
}

/// One step of a receiver path: a field, or an element.
enum Seg<'s> {
    Field(&'s str),
    Index,
}

/// The steps of a place's receiver segments.
fn steps_of<'s>(recv: &[PlaceSeg<'s>]) -> Vec<Seg<'s>> {
    recv.iter()
        .map(|s| match s {
            // A ring call through a chain writes that ring (the
            // optional-chaining design ▸ P12).
            PlaceSeg::Field(f) | PlaceSeg::OptField(f) => Seg::Field(f.text),
            PlaceSeg::Index(_) => Seg::Index,
        })
        .collect()
}

impl<'a> Checker<'a, '_> {
    /// Call statement place `p`, `recv.method`: checks a ring write
    /// through a read-only parameter.
    pub fn ring_method_place(&mut self, p: Place<'a>) {
        let segs = p.segments();
        let (Some(base), Some((PlaceSeg::Field(m), recv))) = (p.base(), segs.split_last()) else {
            return;
        };
        let steps = steps_of(recv);
        if recv.is_empty() {
            self.method_on_scalar(base, *m);
        } else {
            self.method_on_scalar_path(base.text, &steps, *m);
        }
        let text = p.0.text();
        let text = text.rsplit_once('.').map_or(text, |(t, _)| t);
        self.ring_write(base, &steps, m.text, p.0, text);
        // What the base names here, for the effect pass, whose own reading
        // of the body's names cannot tell a local from a global of that
        // name (effects/local_methods.rs ▸ method_stmt).
        if let Some(res) = self.bare_resolution(base.text) {
            let key = self.key(p.0);
            self.out.resolutions.insert(key, res);
        }
    }

    /// D-UNKNOWN-NAME at method `m` called on `recv`, a bare name of a
    /// number or a `bool`, which has no methods, named with its type as a
    /// member read is (`u8.foo`; review rv36 S2: `n.foo(m)` checked clean
    /// and the interpreter stopped on it).
    #[inline(never)]
    fn method_on_scalar(&mut self, recv: Name<'a>, m: Name<'a>) {
        let ty = match self.local(recv.text) {
            Some(l) => Some(l.ty.clone()),
            None => self
                .owner_field(recv.text)
                .or_else(|| self.syms.global(recv.text).cloned()),
        };
        let Some(ty) = ty else { return };
        if !matches!(ty.numeric(), Ty::Int(_) | Ty::Fx | Ty::Px | Ty::Bool) {
            return;
        }
        let qualified = format!("{}.{}", ty.numeric(), m.text);
        self.report_unknown(&qualified, "", m.token.start, m.token.end());
    }

    /// [`Self::method_on_scalar`] where the receiver is a path, `base`
    /// then `steps` (`self.hp.push(1)`, `hs[0].push(1)`), whose type
    /// [`Self::receiver_type`] knows.
    #[inline(never)]
    fn method_on_scalar_path(&mut self, base: &str, steps: &[Seg<'_>], m: Name<'a>) {
        let Some(ty) = self.receiver_type(base, steps) else {
            return;
        };
        if !matches!(ty.numeric(), Ty::Int(_) | Ty::Fx | Ty::Px | Ty::Bool) {
            return;
        }
        let qualified = format!("{}.{}", ty.numeric(), m.text);
        self.report_unknown(&qualified, "", m.token.start, m.token.end());
    }

    /// What bare name `name` resolves to where the check stands, in
    /// name_value's order (expr.rs); None for a name that resolves to
    /// nothing.
    fn bare_resolution(&self, name: &str) -> Option<Resolution> {
        if let Some(l) = self.local(name) {
            return Some(match l.kind {
                LocalKind::Param { .. } => Resolution::Param,
                _ => Resolution::Local,
            });
        }
        if self.owner_field(name).is_some() {
            return Some(Resolution::OwnerField);
        }
        if matches!(self.owner, Owner::Actor(_)) {
            if name == "self" {
                return Some(Resolution::Builtin);
            }
            if builtins::actor_field(name).is_some() {
                return Some(Resolution::ActorField);
            }
        }
        if let Some(def) = self.syms.def(name) {
            return Some(Resolution::Item(def));
        }
        builtins::value(name)
            .is_some()
            .then_some(Resolution::Builtin)
    }

    /// Method-call callee `callee`, `recv.method` in an expression: checks
    /// a ring write through a read-only parameter, and gives a ring
    /// method's result type (03 ▸ ring: `pop` and `top` give `T?`, `push`
    /// and `clear` no value; leaf `3gw6qr`), Unknown for any other.
    pub fn ring_method_expr(&mut self, callee: Expr<'a>) -> Ty {
        let Expr::Field(f) = callee else {
            return Ty::Unknown;
        };
        let (Some(m), Some(recv)) = (f.name(), f.base()) else {
            return Ty::Unknown;
        };
        if let Expr::Name(n) = recv
            && let Some(name) = n.name()
        {
            self.method_on_scalar(name, m);
        }
        let mut steps = Vec::new();
        let mut e = recv;
        let base = loop {
            e = match e {
                Expr::Field(x) => {
                    steps.push(Seg::Field(x.name().map_or("", |n| n.text)));
                    let Some(b) = x.base() else {
                        return Ty::Unknown;
                    };
                    b
                }
                Expr::Index(x) => {
                    steps.push(Seg::Index);
                    let Some(b) = x.base() else {
                        return Ty::Unknown;
                    };
                    b
                }
                Expr::Paren(x) => {
                    let Some(b) = x.inner() else {
                        return Ty::Unknown;
                    };
                    b
                }
                Expr::Name(n) => match n.name() {
                    Some(name) => break name,
                    None => return Ty::Unknown,
                },
                _ => return Ty::Unknown,
            };
        };
        steps.reverse();
        if !steps.is_empty() {
            self.method_on_scalar_path(base.text, &steps, m);
        }
        self.ring_write(base, &steps, m.text, recv.syntax(), recv.syntax().text());
        match (self.receiver_type(base.text, &steps), m.text) {
            (Some(Ty::Ring(elem, _)), "pop" | "top") => Ty::Optional(elem),
            (Some(Ty::Ring(..)), "push" | "clear") => Ty::Unit,
            _ => Ty::Unknown,
        }
    }

    /// A call whose callee `e` is no bare name, `recv.method(…)` in an
    /// expression: its receiver resolved, its type a ring method's result.
    /// Out of line, so `Checker::call`'s frame stays small (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn method_call(&mut self, e: Expr<'a>) -> Ty {
        let result = self.ring_method_expr(e);
        if let Expr::Field(f) = e
            && let Some(Expr::Name(n)) = f.base()
        {
            if self.local(n.name().map_or("", |w| w.text)).is_none() {
                self.def_name(n);
            }
        } else {
            self.expr(e);
        }
        result
    }

    /// The type of the path `base` then `steps` where the check stands,
    /// `base` a local, a field of the owner, `self` in an actor's body or
    /// a global; None for another.
    fn receiver_type(&self, base: &str, steps: &[Seg<'_>]) -> Option<Ty> {
        let mut ty = self
            .local(base)
            .map(|l| l.ty.clone())
            .or_else(|| self.owner_field(base))
            .or_else(|| match self.owner {
                // name_value's order (expr.rs): `self` after the owner's
                // fields (review rv64b F1: `self.q.pop()` typed Unknown).
                Owner::Actor(k) if base == "self" => Some(Ty::Kind(k.to_owned())),
                _ => None,
            })
            .or_else(|| self.syms.global(base).cloned())?;
        for s in steps {
            ty = match s {
                Seg::Field(f) => self.member_type(&ty, f),
                Seg::Index => match ty {
                    Ty::Array(t, _) | Ty::Ring(t, _) => *t,
                    _ => Ty::Unknown,
                },
            };
        }
        Some(ty)
    }

    /// Call statement `c`, when it is `r.push(.Move)` on a ring of a union:
    /// the argument is checked as a value of the ring's element type, so a
    /// bare payload variant is D-ARG-COUNT as `r.push(Act.Move)` is (review
    /// rv11 L5); any other argument is held to the element type as a stored
    /// value is. A statement's, since push gives no value; run from
    /// `stmt`, not `call`, whose frame a chain of nested calls repeats
    /// (tests/depth.rs).
    pub fn pushed_variant(&mut self, c: CallStmt<'a>) {
        let Some(p) = c.callee() else { return };
        let segs = p.segments();
        let (Some(base), Some((PlaceSeg::Field(m), recv))) = (p.base(), segs.split_last()) else {
            return;
        };
        if m.text != "push" {
            return;
        }
        let steps = steps_of(recv);
        let args: Vec<Arg<'a>> = c.args().collect();
        let Some(Ty::Ring(elem, _)) = self.receiver_type(base.text, &steps) else {
            return;
        };
        let [arg] = args.as_slice() else { return };
        let Some(value) = arg.value() else { return };
        if let Expr::Member(v) = value {
            if let Some(name) = v.name() {
                self.bare_variant_value(v.syntax(), &elem, name);
            }
            return;
        }
        // Held to the element type as any stored value is (review rv37
        // F3: `h.push(1.5)` on a `ring<u8, 4>` checked clean).
        let key = self.key(value.syntax());
        let got = self
            .out
            .expr_types
            .get(&key)
            .cloned()
            .unwrap_or(Ty::Unknown);
        let place = p.0.text().trim().to_owned();
        self.check_value(&elem, &got, value, "argument of", &place, value.syntax());
    }

    /// Method `m` of the path `base` then `steps`, at `at` (whose source,
    /// the receiver, is `text`).
    fn ring_write(&mut self, base: Name<'a>, steps: &[Seg<'_>], m: &str, at: Node<'a>, text: &str) {
        if !RING_WRITES.contains(&m) {
            return;
        }
        let Some(l) = self.local(base.text).cloned() else {
            return;
        };
        if !matches!(l.kind, LocalKind::Param { inout: false }) {
            return;
        }
        // A ring reached through an actor reference is the actor's, which
        // a read-only parameter may change (rulings ▸ Twenty-fifth round 4).
        let mut ty = l.ty.clone();
        for s in steps {
            if ty.is_actor_ref() {
                return;
            }
            ty = match s {
                Seg::Field(f) => self.member_type(&ty, f),
                Seg::Index => match ty {
                    Ty::Array(t, _) | Ty::Ring(t, _) => *t,
                    _ => Ty::Unknown,
                },
            };
        }
        if matches!(ty, Ty::Ring(..)) {
            self.param_readonly(at, base.text, &l.ty, text);
        }
    }

    /// D-OPTIONAL-RESULT where local `name` would hold `e`, typed `v`, a
    /// ring's `pop` or `top` giving a value's `T?`: a local may not hold
    /// it unnarrowed (rulings ▸ Seventy-third round 7, question 425 (a)).
    /// A ring of references or of `Dir` gives a storable optional (the
    /// optional-chaining design ▸ P2), which a local may hold. Whether it
    /// was refused.
    #[inline(never)]
    pub(crate) fn ring_result_held(&mut self, v: &Ty, e: Expr<'a>, name: &str) -> bool {
        if !ring_result(e) || !crate::chain_misuse::is_chained_value(v) {
            return false;
        }
        let value = e.syntax().text().trim();
        let default = match crate::optional_chain::present(v).numeric() {
            Ty::Int(_) | Ty::Fx | Ty::Px => Some("0"),
            Ty::Bool => Some("false"),
            Ty::V2 | Ty::Vel2 => Some("(0, 0)"),
            _ => None,
        };
        let (start, end) = e.syntax().range();
        let words = format!("stored in {name}");
        let d = self
            .diagnostic(
                Code::OptionalResult,
                start,
                end,
                &[
                    ("value", value),
                    ("use", &words),
                    ("default", default.unwrap_or("0")),
                    ("name", name),
                ],
            )
            .with_remedy(held_remedy(name, value, default));
        crate::shadow::judge_site(&mut self.out.diags, d);
        true
    }

    /// D-PARAM-READONLY: read-only parameter `param`, of type `ty`, is
    /// written at `at`, through place `place`.
    pub fn param_readonly(&mut self, at: Node<'a>, param: &str, ty: &Ty, place: &str) {
        let callable = match self.owner {
            Owner::Callable(c, _) => c,
            _ => "",
        };
        let tytext = ty.to_string();
        if !crate::shadow::ON {
            self.report_at(
                Code::ParamReadonly,
                at,
                &[
                    ("param", param),
                    ("callable", callable),
                    ("place", place),
                    ("ty", &tytext),
                ],
            );
        }
    }
}
