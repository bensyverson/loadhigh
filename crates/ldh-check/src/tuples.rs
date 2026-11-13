//! Tuples (03 ▸ Composite types; rulings ▸ Forty-third round 4): a tuple is
//! only a `v2` or a `vel2`, or a destructuring pattern, so it takes its type
//! from its context. Where the context expects a `v2` or `vel2` (an
//! annotated binding, a field, a parameter, a spawn's `pos:`, an assignment
//! or a compound assignment to one) its two components are checked against
//! `px` or `fx`, as a value of that type is; where it expects any other
//! known type, the tuple is a mismatch there ([`Ty::Tuple`]); and a
//! binding's whole initializer with no written type is D-ANNOTATION-NEEDED,
//! since the annotation chooses between the two. A tuple operand of
//! arithmetic beside a `v2` or `vel2`, on either side, takes that type, as a
//! literal operand takes the other's (rulings ▸ Forty-sixth round 11 and
//! Forty-eighth round 2, questions 204 and 215: `pos + (4, -8)`, `(4, -8) +
//! pos`). Where a `v2` or `vel2` is expected, a tuple of other than two
//! components is a mismatch. A destructuring with no written type, `let (a,
//! b, c) = (1, 2, 3)`, is several locals and no tuple (rulings ▸
//! Forty-eighth round 3, question 216).

use ldh_diag::Code;
use ldh_syntax::ast::{BinExpr, Expr, Name, Node, Pattern, PatternShape, TupleExpr};

use crate::check::{Checker, LocalKind};
use crate::patterns::PatternAt;
use crate::ty::Ty;

/// The component type of a `v2` or `vel2`.
fn component(want: &Ty) -> Option<Ty> {
    match want {
        Ty::V2 => Some(Ty::Px),
        Ty::Vel2 => Some(Ty::Fx),
        _ => None,
    }
}

/// The tuple `e` is, inside any parentheses.
pub(crate) fn whole_tuple(e: Expr<'_>) -> Option<TupleExpr<'_>> {
    let mut e = e;
    loop {
        match e {
            Expr::Paren(p) => e = p.inner()?,
            Expr::Tuple(t) => return Some(t),
            _ => return None,
        }
    }
}

/// Whether `e` is a tuple, inside any parentheses: a compound assignment to
/// a `v2` or `vel2` gives it that type (write.rs ▸ assign).
pub(crate) fn is_tuple(e: Expr<'_>) -> bool {
    whole_tuple(e).is_some()
}

/// Whether `e` is a tuple operand beside a left operand of type `l`, a
/// `v2` or `vel2`, which gives it its type (question 204).
pub(crate) fn tuple_beside(l: &Ty, e: Expr<'_>) -> bool {
    matches!(l, Ty::V2 | Ty::Vel2) && is_tuple(e)
}

impl<'a> Checker<'a, '_> {
    /// Types tuple `t` where its context expects `want`: the type when
    /// `want` is a `v2` or `vel2` and the tuple has two components, each
    /// checked against the component type; [`Ty::Tuple`] when `want` is
    /// another known type, which the context then reports as a mismatch;
    /// None, to type it as usual (untyped), when `want` is not known. Out of
    /// line: this runs from the expression walk (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn tuple_expecting(&mut self, t: TupleExpr<'a>, want: &Ty) -> Option<Ty> {
        if matches!(want, Ty::Unknown | Ty::Unit) {
            return None;
        }
        let Some(comp) = component(want) else {
            for item in t.items() {
                self.expr(item);
            }
            return Some(Ty::Tuple);
        };
        let items: Vec<Expr<'a>> = t.items().collect();
        if items.len() != 2 {
            // Question 204: not two components, so no `v2` or `vel2`.
            for item in items {
                self.expr(item);
            }
            return Some(Ty::Tuple);
        }
        let text = t.0.text();
        for (axis, e) in ["x", "y"].into_iter().zip(items) {
            let v = self.expr_expecting(e, &comp);
            let place = format!("{axis} of {text}");
            self.check_value(&comp, &v, e, "component", &place, e.syntax());
        }
        Some(want.clone())
    }

    /// Types tuple operand `e` of `b`, whose left operand is `l`, a `v2` or
    /// `vel2`: its type, its components checked against `l`'s; a tuple of
    /// other than two components is D-TYPE-MISMATCH. Out of line: this runs
    /// from the expression walk (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn tuple_operand(&mut self, b: BinExpr<'a>, e: Expr<'a>, l: &Ty) -> Ty {
        let Some(t) = whole_tuple(e) else {
            return self.expr(e);
        };
        let ty = match self.tuple_expecting(t, l) {
            Some(Ty::Tuple) => {
                // As a local's place does: no `as` makes a tuple a `v2`, so
                // the remedy names the expected type (08 ▸ D-TYPE-MISMATCH
                // ▸ Revision 44; review rv20 F5).
                let op = b.op_token().map_or("", |t| t.text(b.0.source));
                self.check_mismatch(l, &Ty::Tuple, e, &format!("operand of {op}"));
                Ty::Unknown
            }
            t => t.unwrap_or(Ty::Unknown),
        };
        let key = self.key(e.syntax());
        self.out.expr_types.insert(key, ty.clone());
        ty
    }

    /// Binds `let (a, b, …) = (x, y, …)` with no written type as that many
    /// locals, each typed by its component as `let a = x` would be (a
    /// literal component makes a literal-only local): no tuple exists at
    /// run time (rulings ▸ Forty-eighth round 3, question 216). True when
    /// bound; false, binding nothing, unless `p` is a tuple pattern and
    /// `value` a tuple of as many components.
    #[inline(never)]
    pub(crate) fn destructured_locals(&mut self, p: Pattern<'a>, value: Option<Expr<'a>>) -> bool {
        let (Some(t), PatternShape::Tuple(subs)) = (value.and_then(whole_tuple), p.shape()) else {
            return false;
        };
        let items: Vec<Expr<'a>> = t.items().collect();
        if items.len() != subs.len() {
            self.destructuring_count(p, t.0, subs.len(), items.len());
            return false;
        }
        for (sub, item) in subs.into_iter().zip(items) {
            let v = self
                .out
                .expr_types
                .get(&self.key(item.syntax()))
                .cloned()
                .unwrap_or(Ty::Unknown);
            let binder = crate::implicit::single_binder(sub);
            // A component keeps a pool as `let a = into` would (review
            // rv61 F4).
            self.pool_local("let", binder, &v);
            // Nor a ring's `T?`, as `let a = h.top()` would not (rulings ▸
            // Seventy-third round 7).
            let v = match binder {
                Some(b) if self.ring_result_held(&v, item, b.text) => Ty::Unknown,
                _ => v,
            };
            let (ty, literal) = self.untyped_local("let", binder, v, Some(item));
            self.bind_pattern(sub, &ty, PatternAt::Binding, LocalKind::Let, "let");
            if let (Some(lit), Some(b)) = (literal, binder) {
                self.set_literal(b.text, lit);
            }
        }
        true
    }

    /// D-TYPE-MISMATCH for `let (a, b) = (1, 2, 3)`: a pattern of `names`
    /// binders against a tuple `value` of `items` components binds nothing
    /// it can type (review rv26 F11).
    fn destructuring_count(&mut self, p: Pattern<'a>, value: Node<'a>, names: usize, items: usize) {
        let want = format!("{names} components");
        let got = format!("{items} components");
        let place = format!("let {}", p.0.text().trim());
        let expr = value.text().trim();
        let (start, end) = value.range();
        let d = self
            .diagnostic(
                Code::TypeMismatch,
                start,
                end,
                &[
                    ("want", &want),
                    ("place", &place),
                    ("got", &got),
                    ("expr", expr),
                ],
            )
            .with_remedy("give the pattern one name for each component");
        self.out.diags.push(d);
    }

    /// D-ANNOTATION-NEEDED for `let`/`var` `binder` = `value` with no
    /// written type, when `value` is a tuple, parenthesized or not: the
    /// annotation chooses between `v2` and `vel2` (rulings ▸ Forty-third
    /// round 4). Its components are still checked. Not fixable, since two
    /// types fit. True when reported; false when `value` is not a tuple, or
    /// when the binding has no single name (a destructuring pattern, `_`),
    /// which this leaves as it was.
    pub(crate) fn tuple_needs_annotation(
        &mut self,
        keyword: &str,
        binder: Option<Name<'a>>,
        value: Expr<'a>,
    ) -> bool {
        let (Some(t), Some(b)) = (whole_tuple(value), binder) else {
            return false;
        };
        for item in t.items() {
            self.expr(item);
        }
        let text = value.syntax().text();
        let why = format!("{text} needs an expected type");
        let example = format!(
            "{keyword} {name}: v2 = {text} or {keyword} {name}: vel2 = {text}",
            name = b.text
        );
        let (start, end) = value.syntax().range();
        self.report(
            Code::AnnotationNeeded,
            start,
            end,
            &[("name", b.text), ("why", &why), ("example", &example)],
        );
        true
    }

    /// D-ANNOTATION-NEEDED at each value of an `emit` of `event` (its
    /// arguments `args`) that is a pair, inside any parentheses, where no
    /// `emit` of the event types that value: nothing says whether it is a
    /// `v2` or a `vel2`, as the elaborator says it (elab/constructs.rs ▸
    /// tuple; review rv66c F3). Before, the pair read as Unknown, which
    /// agreed with anything, so the handler's binder went unjudged. A pair
    /// that names a pool is D-POOL-TYPE-PLACE instead (pool_param.rs ▸
    /// pool_emitted). A pair inside the pair is not reported again.
    #[inline(never)]
    pub(crate) fn untyped_pairs_emitted(&mut self, event: &str, args: &[ldh_syntax::ast::Arg<'a>]) {
        for (i, a) in args.iter().enumerate() {
            let Some(e) = a.value() else { continue };
            let Some(t) = whole_tuple(e) else { continue };
            if self.event_binder_type(event, i).is_known() || !self.pair_pools(e).is_empty() {
                continue;
            }
            let text = t.0.text();
            let example = format!("let p: v2 = {text}");
            let (start, end) = t.0.range();
            self.report(
                Code::AnnotationNeeded,
                start,
                end,
                &[
                    ("name", text),
                    ("why", "nothing here expects a type"),
                    ("example", &example),
                ],
            );
        }
    }
}
