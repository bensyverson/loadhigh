//! Patterns: binders, members and variants (`.Heal(t)`, `Action.Heal(t)`),
//! payloads (D-PATTERN-MISSING-PAYLOAD) and the exhaustiveness of `match`
//! (D-MATCH-NOT-EXHAUSTIVE), 03 ▸ Unions. A bare name always binds (rulings ▸
//! Twenty-fifth round 1), except that one naming a member of the matched
//! value's type is D-BARE-MEMBER (open question 37).

use ldh_syntax::ast::{MatchStmt, Name, Pattern, PatternShape};

use crate::check::{Checker, Local, LocalKind};
use crate::implicit::Members;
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
        // The rules on the pattern's shape are the elaborator's
        // (pattern_rules.rs); here it only binds.
        if let PatternShape::Path { path, subs } = &shape
            && crate::pattern_rules::Rules::new(self.syms, self.parse)
                .matches_nothing(p, path, ty, decl)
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
                let variant = self.variant_in(ty, path[0].text);
                self.bind_subs(subs.unwrap_or_default(), variant.as_ref(), kind, decl);
            }
            PatternShape::Path {
                path,
                subs: Some(subs),
            } => {
                let variant = self.variant_of(&path, ty).map(|(_, v)| v.clone());
                self.bind_subs(subs, variant.as_ref(), kind, decl);
            }
            PatternShape::Member {
                name,
                subs: Some(subs),
            } => {
                let variant = Members::of(ty)
                    .filter(|m| self.has_member(*m, name.text))
                    .and_then(|_| self.variant_in(ty, name.text));
                self.bind_subs(subs, variant.as_ref(), kind, decl);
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

    pub fn match_stmt(&mut self, m: MatchStmt<'a>) {
        let ty = m.scrutinee().map_or(Ty::Unknown, |e| self.expr(e));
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
