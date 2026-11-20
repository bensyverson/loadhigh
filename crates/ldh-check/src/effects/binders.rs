//! The binders of one body, for scope.rs: each name a statement binds and
//! the type the checker gives it (check.rs ▸ stmt, patterns.rs), read
//! again since the checker does not record a binder's type. A name bound
//! by a pattern this cannot type is Unknown; a `let` holding ROM data is
//! recorded as such (storage.rs ▸ in_rom).

use std::collections::HashSet;

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{LetClause, Node, Pattern, PatternShape, Stmt};

use super::scope::Scope;
use super::walk::{NodeId, id, preorder};
use crate::ty::Ty;

impl<'a> Scope<'_, 'a> {
    /// Records every binding under statement `n`, from one walk.
    pub(super) fn binders(&mut self, n: Node<'a>) {
        let mut typed: HashSet<NodeId> = HashSet::new();
        for d in preorder(n, |_| true) {
            if let Some(s) = Stmt::cast(d) {
                self.typed_binder(s, &mut typed);
            }
            // `let PATTERN = e` in a condition: an `if let`'s, a chain's or
            // a guard's, bound to the value of the optional `e`. `let b`
            // binds nothing new (leaf `VFAGKn`'s checker half narrows it).
            if let Some(l) = LetClause::cast(d)
                && let Some(p) = l.pattern()
            {
                let v = l.value().map_or(Ty::Unknown, |e| self.ty(e.syntax()));
                let origin = l.value().and_then(|e| self.origin(e.syntax()));
                if !self.bind_origin(p, &unwrap(v.clone()), origin, &mut typed) {
                    self.bind_pattern(p, &unwrap(v), &mut typed);
                }
            }
            if d.kind() == NodeKind::VarStmt
                && let Stmt::Var(v) = Stmt::cast(d).expect("a var statement")
                && let Some(name) = v.name()
            {
                let ty = v
                    .ty()
                    .and_then(|t| self.program.symbols.resolve_type(t).ok())
                    .or_else(|| v.value().map(|e| self.ty(e.syntax())))
                    .unwrap_or(Ty::Unknown);
                self.bind(name.text, ty);
            }
            if d.kind() == NodeKind::MatchStmt {
                let ty = d
                    .children()
                    .find(|c| c.kind() != NodeKind::Arm)
                    .map_or(Ty::Unknown, |s| self.ty(s));
                for arm in d.children().filter(|c| c.kind() == NodeKind::Arm) {
                    if let Some(p) = arm.child(NodeKind::Pattern).and_then(Pattern::cast) {
                        self.bind_pattern(p, &ty, &mut typed);
                    }
                }
            }
            if d.kind() == NodeKind::Pattern && !typed.contains(&id(d)) {
                // A pattern no rule above reads: each of its words is a
                // local of unknown type.
                for p in preorder(d, |_| true) {
                    for w in p.words() {
                        self.bind(w.text, Ty::Unknown);
                    }
                }
            }
        }
    }

    /// A `let` or `for`: its pattern, bound to the type the
    /// checker gives the value (check.rs ▸ stmt).
    fn typed_binder(&mut self, s: Stmt<'a>, typed: &mut HashSet<NodeId>) {
        let origin = match s {
            Stmt::Let(l) => l.value().and_then(|e| self.origin(e.syntax())),
            Stmt::For(f) => f.iterable().and_then(|e| self.origin(e.syntax())),
            _ => None,
        };
        let (pattern, ty) = match s {
            Stmt::Let(l) => {
                let ty = match l.ty() {
                    Some(t) => self.program.symbols.resolve_type(t).unwrap_or(Ty::Unknown),
                    None => {
                        let v = l.value().map_or(Ty::Unknown, |e| self.ty(e.syntax()));
                        if l.else_block().is_some() {
                            unwrap(v)
                        } else {
                            v
                        }
                    }
                };
                // A constant bound to ROM data holds no reference, whatever
                // the checker records of its type.
                let rom = l.value().is_some_and(|e| self.in_rom(e.syntax()));
                if let (Some(p), true) = (l.pattern(), rom)
                    && let Some(name) = binder(p)
                {
                    typed.insert(id(p.0));
                    self.bind_rom(name, ty);
                    return;
                }
                (l.pattern(), ty)
            }
            Stmt::For(f) => {
                let ty = match f.iterable().map(|e| self.ty(e.syntax())) {
                    Some(Ty::Array(t, _) | Ty::Ring(t, _)) => *t,
                    _ => Ty::Unknown,
                };
                (f.pattern(), ty)
            }
            _ => return,
        };
        if let Some(p) = pattern
            && !self.bind_origin(p, &ty, origin, typed)
        {
            self.bind_pattern(p, &ty, typed);
        }
    }

    /// Binds pattern `p`'s single binder to an actor of parameter `origin`
    /// (scope.rs ▸ origins), when there is one and the pattern is a bare
    /// name; false otherwise, leaving the pattern to the other rules.
    fn bind_origin(
        &mut self,
        p: Pattern<'a>,
        ty: &Ty,
        origin: Option<&'a str>,
        typed: &mut HashSet<NodeId>,
    ) -> bool {
        let (Some(origin), Some(name)) = (origin, binder(p)) else {
            return false;
        };
        typed.insert(id(p.0));
        self.bind_from(name, ty.clone(), Some(origin));
        true
    }

    /// Binds the names of pattern `p`, matched against a value of type
    /// `ty`: a bare name takes `ty`, and a variant's sub-patterns take its
    /// payload's field types (patterns.rs). Every pattern node it reads is
    /// marked `typed`.
    fn bind_pattern(&mut self, p: Pattern<'a>, ty: &Ty, typed: &mut HashSet<NodeId>) {
        typed.insert(id(p.0));
        let (variant, subs) = match p.shape() {
            PatternShape::Path { path, subs: None } => {
                if let [name] = path.as_slice() {
                    self.bind(name.text, ty.clone());
                }
                return;
            }
            PatternShape::Path {
                path,
                subs: Some(subs),
            } => (path.last().map(|n| n.text), subs),
            PatternShape::Member {
                name,
                subs: Some(subs),
            } => (Some(name.text), subs),
            PatternShape::Tuple(subs) => (None, subs),
            PatternShape::Member { subs: None, .. }
            | PatternShape::Wildcard
            | PatternShape::Keyword(_)
            | PatternShape::Literal(_) => return,
        };
        let fields = variant.map(|v| self.payload(ty, v)).unwrap_or_default();
        for (i, s) in subs.into_iter().enumerate() {
            let t = fields.get(i).cloned().unwrap_or(Ty::Unknown);
            self.bind_pattern(s, &t, typed);
        }
    }

    /// The field types of variant `variant` of union type `ty`.
    fn payload(&self, ty: &Ty, variant: &str) -> Vec<Ty> {
        let Ty::Union(u) = unwrap(ty.clone()) else {
            return Vec::new();
        };
        self.program
            .symbols
            .unions
            .get(u.as_str())
            .and_then(|vs| vs.iter().find(|v| v.name == variant))
            .map(|v| v.fields.iter().map(|f| f.ty.clone()).collect())
            .unwrap_or_default()
    }
}

/// A pattern's single binder: `b` in `let b = …`.
fn binder(p: Pattern<'_>) -> Option<&str> {
    match p.shape() {
        PatternShape::Path { path, subs: None } => match path.as_slice() {
            [name] => Some(name.text),
            _ => None,
        },
        _ => None,
    }
}

/// The value type an optional narrows to.
fn unwrap(ty: Ty) -> Ty {
    match ty {
        Ty::Optional(inner) => *inner,
        t => t,
    }
}
