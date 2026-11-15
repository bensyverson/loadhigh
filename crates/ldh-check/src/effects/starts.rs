//! The defaults a construction runs (03 ▸ Records; question 558 (b);
//! start_reach.rs): a record's or a payload variant's left-out fields, a
//! call's left-out parameters, and a spawn's left-out fields, each at its
//! default or, with none, at its type's defaults. Each default is a body
//! of its own ([`BodyKind::Default`]), walked once like any body, and a
//! construction records a call of each default it leaves out
//! ([`Callee::Default`]), so the building body's facts, and its callers',
//! close over the defaults' effects as over a callee's (closure.rs), and
//! every rule that reads a body's calls or facts sees them (leaf
//! `Tm5MuV`). Before, `fn mk() -> Q { return Q() }` checked pure though
//! `Q`'s default called a proc.
//!
//! A default's own calls are judged where it is declared (decl_calls.rs,
//! default_cycles.rs, and by_value.rs over its body, once, mod.rs), not in
//! each body that runs it, so the callable rules pass a default's body
//! over (callables.rs), and a default no body runs is not closed
//! (closure.rs ▸ run_defaults).
//!
//! [`Callee::Default`]: super::calls::Callee::Default

use std::collections::HashMap;

use ldh_syntax::NodeKind;
use ldh_syntax::Parse;
use ldh_syntax::ast::{Arg, ItemKind, Node, Place};

use super::body::{Body, BodyKind};
use crate::arg_binding::param_for;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::start_reach::{Defaults, Of};
use crate::symbols::{Def, FieldSig};

pub(crate) struct Starts<'a> {
    defaults: Defaults<'a>,
    /// The index among the bodies of the body of `defaults.list[0]`; the
    /// actors' field defaults follow those.
    base: usize,
    /// Each actor kind's fields, in declaration order: its default's body
    /// index, if it has one.
    actors: HashMap<&'a str, Vec<Option<usize>>>,
}

impl<'a> Starts<'a> {
    /// The program's defaults, and a body for each, numbered from `base`.
    pub fn collect(program: &CheckedProgram<'a>, base: usize) -> (Self, Vec<Body<'a>>) {
        let defaults = Defaults::collect(program);
        let mut bodies: Vec<Body<'a>> = defaults
            .list
            .iter()
            .map(|d| {
                let name = match d.of {
                    Of::Record { record, .. } => record,
                    Of::Payload { union, .. } => union,
                    Of::Param { callable, .. } => callable,
                };
                body(
                    &program.files[d.file],
                    d.file,
                    d.expr,
                    name,
                    None,
                    d.describe(),
                )
            })
            .collect();
        let mut actors = HashMap::new();
        for (file, parse) in program.files.iter().enumerate() {
            for item in parse.file().items().filter(|i| i.kind == ItemKind::Actor) {
                let Some(name) = item.name().map(|n| n.text) else {
                    continue;
                };
                // A kind declared twice is D-DECLARED-TWICE: the first stands.
                if actors.contains_key(name) {
                    continue;
                }
                let slots = item
                    .fields()
                    .into_iter()
                    .map(|f| {
                        let expr = f.default()?.syntax();
                        let field = f.name().map_or("", |n| n.text);
                        let label = format!("the default of {name}.{field}");
                        bodies.push(body(parse, file, expr, name, Some(name), label));
                        Some(base + bodies.len() - 1)
                    })
                    .collect();
                actors.insert(name, slots);
            }
        }
        let starts = Starts {
            defaults,
            base,
            actors,
        };
        (starts, bodies)
    }

    /// The default bodies construction or call `n`, in `file`, runs by
    /// leaving fields or parameters out (start_reach.rs ▸ left_out); a
    /// spawn's, by the kind's fields it leaves out. Empty for any other
    /// node.
    pub fn left_out(&self, program: &CheckedProgram<'a>, file: usize, n: Node<'a>) -> Vec<usize> {
        match n.kind() {
            NodeKind::SpawnStmt | NodeKind::SpawnExpr => self.spawned(program, n),
            NodeKind::CallStmt | NodeKind::WaitExpr => self.stated(program, file, n),
            NodeKind::CallExpr | NodeKind::ImplicitMember | NodeKind::FieldExpr => self
                .defaults
                .left_out(program, file, n)
                .into_iter()
                .map(|i| self.base + i)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The parameter defaults call statement or wait form `n` leaves out,
    /// when it calls a callable the program declares by its bare name:
    /// the callee is a place there, resolved at the place.
    fn stated(&self, program: &CheckedProgram<'a>, file: usize, n: Node<'a>) -> Vec<usize> {
        let Some(place) = n.child(NodeKind::Place) else {
            return Vec::new();
        };
        let p = Place(place);
        let (Some(base), true) = (p.base(), p.segments().is_empty()) else {
            return Vec::new();
        };
        if !matches!(
            program.resolutions.get(&NodeKey::of(file, place)),
            Some(Resolution::Item(Def::Fn | Def::Proc | Def::Task))
        ) {
            return Vec::new();
        }
        let (Some(slots), Some(sig)) = (
            self.defaults.params(base.text),
            program.symbols.callable(base.text),
        ) else {
            return Vec::new();
        };
        let given = given(&sig.params, &args_of(n));
        slots
            .iter()
            .zip(given)
            .filter(|(_, given)| !given)
            .filter_map(|(slot, _)| slot.map(|i| self.base + i))
            .collect()
    }

    /// The defaults spawn `n` runs: each field of its kind it does not
    /// give, at its default, or with none at its type's defaults.
    fn spawned(&self, program: &CheckedProgram<'a>, n: Node<'a>) -> Vec<usize> {
        let Some(kind) = n.words().nth(1).map(|w| w.text) else {
            return Vec::new();
        };
        let (Some(slots), Some(sig)) = (self.actors.get(kind), program.symbols.kinds.get(kind))
        else {
            return Vec::new();
        };
        let given = given(&sig.fields, &args_of(n));
        let mut out = Vec::new();
        for ((slot, field), given) in slots.iter().zip(&sig.fields).zip(given) {
            match (given, slot) {
                (true, _) => {}
                (false, Some(j)) => out.push(*j),
                (false, None) => {
                    for i in self.defaults.of_type(program, &field.ty).iter() {
                        let j = self.base + i;
                        if !out.contains(&j) {
                            out.push(j);
                        }
                    }
                }
            }
        }
        out
    }
}

/// Whether `args` give each of `sigs`, the fields or parameters bound.
fn given(sigs: &[FieldSig<'_>], args: &[Arg<'_>]) -> Vec<bool> {
    let mut given = vec![false; sigs.len()];
    for i in 0..args.len() {
        if let Some((p, _)) = param_for(sigs, args, i) {
            given[p] = true;
        }
    }
    given
}

/// The arguments of call, wait form or spawn `n`.
fn args_of(n: Node<'_>) -> Vec<Arg<'_>> {
    n.child(NodeKind::Args)
        .into_iter()
        .flat_map(|a| a.children().filter_map(Arg::cast))
        .collect()
}

/// The body of default `expr`, of declaration `name`, in `file`.
fn body<'a>(
    parse: &'a Parse,
    file: usize,
    expr: Node<'a>,
    name: &'a str,
    actor: Option<&'a str>,
    label: String,
) -> Body<'a> {
    let (start, end) = expr.range();
    Body {
        file,
        parse,
        key: NodeKey::of(file, expr),
        kind: BodyKind::Default,
        label,
        name,
        actor,
        scene: None,
        timed_trigger: false,
        hit: None,
        event_params: Vec::new(),
        event: None,
        stmts: Vec::new(),
        // Walked as an expression no statement holds, as a handler's
        // condition is (local.rs).
        conds: vec![expr],
        head: (start, end),
        returns: false,
    }
}
