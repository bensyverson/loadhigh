//! Patterns: binders, variants with payloads (D-PATTERN-MISSING-PAYLOAD)
//! and the exhaustiveness of `match` (D-MATCH-NOT-EXHAUSTIVE), 03 ▸ Unions.

use ldh_diag::Code;
use ldh_syntax::ast::{MatchStmt, Name, Pattern, PatternShape};

use crate::check::{Checker, Local, LocalKind};
use crate::symbols::VariantSig;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// Binds the names `p` introduces, typed from `ty` (the value matched).
    pub fn bind_pattern(&mut self, p: Pattern<'a>, ty: &Ty, kind: LocalKind, decl: &str) {
        match p.shape() {
            PatternShape::Path { path, subs: None } if path.len() == 1 => {
                let name = path[0];
                if self.syms.is_plain_member(name.text, decl == "match") {
                    return;
                }
                if self.missing_payload(p, &path, ty) {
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
            PatternShape::Path { path, subs: None } => {
                self.missing_payload(p, &path, ty);
            }
            PatternShape::Path {
                path,
                subs: Some(subs),
            } => {
                let variant = self.variant_of(&path, ty).map(|(_, v)| v.clone());
                for (i, sub) in subs.into_iter().enumerate() {
                    let fty = variant
                        .as_ref()
                        .and_then(|v| v.fields.get(i))
                        .map_or(Ty::Unknown, |f| f.ty.clone());
                    self.bind_pattern(sub, &fty, kind, decl);
                }
            }
            PatternShape::Tuple(subs) => {
                for sub in subs {
                    self.bind_pattern(sub, &Ty::Unknown, kind, decl);
                }
            }
            _ => {}
        }
    }

    /// The variant a pattern path names: in the qualifying union, else in
    /// the matched value's union, else the first union that declares it.
    fn variant_of(&self, path: &[Name<'a>], ty: &Ty) -> Option<(&'a str, &VariantSig<'a>)> {
        let name = path.last()?.text;
        let union = match (path.len(), ty) {
            (2, _) => Some(path[0].text),
            (_, Ty::Union(u)) => Some(u.as_str()),
            _ => None,
        };
        match union {
            Some(u) => {
                let (uname, vs) = self.syms.unions.get_key_value(u)?;
                vs.iter().find(|v| v.name == name).map(|v| (*uname, v))
            }
            None => self
                .syms
                .unions
                .iter()
                .find_map(|(u, vs)| vs.iter().find(|v| v.name == name).map(|v| (*u, v))),
        }
    }

    /// D-PATTERN-MISSING-PAYLOAD: a bare name for a variant with a payload.
    /// True when reported.
    fn missing_payload(&mut self, p: Pattern<'a>, path: &[Name<'a>], ty: &Ty) -> bool {
        let Some(last) = path.last() else {
            return false;
        };
        let candidates: Vec<(&str, VariantSig<'a>)> = match (path.len(), ty) {
            (1, Ty::Union(_)) | (2, _) => self
                .variant_of(path, ty)
                .filter(|(_, v)| !v.fields.is_empty())
                .map(|(u, v)| (u, v.clone()))
                .into_iter()
                .collect(),
            _ => self
                .syms
                .payload_variants(last.text)
                .into_iter()
                .map(|(u, v)| (u, v.clone()))
                .collect(),
        };
        let Some((union, first)) = candidates.first() else {
            return false;
        };
        let payload = first
            .fields
            .iter()
            .map(|f| format!("{}: {}", f.name, f.ty))
            .collect::<Vec<_>>()
            .join(", ");
        let binds = first
            .fields
            .iter()
            .map(|f| f.name)
            .collect::<Vec<_>>()
            .join(", ");
        let (start, end) = p.syntax().range();
        let mut d = self.diagnostic(
            Code::PatternMissingPayload,
            start,
            end,
            &[
                ("variant", last.text),
                ("ty", union),
                ("payload", &payload),
                ("binds", &binds),
            ],
        );
        let arity = first.fields.len();
        if candidates.iter().all(|(_, v)| v.fields.len() == arity) {
            let written = p.syntax().text();
            let wildcards = vec!["_"; arity].join(", ");
            d = d
                .with_fix(
                    self.parse.span(start, end),
                    written,
                    format!("{written}({wildcards})"),
                )
                .expect("D-PATTERN-MISSING-PAYLOAD is fixable");
        }
        self.out.diags.push(d);
        true
    }

    pub fn match_stmt(&mut self, m: MatchStmt<'a>) {
        let ty = m.scrutinee().map_or(Ty::Unknown, |e| self.expr(e));
        self.exhaustive(m, &ty);
        for arm in m.arms() {
            self.push();
            if let Some(p) = arm.pattern() {
                self.bind_pattern(p, &ty, LocalKind::Let, "match");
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

    /// Whether a sub-pattern matches every value: `_`, a binder, or a tuple
    /// of those.
    fn irrefutable(&self, p: Pattern<'a>) -> bool {
        match p.shape() {
            PatternShape::Wildcard => true,
            PatternShape::Path { path, subs: None } if path.len() == 1 => {
                !self.syms.is_plain_member(path[0].text, true)
                    && self.syms.payload_variants(path[0].text).is_empty()
            }
            PatternShape::Tuple(subs) => subs.into_iter().all(|s| self.irrefutable(s)),
            _ => false,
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
            Ty::Enum(e) => match self.syms.enums.get(e.as_str()) {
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
            match p.shape() {
                PatternShape::Wildcard => return,
                PatternShape::Path { path, subs } => {
                    let Some(last) = path.last() else { continue };
                    // A sub-pattern that does not match every value narrows
                    // the arm, which then covers nothing (rulings ▸
                    // Twenty-fifth round 3).
                    let narrowed = subs
                        .as_ref()
                        .is_some_and(|s| !s.iter().all(|p| self.irrefutable(*p)));
                    if narrowed {
                        continue;
                    }
                    if names.contains(&last.text) {
                        covered.push(last.text);
                    } else if path.len() == 1
                        && subs.is_none()
                        && !self.syms.is_plain_member(last.text, true)
                        && self.syms.payload_variants(last.text).is_empty()
                    {
                        return; // a binder catches everything
                    }
                }
                _ => {}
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
