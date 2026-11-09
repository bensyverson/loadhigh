//! What the names local.rs's walk meets mean for effects: a written
//! place's target, a callee's kind, and what a `kill` kills.

use ldh_syntax::ast::{Node, Place, PlaceSeg};

use super::body::Body;
use super::calls::Callee;
use super::facts::{Device, Target};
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

/// What a written place names beyond the body's locals.
pub(crate) fn place_target(
    program: &CheckedProgram<'_>,
    file: usize,
    p: Place<'_>,
) -> Option<Target> {
    let base = p.base()?.text;
    let first = p.segments().into_iter().find_map(|s| match s {
        PlaceSeg::Field(f) => Some(f.text.to_owned()),
        PlaceSeg::Index(_) => None,
    });
    Some(match resolution(program, file, p.0)? {
        Resolution::Local => return None,
        Resolution::Param => Target::Param(base.to_owned()),
        Resolution::OwnerField | Resolution::ActorField => Target::OwnField(base.to_owned()),
        Resolution::Item(Def::Var) => Target::Global(base.to_owned()),
        Resolution::Item(Def::Scene | Def::Kind) => Target::Field {
            owner: base.to_owned(),
            field: first?,
        },
        Resolution::Builtin if base == "self" => Target::OwnField(first?),
        Resolution::Builtin if base == "camera" => Target::Device(Device::Camera),
        _ => return None,
    })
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
