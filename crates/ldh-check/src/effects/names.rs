//! What the names local.rs's walk meets mean for effects: a callee's kind,
//! and what a `kill` kills. Where a read or a written place lands is
//! storage.rs's.

use ldh_syntax::ast::Node;

use super::body::Body;
use super::calls::Callee;
use super::local::Killed;
use crate::builtins;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
use crate::ty::Ty;

fn resolution<'p>(
    program: &'p CheckedProgram<'_>,
    file: usize,
    n: Node<'_>,
) -> Option<&'p Resolution> {
    program.resolutions.get(&NodeKey::of(file, n))
}

/// What `kill` statement `n` in `body` kills, when the checker knows.
pub(crate) fn killed(program: &CheckedProgram<'_>, body: &Body<'_>, n: Node<'_>) -> Option<Killed> {
    match n.children().next() {
        None => body.actor.map(|a| Killed::Kind(a.to_owned())),
        Some(target) => {
            let key = NodeKey::of(body.file, target);
            match program.expr_types.get(&key) {
                Some(Ty::Kind(k)) => Some(Killed::Kind(k.clone())),
                Some(Ty::Optional(inner)) => match &**inner {
                    Ty::Kind(k) => Some(Killed::Kind(k.clone())),
                    Ty::Protocol(p) => Some(Killed::Protocol(p.clone())),
                    _ => None,
                },
                Some(Ty::Protocol(p)) => Some(Killed::Protocol(p.clone())),
                _ => None,
            }
        }
    }
}

/// What a callee named `name` at `at` is.
pub(crate) fn callee_of(
    program: &CheckedProgram<'_>,
    file: usize,
    at: Node<'_>,
    name: &str,
) -> Callee {
    match resolution(program, file, at) {
        Some(Resolution::Item(def)) if def.is_callable() => Callee::User(*def),
        Some(Resolution::Local | Resolution::Param | Resolution::OwnerField) => Callee::Unknown,
        _ if builtins::CALLABLES.contains(&name) => Callee::Builtin,
        _ => match program.symbols.def(name) {
            // A record constructor or a union variant: no effect.
            Some(Def::Record) => Callee::Builtin,
            Some(def) if def.is_callable() => Callee::User(def),
            _ if !program.symbols.payload_variants(name).is_empty() => Callee::Builtin,
            _ => Callee::Unknown,
        },
    }
}
