//! The writes the literal-only locals' quiet pass joins, and what the loud
//! pass reports at a declaration (infer_locals.rs has the scan): a typed
//! write or `&k` against an `inout` promotes the local to hold its value
//! and every value before it (03 Revisions 58 and 65); a local read since
//! its type was last set and then widened is D-ANNOTATION-NEEDED (Revision
//! 64, its reads Unknown after it), a widened one W-WIDENED-LOCAL
//! (Revision 76).

use ldh_diag::Code;
use ldh_ir::ast::{Origin, Sugar, Type};
use ldh_tables::Scalar;

use super::super::resolve::{Res, Slot};
use super::super::tree::{Expr, Place};
use super::infer_locals::{scalar_holding, step_of};
use super::{Elab, Reported, Val};

impl<'a> Elab<'a, '_> {
    /// The type found for the literal-only local at `slot`, if it is one.
    pub(super) fn literal_local(&self, slot: Slot) -> Option<Type> {
        self.frame
            .literal
            .types
            .get(&slot)
            .map(|s| Type::Scalar(*s))
    }

    /// A read of the local at `res` whose declaration is D-ANNOTATION-NEEDED
    /// (a literal-only local, or an event's binder, infer_events_untyped.rs):
    /// Unknown after that error, which silences what would follow (part
    /// 12 ▸ Unknown is poison), as today's checker leaves it untyped.
    #[inline(never)]
    pub(super) fn literal_poisoned(&self, res: Res) -> Option<Reported> {
        let s = match res {
            Res::Local(s) => s,
            Res::Temp(s) => return self.frame.untyped.contains(&s).then(Reported::issued),
            _ => return None,
        };
        let lit = &self.frame.literal;
        (lit.needed.contains_key(&s)
            || lit.inconsistent.contains(&s)
            || self.frame.untyped.contains(&s))
        .then(Reported::issued)
    }

    /// Notes a read of the local at `res` during the quiet pass.
    #[inline(never)]
    pub(super) fn note_literal_read(&mut self, res: Res) {
        if let Res::Local(s) = res
            && self.frame.literal.types.contains_key(&s)
        {
            self.frame.literal.read.insert(s);
        }
    }

    /// The quiet pass's typed write to place `p`, a literal-only local, of
    /// `value` at statement `at`: the value's type joined into the local's.
    /// Whether `p` is such a local (and the write is then done).
    #[inline(never)]
    pub(super) fn probe_write(&mut self, at: Origin, p: &Place<'a>, value: &Expr<'a>) -> bool {
        let Some(slot) = self.bare_local(p) else {
            return false;
        };
        if !self.frame.literal.types.contains_key(&slot) {
            return false;
        }
        let compound = at.sugar == Some(Sugar::CompoundAssign);
        let step = step_of(self, value, slot);
        let v = self.synth(value);
        if let Val::Typed(e) = &v
            && !compound
            && !step
        {
            let cause = self.text(at).to_owned();
            self.promote(slot, &e.ty, at, cause);
        }
        true
    }

    /// The quiet pass's `&p` against `inout` parameter type `ty`, `p` a
    /// literal-only local: it promotes as `p = t` with a `t: ty` would
    /// (03 Revision 65).
    pub(super) fn probe_ref(&mut self, p: &Place<'a>, ty: &Type, callee: &str) {
        if let Some(slot) = self.bare_local(p)
            && self.frame.literal.types.contains_key(&slot)
        {
            let cause = format!("passing &{} to {callee}", self.text(p.origin));
            self.promote(slot, ty, p.origin, cause);
        }
    }

    /// Joins a value of type `ty` written at `at` into the local at `slot`.
    fn promote(&mut self, slot: Slot, ty: &Type, at: Origin, cause: String) {
        let lit = &mut self.frame.literal;
        let (Some(&current), Some(&(lo, hi))) = (lit.types.get(&slot), lit.range.get(&slot)) else {
            return;
        };
        let Type::Scalar(given) = ty else { return };
        // No promotion across kinds (03 Revision 81).
        if given.integer() != current.integer() {
            return;
        }
        let (glo, ghi) = if given.integer() {
            (given.lo(), given.hi())
        } else {
            (
                lo,
                if *given == Scalar::Px {
                    Scalar::Px.hi()
                } else {
                    hi
                },
            )
        };
        let range = (lo.min(glo), hi.max(ghi));
        let joined = scalar_holding(current, range).unwrap_or(current);
        lit.range.insert(slot, range);
        if joined == current {
            return;
        }
        lit.types.insert(slot, joined);
        if lit.read.remove(&slot) && !lit.needed.contains_key(&slot) {
            lit.needed.insert(slot, cause.clone());
        }
        lit.widened.insert(slot, (at, cause));
        self.frame.locals.insert(slot, Type::Scalar(joined));
    }

    /// The loud pass's report at the declaration of literal-only local
    /// `name` (its token at `at`) at `slot`, written `keyword name = init`,
    /// of type `ty`:
    /// D-ANNOTATION-NEEDED or W-WIDENED-LOCAL where the scan found cause.
    #[inline(never)]
    pub(super) fn literal_local_report(
        &mut self,
        slot: Slot,
        name: &str,
        keyword: &str,
        at: Origin,
        init: Origin,
        ty: &Type,
    ) {
        let lit = &self.frame.literal;
        let ty_name = self.decls.name(ty);
        let example = format!("{keyword} {name}: {ty_name} = {}", self.text(init));
        let name_at = at;
        let d = if let Some(cause) = lit.needed.get(&slot) {
            let why = format!("{name} is used before {cause} makes it {ty_name}");
            self.catalog(
                Code::AnnotationNeeded,
                name_at,
                &[("name", name), ("why", &why), ("example", &example)],
            )
        } else if lit.inconsistent.contains(&slot) {
            let why = format!("no integer type holds every value assigned to {name}");
            let example = format!("{keyword} {name}: i32 = {}", self.text(init));
            self.catalog(
                Code::AnnotationNeeded,
                name_at,
                &[("name", name), ("why", &why), ("example", &example)],
            )
        } else if let (Some((cause_at, cause)), Some(own)) =
            (lit.widened.get(&slot), lit.own.get(&slot))
        {
            let own = own.name();
            let line = self.span(cause_at.file.0, cause_at.span).line.to_string();
            self.catalog(
                Code::WidenedLocal,
                name_at,
                &[
                    ("name", name),
                    ("ty", &ty_name),
                    ("own", own),
                    ("cause", cause),
                    ("line", &line),
                    ("example", &example),
                ],
            )
        } else {
            return;
        };
        self.report(d);
    }
}
