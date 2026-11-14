//! D-ANNOTATION-NEEDED naming the binder (03 ▸ Inference, rule 5; rulings
//! ▸ Twenty-fifth round 5, Forty-third round 4): a `let` or `var`, in a
//! body or at the top level, with no written type whose whole value is an
//! implicit member (parenthesized or not, called or not: `.down`,
//! `(.down)`, `.Fight(target: 1)`) or a tuple. Nothing expects a type
//! there, so the checker asks for one on the binding: `let d: Dir =
//! .down`, its fix where exactly one type declares the member. A tuple
//! has two (`v2`, `vel2`), so no fix. A member no type declares is the
//! construction's own D-UNKNOWN-NAME (constructs.rs), not this.

use ldh_diag::Code;
use ldh_ir::ast::Span;

use super::super::stmt::{Pattern, PatternKind};
use super::super::tree::{Callee, Expr, ExprKind, Ident};
use super::work::Upstream;
use super::{Elab, Reported};

impl<'a> Elab<'a, '_> {
    /// The value `v` of a `let` (a `var` where `mutable`) with no written
    /// type binding `pattern`, `name` where it is a name: D-ANNOTATION-NEEDED
    /// naming the binder where only its type could type the value, else
    /// [`Self::untyped_binding`]'s.
    pub(super) fn untyped_let(
        &mut self,
        pattern: &Pattern<'a>,
        v: &Expr<'a>,
        name: &str,
        mutable: bool,
    ) -> Result<ldh_ir::ast::Expr, Reported> {
        let keyword = if mutable { "var" } else { "let" };
        if let PatternKind::Name(id) = &pattern.kind
            && let Some(why) = self.binder_needs_annotation(keyword, *id, v)
        {
            return Err(why);
        }
        self.untyped_binding(pattern, v, name)
    }

    /// D-ANNOTATION-NEEDED for `keyword binder = value` with no written
    /// type, when `value` is a whole implicit member some type declares or
    /// a tuple; None for any other value, typed as it is. A tuple's
    /// components are typed for their own faults.
    #[inline(never)]
    pub(super) fn binder_needs_annotation(
        &mut self,
        keyword: &str,
        binder: Ident<'a>,
        value: &Expr<'a>,
    ) -> Option<Reported> {
        let (why, types, fix) = match &value.kind {
            ExprKind::Tuple(items) => {
                for i in items {
                    let _ = self.synth(i);
                }
                (None, ["v2".to_owned(), "vel2".to_owned()].to_vec(), false)
            }
            _ => {
                let m = whole_member(value)?;
                let owners = self.member_owners(m.text);
                if owners.is_empty() {
                    return None;
                }
                let fix = owners.len() == 1;
                (
                    Some(format!(".{} needs an expected type", m.text)),
                    owners,
                    fix,
                )
            }
        };
        let written = self.parenthesized_origin(value.origin);
        let text = self.text(written).to_owned();
        let why = why.unwrap_or_else(|| format!("{text} needs an expected type"));
        let example = types
            .iter()
            .map(|t| format!("{keyword} {}: {t} = {text}", binder.text))
            .collect::<Vec<_>>()
            .join(" or ");
        let mut d = self.catalog(
            Code::AnnotationNeeded,
            written,
            &[("name", binder.text), ("why", &why), ("example", &example)],
        );
        if fix {
            let at = Span {
                start: binder.span.end,
                end: binder.span.end,
            };
            d = d
                .with_fix(self.span(written.file.0, at), "", format!(": {}", types[0]))
                .expect("D-ANNOTATION-NEEDED is fixable when one type declares the member");
        }
        Some(self.report(d))
    }

    /// Each of a tuple's components typed alone, for its own faults. A
    /// component that is a tuple itself has no type either, which its
    /// enclosing tuple's report already says (one fault, one error), so
    /// only its components are typed.
    #[inline(never)]
    pub(super) fn components_alone(&mut self, items: &[Expr<'a>]) {
        for i in items {
            match &i.kind {
                ExprKind::Tuple(inner) => self.components_alone(inner),
                _ => {
                    let _ = self.synth(i);
                }
            }
        }
    }

    /// `let (a, b) = (1, 2, 3)`: the desugarer's D-TYPE-MISMATCH is the
    /// fault's one report (desugar/binding.rs ▸ destructuring_count), so
    /// the value's components are typed alone, for their own faults, and
    /// the tuple is not asked for a type. None for any other binding.
    pub(super) fn miscounted(
        &mut self,
        pattern: &Pattern<'a>,
        value: &Expr<'a>,
    ) -> Option<Reported> {
        let (PatternKind::Tuple(subs), ExprKind::Tuple(items)) = (&pattern.kind, &value.kind)
        else {
            return None;
        };
        if subs.len() == items.len() {
            return None;
        }
        self.components_alone(items);
        Some(Reported::upstream(Upstream::Desugarer))
    }

    /// The enums and unions that declare a member or variant `name`, and
    /// `Dir` for a direction, sorted.
    pub(super) fn member_owners(&self, name: &str) -> Vec<String> {
        let mut owners: Vec<String> = Vec::new();
        if super::fields::DIR_MEMBERS.contains(&name) {
            owners.push("Dir".to_owned());
        }
        for (e, members) in &self.decls.syms.enums {
            if members.contains(&name) {
                owners.push((*e).to_owned());
            }
        }
        for (u, variants) in &self.decls.syms.unions {
            if variants.iter().any(|v| v.name == name) {
                owners.push((*u).to_owned());
            }
        }
        owners.sort();
        owners.dedup();
        owners
    }
}

/// The implicit member `e` is, called or not: `.down`, `.Fight(target: 1)`.
fn whole_member<'a>(e: &Expr<'a>) -> Option<Ident<'a>> {
    match &e.kind {
        ExprKind::Member(m) => *m,
        ExprKind::Call(c) => match &c.callee {
            Callee::Expr(callee) => match callee.kind {
                ExprKind::Member(m) => m,
                _ => None,
            },
            Callee::Place(_) => None,
        },
        _ => None,
    }
}
