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
use ldh_syntax::ast::{Arg, ItemKind, Node};

use super::body::{Body, BodyKind};
use crate::arg_binding::param_for;
use crate::program::{CheckedProgram, NodeKey};
use crate::start_reach::{Defaults, Of};
use crate::symbols::FieldSig;

pub(crate) struct Starts<'a> {
    defaults: Defaults<'a>,
    /// The index among the bodies of the body of `defaults.list[0]`; the
    /// actors' field defaults follow those.
    base: usize,
    /// Each actor kind's file and fields, in declaration order.
    actors: HashMap<&'a str, (usize, Vec<KindField<'a>>)>,
    /// The actor kinds, in file and source order.
    order: Vec<&'a str>,
}

/// A field of an actor kind.
pub(crate) struct KindField<'a> {
    /// Its declaration, `k: Q = Q()`.
    pub node: Node<'a>,
    /// Its default's body index, if it is written with one.
    pub default: Option<usize>,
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
        let mut order = Vec::new();
        for (file, parse) in program.files.iter().enumerate() {
            for item in parse.file().items().filter(|i| i.kind == ItemKind::Actor) {
                let Some(name) = item.name().map(|n| n.text) else {
                    continue;
                };
                // A kind declared twice is D-DECLARED-TWICE: the first stands.
                if actors.contains_key(name) {
                    continue;
                }
                let fields = item
                    .fields()
                    .into_iter()
                    .map(|f| {
                        let default = f.default().map(|e| {
                            let field = f.name().map_or("", |n| n.text);
                            let label = format!("the default of {name}.{field}");
                            bodies.push(body(parse, file, e.syntax(), name, Some(name), label));
                            base + bodies.len() - 1
                        });
                        KindField { node: f.0, default }
                    })
                    .collect();
                actors.insert(name, (file, fields));
                order.push(name);
            }
        }
        let starts = Starts {
            defaults,
            base,
            actors,
            order,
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
        self.defaults
            .stated(program, file, n)
            .into_iter()
            .map(|i| self.base + i)
            .collect()
    }

    /// The defaults spawn `n` runs: each field of its kind it does not
    /// give, at its default, or with none at its type's defaults.
    fn spawned(&self, program: &CheckedProgram<'a>, n: Node<'a>) -> Vec<usize> {
        let Some(kind) = n.words().nth(1).map(|w| w.text) else {
            return Vec::new();
        };
        let (Some((_, fields)), Some(sig)) =
            (self.actors.get(kind), program.symbols.kinds.get(kind))
        else {
            return Vec::new();
        };
        let given = given(&sig.fields, &args_of(n));
        let mut out = Vec::new();
        for ((field, given), i) in fields.iter().zip(given).zip(0..) {
            match (given, field.default) {
                (true, _) => {}
                (false, Some(j)) => out.push(j),
                (false, None) => {
                    for j in self.implied(program, kind, i) {
                        if !out.contains(&j) {
                            out.push(j);
                        }
                    }
                }
            }
        }
        out
    }

    /// The actor kinds, in file and source order, each with its file and
    /// fields.
    pub fn kinds(&self) -> impl Iterator<Item = (&'a str, usize, &[KindField<'a>])> + '_ {
        self.order.iter().map(|&k| {
            let (file, fields) = &self.actors[k];
            (k, *file, fields.as_slice())
        })
    }

    /// The default bodies field `i` of actor kind `kind`, written with no
    /// default, starts at: its type's defaults, as if written `Q()`
    /// (start_reach.rs ▸ of_type), which a spawn that leaves it out runs.
    pub fn implied(&self, program: &CheckedProgram<'a>, kind: &str, i: usize) -> Vec<usize> {
        let Some(field) = program
            .symbols
            .kinds
            .get(kind)
            .and_then(|s| s.fields.get(i))
        else {
            return Vec::new();
        };
        self.of_type(program, &field.ty)
    }

    /// The default bodies a value of type `ty` starts at when written with
    /// no default (start_reach.rs ▸ of_type): a scene's field's, say.
    pub fn of_type(&self, program: &CheckedProgram<'a>, ty: &crate::ty::Ty) -> Vec<usize> {
        self.defaults
            .of_type(program, ty)
            .iter()
            .map(|d| self.base + d)
            .collect()
    }
}

/// The body of scene `scene`'s field default `expr`, in `file`: no body
/// runs it, since a scene's start does, so it is not among the pass's
/// bodies (default_trail.rs walks it alone).
pub(super) fn scene_default<'a>(
    parse: &'a Parse,
    file: usize,
    expr: Node<'a>,
    scene: &'a str,
    label: String,
) -> Body<'a> {
    Body {
        scene: Some(scene),
        ..body(parse, file, expr, scene, None, label)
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
