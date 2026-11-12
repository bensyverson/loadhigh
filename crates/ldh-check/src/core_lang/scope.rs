//! The scope rules the desugarer and the resolver share: one stack of
//! scopes, and the order in which a bare name finds what it names (design
//! part 12 ▸ The typed AST, guarantee 3). The desugarer asks only whether
//! something nearer hides a declaration, since argument ordering and
//! constant inlining depend on that; the resolver asks everything. One
//! module, so the two cannot disagree on a rule; resolve/drift.rs checks
//! that they agree on constant inlining, argument order and `clamp`.

use std::collections::HashMap;

use ldh_syntax::ast::{Name, Node};

use crate::builtins;
use crate::symbols::Symbols;

/// Whose fields a bare name may mean.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum OwnerCtx<'a> {
    None,
    Actor(&'a str),
    /// A scene, or a test run in one (`test t in S`).
    Scene(&'a str),
}

/// The local names in scope, innermost last, each scope indexed by name to
/// its latest binding, so a lookup or a twice-bound test costs one hash per
/// scope, never a scan (tests/it/review_probes3.rs).
pub(crate) struct Scopes<'a, T> {
    scopes: Vec<Vec<(&'a str, T)>>,
    names: Vec<HashMap<&'a str, usize>>,
}

impl<T> Default for Scopes<'_, T> {
    fn default() -> Self {
        Scopes {
            scopes: Vec::new(),
            names: Vec::new(),
        }
    }
}

impl<'a, T> Scopes<'a, T> {
    pub fn push(&mut self) {
        self.scopes.push(Vec::new());
        self.names.push(HashMap::new());
    }

    pub fn pop(&mut self) {
        self.scopes.pop();
        self.names.pop();
    }

    pub fn clear(&mut self) {
        self.scopes.clear();
        self.names.clear();
    }

    /// Binds `name` in the innermost scope. `_` is bound too, as today's
    /// checker binds it: it is a candidate of D-UNKNOWN-NAME's nearest
    /// names, and a lookup of `_` finds it.
    pub fn bind(&mut self, name: &'a str, value: T) {
        if let (Some(scope), Some(names)) = (self.scopes.last_mut(), self.names.last_mut()) {
            names.insert(name, scope.len());
            scope.push((name, value));
        }
    }

    /// The latest binding of `name` in any scope.
    pub fn get(&self, name: &str) -> Option<&T> {
        self.scopes
            .iter()
            .zip(&self.names)
            .rev()
            .find_map(|(scope, names)| names.get(name).map(|&i| &scope[i].1))
    }

    /// Whether the innermost scope binds `name`.
    pub fn in_innermost(&self, name: &str) -> bool {
        self.names.last().is_some_and(|n| n.contains_key(name))
    }

    /// Every name bound in any scope.
    pub fn names(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.scopes.iter().flatten().map(|(n, _)| *n)
    }
}

/// Whether `name` is a field of `owner`, named bare in its bodies.
pub(crate) fn owner_has_field(syms: &Symbols<'_>, owner: OwnerCtx<'_>, name: &str) -> bool {
    let fields = match owner {
        OwnerCtx::Actor(k) => syms.kinds.get(k).map(|s| &s.fields),
        OwnerCtx::Scene(s) => syms.scenes.get(s),
        OwnerCtx::None => None,
    };
    fields.is_some_and(|fs| fs.iter().any(|f| f.name == name))
}

/// Whether bare `name` is a local or a field of the enclosing owner, which
/// hide a top-level declaration or a built-in callable of that name (as
/// args.rs ▸ params_of asks before it reads a callee's parameters).
pub(crate) fn hides_declaration<T>(
    scopes: &Scopes<'_, T>,
    syms: &Symbols<'_>,
    owner: OwnerCtx<'_>,
    name: &str,
) -> bool {
    scopes.get(name).is_some() || owner_has_field(syms, owner, name)
}

/// Whether bare `name`, read as a value, means something nearer than a
/// top-level declaration: a local, a field of the owner, or, in an actor,
/// `self` or a root `Actor` field (expr.rs ▸ name_value asks
/// own_actor_field before def_name; review rv43 M1). As the base of a
/// field read only `self` joins [`hides_declaration`]'s two
/// (members.rs ▸ field), so `flip.x` reads a constant `flip`.
pub(crate) fn hides_value<T>(
    scopes: &Scopes<'_, T>,
    syms: &Symbols<'_>,
    owner: OwnerCtx<'_>,
    name: &str,
    field_base: bool,
) -> bool {
    hides_declaration(scopes, syms, owner, name)
        || (matches!(owner, OwnerCtx::Actor(_))
            && (name == "self" || (!field_base && builtins::actor_field(name).is_some())))
}

/// The names a handler's trigger binds, as items.rs ▸ handler binds them:
/// `on hit K as p` binds `p`; `on Event(a, b)` binds each payload name.
pub(crate) fn trigger_binders<'a>(trigger: Node<'a>) -> Vec<Name<'a>> {
    let words: Vec<Name<'a>> = trigger.words().collect();
    if let Some(i) = words.iter().position(|w| w.text == "as")
        && i > 0
        && let Some(binder) = words.get(i + 1)
    {
        return vec![*binder];
    }
    if words.first().is_some_and(|w| w.text == "on")
        && trigger.has_token(ldh_syntax::TokenKind::LParen)
    {
        return words.into_iter().skip(2).collect();
    }
    Vec::new()
}

/// Whether a declaration named `name` would hide a built-in: a global one
/// anywhere, an actor's own only inside an actor (check.rs ▸ guards).
pub(crate) fn guards(owner: OwnerCtx<'_>, name: &str) -> bool {
    builtins::GLOBAL_GUARDED.contains(&name)
        || (matches!(owner, OwnerCtx::Actor(_)) && builtins::OWNER_GUARDED.contains(&name))
}
