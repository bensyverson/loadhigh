//! D-NEVER-NONE for a value that is no optional (rulings ▸ Forty-ninth
//! round 23 and 25; Forty-eighth round 26), moved from the walk over the
//! CST (conditions.rs; question 428 (c); design part 12 ▸ Where the
//! checks no judge owns live), with its wording: `if let p = e` or `guard
//! let p = e` of a value of known type with no none always holds, as does
//! `let b` of a local that is no optional or of a constant or callable,
//! and a `none =>` arm of a `match` on such a value never matches. A
//! reference named alone is the flow walk's to judge, since a wait may
//! have ended it (optional_never.rs); a `let … else` is judged where it is
//! a statement.

use ldh_diag::Code;
use ldh_ir::ast::{Origin, Type};

use super::super::resolve::Res;
use super::super::stmt::{Arm, Pattern, PatternKind};
use super::super::tree::{Expr, ExprKind};
use super::{Elab, Reported, Val};
use crate::conditions::value_why;
use crate::optional_flow::never::{Form, wording};
use crate::symbols::Def;
use crate::ty::Ty;

impl<'a> Elab<'a, '_> {
    /// Whether `v`, a value as synthesized, is a number literal (or an
    /// operation on literals alone), which the walk called a number.
    pub(super) fn number_literal(v: &Val) -> bool {
        match v {
            Val::Lit { lit, .. } => !matches!(lit, super::Lit::None),
            Val::Pending(_) | Val::Set(_) => true,
            _ => false,
        }
    }

    /// D-NEVER-NONE for the `let` clause at `origin`, `pattern` bound (or
    /// `unwrap`ped) from `value`, typed `ty`, no optional; a number
    /// literal where `number`. None where the walk left it to another
    /// check.
    pub(super) fn never_none_clause(
        &mut self,
        pattern: &Pattern<'a>,
        (value, unwrap): (&Expr<'a>, bool),
        number: bool,
        ty: &Type,
        origin: Origin,
    ) -> Option<Reported> {
        let old = self.decls.old(ty);
        let reference = matches!(old, Ty::Kind(_) | Ty::Protocol(_));
        let named = self.named_alone(value);
        if origin.sugar == Some(ldh_ir::ast::Sugar::LetElse)
            || !old.is_known()
            || matches!(old, Ty::Unit)
            || (reference && named)
            || tuple_of_another_type(pattern, &old)
        {
            return None;
        }
        // An unwrapped name's origin is its whole clause, `let n`; any other
        // value is named as written, with its parentheses.
        let s = match (unwrap, &value.kind) {
            (true, ExprKind::Name(n)) => *n,
            _ => self.text(self.parenthesized_origin(value.origin)),
        };
        let why = if number {
            "it is a number".to_owned()
        } else {
            value_why(&old)
        };
        let binder = self.text(pattern.origin);
        let pool = self.names.by_origin.get(&value.origin) == Some(&Res::Item(Def::Pool));
        let each = if unwrap && pool {
            self.each_binder_at(origin, s)
        } else {
            String::new()
        };
        let form = match (unwrap, pool) {
            // Dropping `let ks` would leave no condition.
            (true, true) => Form::EachName(&each),
            (true, false) => Form::Unwrap,
            // `ks.hp` names no field, so a pool's binder is walked over.
            (false, true) => Form::Each(binder),
            (false, false) => Form::Bind(binder),
        };
        Some(self.never_none_at(origin, s, &why, &form, reference))
    }

    /// The binder a remedy's `for` over the set named `s` takes at
    /// `origin`: the set's first letter ([`each_binder`]), or it numbered,
    /// whichever no word of the item (a local, a parameter, the set, a
    /// field of its actor), no top-level name (a global, a constant, a
    /// kind, a module's member brought in), no field of the frame's actor
    /// or scene (a test's scene) and no built-in or reserved word is, so
    /// the remedy, followed, hides nothing (review rv98 F1).
    ///
    /// [`each_binder`]: crate::optional_flow::never::each_binder
    pub(super) fn each_binder_at(&mut self, origin: Origin, s: &str) -> String {
        let wanted = crate::optional_flow::never::each_binder(s);
        // Taken once per owner, not per remedy: copying the body's names
        // per remedy was quadratic in a body of many (review rv101 F4).
        let owner = self.frame.owner;
        if !matches!(&self.frame.owner_fields, Some((o, _)) if *o == owner) {
            let (fields, _) = self.body_names();
            let names = fields.iter().map(|f| f.name.to_owned()).collect();
            self.frame.owner_fields = Some((owner, names));
        }
        let fields = &self.frame.owner_fields.as_ref().expect("taken above").1;
        let syms = self.decls.syms;
        let free = |n: &str| {
            syms.def(n).is_none()
                && !fields.contains(n)
                && !crate::optional_flow::never::builtin_or_reserved(n)
        };
        let file = origin.file.0 as usize;
        self.taken
            .at(&self.files[file], file, origin.span.start as usize)
            .fresh_where(&wanted, free)
    }

    /// D-NEVER-NONE for `let b` at `origin`, `b` naming a constant, fn,
    /// proc or task (review rv26 F6): Some where so reported.
    pub(super) fn never_none_declaration(
        &mut self,
        value: &Expr<'a>,
        unwrap: bool,
        origin: Origin,
    ) -> Option<Reported> {
        let ExprKind::Name(name) = value.kind else {
            return None;
        };
        if !unwrap {
            return None;
        }
        let why = match self.names.by_origin.get(&value.origin)? {
            Res::Item(Def::Fn) => "it names a fn".to_owned(),
            Res::Item(Def::Proc) => "it names a proc".to_owned(),
            Res::Item(Def::Task) => "it names a task".to_owned(),
            _ => return None,
        };
        Some(self.never_none_at(origin, name, &why, &Form::Unwrap, false))
    }

    /// D-NEVER-NONE at the first `none =>` arm of the `match` on `s`,
    /// typed `ty`, a type with no none; a number literal where `number`.
    pub(super) fn none_arm_rule(
        &mut self,
        s: &Expr<'a>,
        ty: &Type,
        number: bool,
        arms: &[Arm<'a>],
    ) {
        let old = self.decls.old(ty);
        let reference = matches!(old, Ty::Kind(_) | Ty::Protocol(_));
        if !old.is_known()
            || matches!(old, Ty::Optional(_) | Ty::Unit)
            || (reference && self.named_alone(s))
        {
            return;
        }
        let none = arms
            .iter()
            .filter_map(|a| a.pattern.as_ref())
            .find(|p| matches!(p.kind, PatternKind::Keyword("none")));
        if let Some(p) = none {
            let subject = self.text(self.parenthesized_origin(s.origin));
            let why = if number {
                "it is a number".to_owned()
            } else {
                value_why(&old)
            };
            self.never_none_at(p.origin, subject, &why, &Form::NoneArm, reference);
        }
    }

    /// Whether `e` is a name written alone, with no parentheses around it:
    /// what the flow walk judges (optional_never.rs reads a CST
    /// `Expr::Name`); the Core drops a parenthesized name's parentheses
    /// (review rv85 F1).
    fn named_alone(&self, e: &Expr<'a>) -> bool {
        matches!(e.kind, ExprKind::Name(_)) && self.parenthesized_origin(e.origin) == e.origin
    }

    /// D-NEVER-NONE at `at`, `s` being `why` never none, in `form`.
    fn never_none_at(
        &mut self,
        at: Origin,
        s: &str,
        why: &str,
        form: &Form<'_>,
        reference: bool,
    ) -> Reported {
        let (test, outcome, action) = wording(form, s, reference);
        let d = self.catalog(
            Code::NeverNone,
            at,
            &[
                ("subject", s),
                ("why", why),
                ("test", &test),
                ("outcome", outcome),
                ("action", &action),
            ],
        );
        self.report_moved(vec![d]);
        Reported::issued()
    }
}

/// Whether `p` is a tuple pattern a value of type `v` cannot match, no
/// vector or a vector and a tuple of another count: the elaborator's
/// D-TYPE-MISMATCH is that clause's one report (question 432).
fn tuple_of_another_type(p: &Pattern<'_>, v: &Ty) -> bool {
    match &p.kind {
        PatternKind::Tuple(ps) => !matches!(v, Ty::V2 | Ty::Vel2) || ps.len() != 2,
        _ => false,
    }
}

/// Whether `p` matches every value: a binder, `_`, or a tuple of them.
pub(super) fn irrefutable(p: &Pattern<'_>) -> bool {
    match &p.kind {
        PatternKind::Wildcard | PatternKind::Name(_) | PatternKind::Temp(_) => true,
        PatternKind::Path { path, subs: None } => path.len() == 1,
        PatternKind::Tuple(ps) => ps.iter().all(irrefutable),
        _ => false,
    }
}
