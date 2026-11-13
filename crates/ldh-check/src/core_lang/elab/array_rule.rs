//! The array rule `[for i in lo..hi: e]` (03 ▸ Arrays): its element
//! `Exactly(element type)` of the expected array, its bounds a range's, and
//! B - A elements where both bounds are literals, which the place's length
//! must equal (array_rule.rs; review rv46 M2).

use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, LocalSlot, Origin, Type};

use super::super::resolve::Res;
use super::super::tree::{Expr, Ident};
use super::contextual::target;
use super::{Elab, Reported, Site, Val, Want};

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
        let (elem, n, site) = ((**elem).clone(), *n, site.clone());
        let bounds = self.range(origin, ldh_syntax::ast::BinOp::Range, lo, hi);
        let slot = binder.and_then(|b| self.rule_binder(lo.origin, b));
        if let (Some(s), Some((from, to))) = (slot, &bounds) {
            let ty = Self::range_binder_type(ldh_syntax::ast::BinOp::Range, from, to);
            self.frame.locals.insert(s, ty);
            self.frame.fixed.insert(s);
        }
        let element_site = Site::element(0, body.origin.span);
        let element = self.check(body, &Want::Exactly(elem.clone(), element_site));
        let element = match element {
            Val::Typed(e) => e,
            v => return self.poisoned_parts(origin, &[v]),
        };
        // `range` gives None only after it reported (operands.rs ▸ range).
        let Some((from, to)) = bounds else {
            return Val::unknown(origin, Reported::issued());
        };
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
