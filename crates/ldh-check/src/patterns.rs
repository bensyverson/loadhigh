//! Patterns: binders, members and variants (`.Heal(t)`, `Action.Heal(t)`),
//! payloads (D-PATTERN-MISSING-PAYLOAD) and the exhaustiveness of `match`
//! (D-MATCH-NOT-EXHAUSTIVE), 03 ▸ Unions. A bare name always binds (rulings ▸
//! Twenty-fifth round 1), except that one naming a member of the matched
//! value's type is D-BARE-MEMBER (open question 37).

use ldh_diag::Code;
use ldh_syntax::ast::{MatchStmt, Name, Pattern, PatternShape};

use crate::check::{Checker, Local, LocalKind};
use crate::implicit::Members;
use crate::qualified_pattern::{Qualifier, has_no_members};
use crate::symbols::VariantSig;
use crate::ty::Ty;

/// Where a pattern stands. A single name at the root of a `let`, `if let`
/// or `for` pattern only binds, since nothing else could stand there; in a
/// `match` arm or a variant's sub-pattern it could have meant a member,
/// which D-BARE-MEMBER catches (the note under rulings ▸ Twenty-eighth
/// round 4).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PatternAt {
    Binding,
    Matching,
}

impl<'a> Checker<'a, '_> {
    /// Binds the names `p` introduces, typed from `ty` (the value matched).
    pub fn bind_pattern(
        &mut self,
        p: Pattern<'a>,
        ty: &Ty,
        at: PatternAt,
        kind: LocalKind,
        decl: &str,
    ) {
        let shape = p.shape();
        if let PatternShape::Path { path, subs } = &shape
            && (self.qualified_names_nothing(path)
                || self.qualified_of_another_type(p, path, ty, decl))
        {
            self.bind_subs(subs.clone().unwrap_or_default(), None, kind, decl);
            return;
        }
        match shape {
            PatternShape::Path { path, subs: None } if path.len() == 1 => {
                let name = path[0];
                if let Some(members) = Members::of(ty)
                    && at == PatternAt::Matching
                    && self.has_member(members, name.text)
                {
                    self.report_bare_member(name, members);
                    return;
                }
                let decl = format!("{decl} {}", name.text);
                self.bind(
                    name,
                    &decl,
                    Local {
                        ty: ty.clone(),
                        kind,
                        literal: None,
                    },
                );
            }
            PatternShape::Path { path, subs } if path.len() == 1 => {
                // `Heal(t)`: never a binder, since a binder has no payload.
                let name = path[0];
                let variant = self.variant_in(ty, name.text);
                if let (Some(members), Some(_)) = (Members::of(ty), &variant) {
                    self.report_bare_member(name, members);
                }
                self.bind_subs(subs.unwrap_or_default(), variant.as_ref(), kind, decl);
            }
            PatternShape::Path { path, subs: None } => {
                self.missing_payload(p, &path, ty);
            }
            PatternShape::Path {
                path,
                subs: Some(subs),
            } => {
                let variant = self.variant_of(&path, ty).map(|(_, v)| v.clone());
                self.bind_subs(subs, variant.as_ref(), kind, decl);
            }
            PatternShape::Member { name, subs } => {
                let variant = self.member_pattern(p, name, subs.is_some(), ty);
                if let Some(subs) = subs {
                    self.bind_subs(subs, variant.as_ref(), kind, decl);
                }
            }
            PatternShape::Tuple(subs) => {
                for sub in subs {
                    self.bind_pattern(sub, &Ty::Unknown, at, kind, decl);
                }
            }
            _ => {}
        }
    }

    /// Binds a variant's sub-patterns, typed by its payload fields in order.
    fn bind_subs(
        &mut self,
        subs: Vec<Pattern<'a>>,
        variant: Option<&VariantSig<'a>>,
        kind: LocalKind,
        decl: &str,
    ) {
        for (i, sub) in subs.into_iter().enumerate() {
            let fty = variant
                .and_then(|v| v.fields.get(i))
                .map_or(Ty::Unknown, |f| f.ty.clone());
            self.bind_pattern(sub, &fty, PatternAt::Matching, kind, decl);
        }
    }

    /// The variant named `name` of the union `ty` names, if any.
    fn variant_in(&self, ty: &Ty, name: &str) -> Option<VariantSig<'a>> {
        let Some(Members::Union(u)) = Members::of(ty) else {
            return None;
        };
        self.syms
            .unions
            .get(u)?
            .iter()
            .find(|v| v.name == name)
            .cloned()
    }

    /// `.name` against the matched type: D-UNKNOWN-NAME when the type lacks
    /// it, D-PATTERN-MISSING-PAYLOAD when a payload variant is written
    /// without sub-patterns. The variant, for its sub-patterns.
    fn member_pattern(
        &mut self,
        p: Pattern<'a>,
        name: Name<'a>,
        has_subs: bool,
        ty: &Ty,
    ) -> Option<VariantSig<'a>> {
        let Some(members) = Members::of(ty) else {
            // `.up` against a `u8`: as an is test's `x is .up` is
            // (implicit.rs ▸ member_of_memberless, private there).
            if has_no_members(ty) {
                let qualified = format!("{}.{}", ty.clone().defaulted(), name.text);
                self.report_unknown(&qualified, "", name.token.start, name.token.end());
            }
            return None;
        };
        if !self.has_member(members, name.text) {
            self.unknown_member(members.name(), name);
            return None;
        }
        let variant = self.variant_in(ty, name.text)?;
        if !has_subs && !variant.fields.is_empty() {
            let union = members.name().to_owned();
            self.report_missing_payload(p, &union, &variant);
        }
        Some(variant)
    }

    /// The variant a qualified pattern path names: in the qualifying union,
    /// else in the matched value's union.
    fn variant_of(&self, path: &[Name<'a>], ty: &Ty) -> Option<(&'a str, &VariantSig<'a>)> {
        let name = path.last()?.text;
        let union = match (path.len(), ty) {
            (2, _) => path[0].text,
            (_, Ty::Union(u)) => u.as_str(),
            _ => return None,
        };
        let (uname, vs) = self.syms.unions.get_key_value(union)?;
        vs.iter().find(|v| v.name == name).map(|v| (*uname, v))
    }

    /// D-PATTERN-MISSING-PAYLOAD for `Action.Heal`, a qualified payload
    /// variant with no sub-patterns.
    fn missing_payload(&mut self, p: Pattern<'a>, path: &[Name<'a>], ty: &Ty) {
        if path.len() != 2 {
            return;
        }
        let Some((union, variant)) = self
            .variant_of(path, ty)
            .filter(|(_, v)| !v.fields.is_empty())
            .map(|(u, v)| (u, v.clone()))
        else {
            return;
        };
        self.report_missing_payload(p, union, &variant);
    }

    /// Reports D-PATTERN-MISSING-PAYLOAD on `p`, a pattern for `variant` of
    /// `union` written without its payload; the fix writes one `_` per field.
    fn report_missing_payload(&mut self, p: Pattern<'a>, union: &str, variant: &VariantSig<'a>) {
        let payload = variant
            .fields
            .iter()
            .map(|f| format!("{}: {}", f.name, f.ty))
            .collect::<Vec<_>>()
            .join(", ");
        let binds = variant
            .fields
            .iter()
            .map(|f| f.name)
            .collect::<Vec<_>>()
            .join(", ");
        let (start, end) = p.syntax().range();
        let written = p.syntax().text();
        let wildcards = vec!["_"; variant.fields.len()].join(", ");
        let ignored = format!("{written}({wildcards})");
        let d = self
            .diagnostic(
                Code::PatternMissingPayload,
                start,
                end,
                &[
                    ("written", written),
                    ("ty", union),
                    ("variant", variant.name),
                    ("payload", &payload),
                    ("ignored", &ignored),
                    ("binds", &binds),
                ],
            )
            .with_fix(self.parse.span(start, end), written, ignored.clone())
            .expect("D-PATTERN-MISSING-PAYLOAD is fixable");
        self.out.diags.push(d);
    }

    pub fn match_stmt(&mut self, m: MatchStmt<'a>) {
        let ty = m.scrutinee().map_or(Ty::Unknown, |e| self.expr(e));
        self.exhaustive(m, &ty);
        self.none_arm_of_value(m, &ty);
        for arm in m.arms() {
            self.push();
            if let Some(p) = arm.pattern() {
                self.bind_pattern(p, &ty, PatternAt::Matching, LocalKind::Let, "match");
            }
            // An arm's body with no block is a statement: a call with no
            // result there is no value refused (question 180).
            let exprs: Vec<_> = arm.exprs().collect();
            let body = if arm.block().is_none() {
                exprs.len().checked_sub(1)
            } else {
                None
            };
            for (i, e) in exprs.into_iter().enumerate() {
                if Some(i) == body {
                    self.statement_expr(e);
                } else {
                    self.expr(e);
                }
            }
            if let Some(b) = arm.block() {
                self.block(b);
            }
            self.pop();
        }
    }

    /// D-MATCH-NOT-EXHAUSTIVE: a match on a union or enum names every
    /// variant, or has a catch-all arm. A guarded arm covers nothing.
    fn exhaustive(&mut self, m: MatchStmt<'a>, ty: &Ty) {
        let (tname, names): (&str, Vec<&str>) = match ty {
            Ty::Union(u) => match self.syms.unions.get(u.as_str()) {
                Some(vs) => (u, vs.iter().map(|v| v.name).collect()),
                None => return,
            },
            Ty::Enum(e) => match self.syms.enum_members(e.as_str()) {
                Some(ms) => (e, ms.clone()),
                None => return,
            },
            // A table's rows, as an enum's members (question 300).
            Ty::Row(t, _) => match self.syms.tables.get(t.as_str()) {
                Some(s) if !s.names.is_empty() => (t, s.names.clone()),
                _ => return,
            },
            _ => return,
        };
        let mut covered: Vec<&str> = Vec::new();
        for arm in m.arms() {
            if arm.syntax().has_word("if") {
                continue;
            }
            let Some(p) = arm.pattern() else { continue };
            let (last, subs, bare) = match p.shape() {
                PatternShape::Wildcard => return,
                // A qualifier that names nothing is D-UNKNOWN-NAME; counting
                // its arm missing too would report the one slip twice.
                PatternShape::Path { path, subs } => match self.pattern_qualifier(&path) {
                    Qualifier::Untyped => return,
                    // A qualified pattern of another type matches nothing.
                    Qualifier::Typed(q, _) if Members::of(&q).map(Members::name) != Some(tname) => {
                        continue;
                    }
                    _ => match path.last() {
                        Some(last) => (last.text, subs, path.len() == 1),
                        None => continue,
                    },
                },
                PatternShape::Member { name, subs } => (name.text, subs, false),
                _ => continue,
            };
            // A sub-pattern that does not match every value narrows the
            // arm, which then covers nothing (rulings ▸ Twenty-fifth round 3).
            if subs
                .as_ref()
                .is_some_and(|s| !s.iter().all(|p| crate::refutable::irrefutable(*p)))
            {
                continue;
            }
            if names.contains(&last) {
                // A bare member is D-BARE-MEMBER, and still counts for its
                // member, so the slip reports once.
                covered.push(last);
            } else if bare && subs.is_none() {
                return; // a binder catches everything
            }
        }
        let missing: Vec<&str> = names.into_iter().filter(|n| !covered.contains(n)).collect();
        if !missing.is_empty() {
            let missing = missing.join(", ");
            // A row type is named `foe_kinds.Row`, its table `foe_kinds`.
            let shown = ty.to_string();
            self.report_at(
                Code::MatchNotExhaustive,
                m.syntax(),
                &[("ty", &shown), ("missing", &missing)],
            );
        }
    }
}

/// Every name pattern `p` binds: a lone name, and the lone names inside a
/// tuple's or a variant's parentheses. Iterative, as deep as `p` goes.
pub(crate) fn binders(p: Pattern<'_>) -> Vec<Name<'_>> {
    let mut out = Vec::new();
    let mut stack = vec![p];
    while let Some(p) = stack.pop() {
        match p.shape() {
            PatternShape::Path { path, subs: None } if path.len() == 1 => out.push(path[0]),
            PatternShape::Path { subs: Some(s), .. }
            | PatternShape::Member { subs: Some(s), .. }
            | PatternShape::Tuple(s) => stack.extend(s),
            _ => {}
        }
    }
    out
}
