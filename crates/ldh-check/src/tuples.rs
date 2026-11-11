//! Tuples (03 ▸ Composite types; rulings ▸ Forty-third round 4): a tuple is
//! only a `v2` or a `vel2`, or a destructuring pattern, so it takes its type
//! from its context. Where the context expects a `v2` or `vel2` (an
//! annotated binding, a field, a parameter, a spawn's `pos:`, an assignment
//! or a compound assignment to one) its two components are checked against
//! `px` or `fx`, as a value of that type is; where it expects any other
//! known type, the tuple is a mismatch there ([`Ty::Tuple`]); and a
//! binding's whole initializer with no written type is D-ANNOTATION-NEEDED,
//! since the annotation chooses between the two. A tuple anywhere else (an
//! operand, `pos + (4, -8)`) is left untyped: the ruling names no such
//! context.

use ldh_diag::Code;
use ldh_syntax::ast::{Expr, Name, TupleExpr};

use crate::check::Checker;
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
fn whole_tuple(e: Expr<'_>) -> Option<TupleExpr<'_>> {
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
            return None;
        }
        let text = t.0.text();
        for (axis, e) in ["x", "y"].into_iter().zip(items) {
            let v = self.expr_expecting(e, &comp);
            let place = format!("{axis} of {text}");
            self.check_value(&comp, &v, e, "component", &place, e.syntax());
        }
        Some(want.clone())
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
}
