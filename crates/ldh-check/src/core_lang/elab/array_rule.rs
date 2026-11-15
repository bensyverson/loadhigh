//! The array rule `[for i in lo..hi: e]` (03 ▸ Arrays): its element
//! `Exactly(element type)` of the expected array, its bounds a range's, and
//! B - A elements where both bounds are literals, which the place's length
//! must equal (array_rule.rs; review rv46 M2).

use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, LocalSlot, Origin, Type};

use super::super::resolve::Res;
use super::super::tree::{Expr, ExprKind, Ident};
use super::contextual::target;
use super::{Elab, Reported, Site, Val, Want};

/// How long an array rule is.
#[derive(Clone, Copy)]
pub(super) enum RuleLen {
    /// Its place's length, which bounds that are constants must equal.
    Place(u32),
    /// Its bounds', B - A, which must be constants: a place that writes no
    /// length (a `dialog`'s choice, dialog_choice.rs; review rv101 F5).
    Bounds,
}

impl<'a> Elab<'a, '_> {
    /// `[for i in lo..hi: e]` against `want`.
    pub(super) fn rule(
        &mut self,
        origin: Origin,
        binder: Option<Ident<'a>>,
        (lo, hi): (&Expr<'a>, &Expr<'a>),
        body: &Expr<'a>,
        want: &Want,
    ) -> Val {
        let Some((Type::Array(elem, n), site)) = target(want) else {
            let text = self.text(origin);
            let why = match want {
                Want::Nothing => {
                    self.needs_annotation(origin, text, &format!("let a: u8[N] = {text}"))
                }
                w => self.construction_mismatch(origin, "an array rule", w),
            };
            return Val::unknown(origin, why);
        };
        let of = ((**elem).clone(), RuleLen::Place(*n));
        self.rule_of(origin, binder, (lo, hi), body, of, site.clone())
    }

    /// `[for i in lo..hi: e]` of elements `elem`, `len` long, in the place
    /// `site` names.
    pub(super) fn rule_of(
        &mut self,
        origin: Origin,
        binder: Option<Ident<'a>>,
        (lo, hi): (&Expr<'a>, &Expr<'a>),
        body: &Expr<'a>,
        (elem, len): (Type, RuleLen),
        site: Site,
    ) -> Val {
        let bounds = self.range(origin, ldh_syntax::ast::BinOp::Range, lo, hi);
        let n = match (len, &bounds) {
            (RuleLen::Place(n), _) => n,
            (RuleLen::Bounds, Some((from, to))) => match self.bounds_len(from, to) {
                Some(n) => n,
                None => {
                    let why = self.bounds_not_constant(origin, (lo, hi), &elem);
                    return Val::unknown(origin, why);
                }
            },
            // `range` gives None only after it reported (operands.rs ▸ range).
            (RuleLen::Bounds, None) => return Val::unknown(origin, Reported::issued()),
        };
        let slot = binder.and_then(|b| self.rule_binder(lo.origin, b));
        if let (Some(s), Some((from, to))) = (slot, &bounds) {
            let ty = Self::range_binder_type(ldh_syntax::ast::BinOp::Range, from, to);
            self.frame.locals.insert(s, ty);
            self.frame.fixed.insert(s);
        }
        // A nested rule of literal bounds is typed as its own shape, and a
        // shape other than the place's is refused on the whole rule, naming
        // its own type (array_rule.rs ▸ array_rule: "a nested rule's own
        // type").
        let nested = own_shape(body, &elem)
            .filter(|own| *own != elem)
            .zip(literal_len(lo, hi));
        let body_want = nested.as_ref().map_or(&elem, |(own, _)| own);
        let element_site = Site::element(0, body.origin.span);
        let element = self.check(body, &Want::Exactly(body_want.clone(), element_site));
        let element = match element {
            Val::Typed(e) => e,
            v => return self.poisoned_parts(origin, &[v]),
        };
        // `range` gives None only after it reported (operands.rs ▸ range).
        let Some((from, to)) = bounds else {
            return Val::unknown(origin, Reported::issued());
        };
        if let Some((own, len)) = nested {
            let want = Type::Array(Box::new(elem), n);
            let got = Type::Array(Box::new(own), len);
            let why = self.array_mismatch(origin, &want, &got, &site);
            return Val::unknown(origin, why);
        }
        let literal = |e: &Typed| match (&e.kind, &e.ty) {
            (TKind::Const(v), Type::Scalar(s)) if s.integer() => Some(v.raw()),
            _ => None,
        };
        if let (Some(a), Some(b)) = (literal(&from), literal(&to))
            && b >= a
            && (b - a) as u64 != u64::from(n)
        {
            let why = self.length_mismatch(origin, &elem, (n, (b - a) as u64), &site);
            return Val::unknown(origin, why);
        }
        let Some(s) = slot else {
            let why = self.defect(origin, "an array rule's binder with no slot".to_owned());
            return Val::unknown(origin, why);
        };
        Val::Typed(Typed {
            ty: Type::Array(Box::new(elem), n),
            origin,
            kind: TKind::ArrayRule {
                binder: LocalSlot(s.0),
                from: Box::new(from),
                to: Box::new(to),
                element: Box::new(element),
            },
        })
    }
}

/// The type rule body `e` has of itself where it is a rule of literal
/// bounds, `want` its expected type: its own length, and as its element
/// its own nested rule's shape or `want`'s element. None for anything else.
fn own_shape(e: &Expr<'_>, want: &Type) -> Option<Type> {
    let ExprKind::Rule { lo, hi, body, .. } = &e.kind else {
        return None;
    };
    let Type::Array(inner, _) = want else {
        return None;
    };
    let len = literal_len(lo, hi)?;
    let elem = match body.kind {
        ExprKind::Rule { .. } => own_shape(body, inner)?,
        _ => (**inner).clone(),
    };
    Some(Type::Array(Box::new(elem), len))
}

/// B - A for a rule whose bounds are integer literals, B no less than A.
pub(super) fn literal_len(lo: &Expr<'_>, hi: &Expr<'_>) -> Option<u32> {
    let int = |e: &Expr<'_>| match e.kind {
        ExprKind::Lit(ldh_syntax::ast::LitKind::Int, text) => crate::expr::parse_int(text),
        _ => None,
    };
    let (a, b) = (int(lo)?, int(hi)?);
    u32::try_from(b.checked_sub(a)?).ok()
}

impl<'a> Elab<'a, '_> {
    /// B - A for bounds `from` and `to` that are constants (none where B is
    /// less), else None.
    fn bounds_len(&self, from: &Typed, to: &Typed) -> Option<u32> {
        let (a, b) = (self.constant_value(from)?, self.constant_value(to)?);
        u32::try_from(b.saturating_sub(a).max(0)).ok()
    }

    /// D-ANNOTATION-NEEDED for a rule of elements `elem` at `origin` whose
    /// length is its bounds', `lo..hi`, which are no constants: an
    /// annotation gives it its length.
    fn bounds_not_constant(
        &mut self,
        origin: Origin,
        (lo, hi): (&Expr<'a>, &Expr<'a>),
        elem: &Type,
    ) -> Reported {
        let text = self.text(origin);
        let bounds = format!("{}..{}", self.text(lo.origin), self.text(hi.origin));
        let why = format!("its length is its bounds', and {bounds} is no constant");
        let example = format!("let a: {}[N] = {text}, N its length", self.decls.name(elem));
        let d = self.catalog(
            ldh_diag::Code::AnnotationNeeded,
            origin,
            &[("name", text), ("why", &why), ("example", &example)],
        );
        self.report(d)
    }

    /// The slot the resolver gave array rule binder `b` (resolve/expr.rs ▸
    /// rule), keyed by a hidden origin at its span in `lo`'s file.
    fn rule_binder(&self, lo: Origin, b: Ident<'a>) -> Option<super::super::resolve::Slot> {
        let at = Origin::hidden(lo.file, b.span, ldh_ir::ast::Hidden::Implied);
        match self.names.by_origin.get(&at) {
            Some(Res::Local(s)) => Some(*s),
            _ => None,
        }
    }
}
