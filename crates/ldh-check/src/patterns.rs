//! Patterns: binders, members and variants (`.Heal(t)`, `Action.Heal(t)`),
//! payloads (D-PATTERN-MISSING-PAYLOAD) and the exhaustiveness of `match`
//! (D-MATCH-NOT-EXHAUSTIVE), 03 ▸ Unions. A bare name always binds (rulings ▸
//! Twenty-fifth round 1), except that one naming a member of the matched
//! value's type is D-BARE-MEMBER (open question 37).

use ldh_diag::Code;
use ldh_syntax::ast::{MatchStmt, Name, Pattern, PatternShape};

use crate::check::{Checker, Local, LocalKind};
use crate::implicit::Members;
use crate::symbols::{Def, VariantSig};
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

    /// A qualified pattern that names nothing: `Mod.calm` (no such type),
    /// `Rr.calm` (`Rr` a record), `Mood.nosuch` (no such member) are
    /// D-UNKNOWN-NAME, and match nothing. True when reported.
    fn qualified_names_nothing(&mut self, path: &[Name<'a>]) -> bool {
        let [q, member] = path else {
            return false;
        };
        if self.qualifier_names_nothing(*q, *member) {
            return true;
        }
        let members = match self.syms.def(q.text) {
            Some(Def::Enum) => Members::Enum(q.text),
            Some(Def::Union) => Members::Union(q.text),
            _ => return false,
        };
        if self.has_member(members, member.text) {
            return false;
        }
        self.unknown_member(q.text, *member);
        true
    }

    /// Whether `Q.member`'s qualifier names an enum or union.
    fn qualifier_is_typed(&self, path: &[Name<'a>]) -> bool {
        matches!(
            path,
            [q, _] if matches!(self.syms.def(q.text), Some(Def::Enum | Def::Union))
        )
    }

    /// `Mood.up` matched against a `Dir`: a qualified pattern whose type is
    /// another enum or union than the matched value's is D-TYPE-MISMATCH,
    /// and matches nothing. True when reported.
    fn qualified_of_another_type(
        &mut self,
        p: Pattern<'a>,
        path: &[Name<'a>],
        ty: &Ty,
        decl: &str,
    ) -> bool {
        let [qualifier, _] = path else {
            return false;
        };
        let named = match self.syms.def(qualifier.text) {
            Some(Def::Enum) => Ty::Enum(qualifier.text.to_owned()),
            Some(Def::Union) => Ty::Union(qualifier.text.to_owned()),
            _ => return false,
        };
        // A matched type with no members (`u8`) is another type too, as in
        // an is test (implicit.rs ▸ is_test); an Unknown one says nothing.
        let want = match Members::of(ty) {
            Some(subject) if qualifier.text == subject.name() => return false,
            Some(subject) => subject.name().to_owned(),
            None if has_no_members(ty) => ty.clone().defaulted().to_string(),
            None => return false,
        };
        let (start, end) = p.syntax().range();
        let place = format!("{} {decl} pattern", article(decl));
        let got = named.to_string();
        let d = self.diagnostic(
            Code::TypeMismatch,
            start,
            end,
            &[
                ("want", &want),
                ("place", &place),
                ("got", &got),
                ("expr", p.syntax().text()),
            ],
        );
        self.out.diags.push(d);
        true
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
        for arm in m.arms() {
            self.push();
            if let Some(p) = arm.pattern() {
                self.bind_pattern(p, &ty, PatternAt::Matching, LocalKind::Let, "match");
            }
            for e in arm.exprs() {
                self.expr(e);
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
                PatternShape::Path { path, .. }
                    if path.len() == 2 && !self.qualifier_is_typed(&path) =>
                {
                    return;
                }
                // A qualified pattern of another type matches nothing.
                PatternShape::Path { path, .. } if path.len() == 2 && path[0].text != tname => {
                    continue;
                }
                PatternShape::Path { path, subs } => match path.last() {
                    Some(last) => (last.text, subs, path.len() == 1),
                    None => continue,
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
            self.report_at(
                Code::MatchNotExhaustive,
                m.syntax(),
                &[("ty", tname), ("missing", &missing)],
            );
        }
    }
}

/// Whether `ty` is a known type that has no members or variants, against
/// which a member pattern matches nothing: not Unknown (which absorbs),
/// not an enum or union.
fn has_no_members(ty: &Ty) -> bool {
    !matches!(ty, Ty::Unknown | Ty::Unit) && Members::of(ty).is_none()
}

/// The article for a pattern's site: `an if let pattern`, `a match pattern`.
fn article(decl: &str) -> &'static str {
    if decl.starts_with('i') { "an" } else { "a" }
}
