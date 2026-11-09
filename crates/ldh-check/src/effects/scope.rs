//! What the names of one body hold, for storage.rs: each parameter's type
//! and whether it is `inout`, and each local's type.
//!
//! The checker types each local in its scope but does not record it, so
//! this reads the binders again, flow-insensitively: a local name has a
//! type only when every binding of that name in the body has the same
//! known type, and is Unknown otherwise. Shadowing can then never give a
//! name a wrong type, only none, and an Unknown type is read on the safe
//! side (storage.rs). The binders are the ones the checker binds: `let`,
//! `var`, `for`, `if let` and `match` patterns, an `on hit K as b` binder
//! and an event's parameters.

use std::collections::{HashMap, HashSet};

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Node, Pattern, PatternShape, Stmt};

use super::body::{Body, BodyKind};
use super::walk::{NodeId, id, preorder};
use crate::program::{CheckedProgram, NodeKey};
use crate::symbols::Def;
use crate::ty::Ty;

/// The names a body's places and template holes start from.
pub(crate) struct Scope<'p, 'a> {
    pub program: &'p CheckedProgram<'a>,
    pub file: usize,
    /// The actor whose bare fields and `self` the body names.
    pub actor: Option<&'a str>,
    /// The scene whose bare fields the body names.
    pub scene: Option<&'a str>,
    /// Each parameter's type and whether it is `inout`.
    params: HashMap<&'a str, (Ty, bool)>,
    /// Each local's type, None where its bindings disagree or are unknown.
    locals: HashMap<&'a str, Option<Ty>>,
}

impl<'p, 'a> Scope<'p, 'a> {
    /// The scope of `body`.
    pub fn of_body(program: &'p CheckedProgram<'a>, body: &Body<'a>) -> Self {
        let mut s = Scope::bare(program, body.file, body.actor, body.scene);
        if matches!(body.kind, BodyKind::Fn | BodyKind::Proc | BodyKind::Task)
            && let Some(sig) = program.symbols.callable(body.name)
        {
            for p in &sig.params {
                s.params.insert(p.name, (p.ty.clone(), p.marked));
            }
        }
        if let Some((binder, kind)) = body.hit {
            let ty = match program.symbols.def(kind) {
                Some(Def::Kind) => Ty::Kind(kind.to_owned()),
                Some(Def::Protocol) => Ty::Protocol(kind.to_owned()),
                _ => Ty::Unknown,
            };
            s.bind(binder, ty);
        }
        for p in &body.event_params {
            s.bind(p, Ty::Unknown);
        }
        for st in &body.stmts {
            s.binders(st.syntax());
        }
        s
    }

    /// A scope with no parameters or locals: an owner's field defaults.
    pub fn bare(
        program: &'p CheckedProgram<'a>,
        file: usize,
        actor: Option<&'a str>,
        scene: Option<&'a str>,
    ) -> Self {
        Scope {
            program,
            file,
            actor,
            scene,
            params: HashMap::new(),
            locals: HashMap::new(),
        }
    }

    /// Parameter `name`'s type and whether it is `inout`.
    pub fn param(&self, name: &str) -> Option<&(Ty, bool)> {
        self.params.get(name)
    }

    /// Local `name`'s type: Unknown unless every binding agrees.
    pub fn local(&self, name: &str) -> Ty {
        self.locals
            .get(name)
            .cloned()
            .flatten()
            .unwrap_or(Ty::Unknown)
    }

    /// Whether `name` is bound as a local or a parameter anywhere in the
    /// body.
    pub fn is_local(&self, name: &str) -> bool {
        self.locals.contains_key(name) || self.params.contains_key(name)
    }

    /// The type the checker gave expression node `n`, Unknown if none.
    pub fn ty(&self, n: Node<'_>) -> Ty {
        self.program
            .expr_types
            .get(&NodeKey::of(self.file, n))
            .cloned()
            .unwrap_or(Ty::Unknown)
    }

    fn bind(&mut self, name: &'a str, ty: Ty) {
        let ty = ty.is_known().then_some(ty);
        self.locals
            .entry(name)
            .and_modify(|t| {
                if *t != ty {
                    *t = None;
                }
            })
            .or_insert(ty);
    }

    /// Records every binding under statement `n`, from one walk.
    fn binders(&mut self, n: Node<'a>) {
        let mut typed: HashSet<NodeId> = HashSet::new();
        for d in preorder(n, |_| true) {
            if let Some(s) = Stmt::cast(d) {
                self.typed_binder(s, &mut typed);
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
            if d.kind() == NodeKind::Pattern && !typed.contains(&id(d)) {
                // Any other pattern binds names whose types this does not
                // read: each of its words is a local of unknown type.
                for p in preorder(d, |_| true) {
                    for w in p.words() {
                        self.bind(w.text, Ty::Unknown);
                    }
                }
            }
        }
    }

    /// A `let`, `for` or `if let` with a single binder: its type, as the
    /// checker gives it (check.rs ▸ stmt).
    fn typed_binder(&mut self, s: Stmt<'a>, typed: &mut HashSet<NodeId>) {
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
                (l.pattern(), ty)
            }
            Stmt::For(f) => {
                let ty = match f.iterable().map(|e| self.ty(e.syntax())) {
                    Some(Ty::Array(t, _) | Ty::Ring(t, _)) => *t,
                    _ => Ty::Unknown,
                };
                (f.pattern(), ty)
            }
            Stmt::IfLet(i) => {
                let v = i.value().map_or(Ty::Unknown, |e| self.ty(e.syntax()));
                (i.pattern(), unwrap(v))
            }
            _ => return,
        };
        let Some(p) = pattern else { return };
        if let Some(name) = binder(p) {
            typed.insert(id(p.0));
            self.bind(name, ty);
        }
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
