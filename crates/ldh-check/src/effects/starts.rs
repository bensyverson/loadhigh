//! The defaults a construction runs (03 ▸ Records; question 558 (b);
//! start_reach.rs): a record's or a payload variant's left-out fields, a
//! call's left-out parameters, and every field of a spawn's kind, given
//! or not (rulings ▸ Fifty-fifth round 3), each at its default or, with
//! none, at its type's defaults. Each default is a body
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

use std::collections::{HashMap, HashSet};

use ldh_syntax::NodeKind;
use ldh_syntax::Parse;
use ldh_syntax::ast::{ItemKind, Node};

use super::body::{Body, BodyKind};
use crate::program::{CheckedProgram, NodeKey};
use crate::start_reach::{Defaults, Of};

pub(crate) struct Starts<'a> {
    defaults: Defaults<'a>,
    /// The index among the bodies of the body of `defaults.list[0]`; the
    /// actors' field defaults follow those.
    base: usize,
    /// Each actor kind's file and fields, in declaration order.
    actors: HashMap<&'a str, (usize, Vec<KindField<'a>>)>,
    /// The actor kinds, in file and source order.
    order: Vec<&'a str>,
    /// The kinds a spawn naming each word can make, in file and source
    /// order: an actor kind itself, or every kind conforming to a protocol
    /// ([`Starts::spawnable`]).
    spawnable: HashMap<&'a str, Vec<&'a str>>,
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
        let spawnable = spawnable(program, &order);
        let starts = Starts {
            defaults,
            base,
            actors,
            order,
            spawnable,
        };
        (starts, bodies)
    }

    /// The default bodies construction or call `n`, in `file`, runs by
    /// leaving fields or parameters out (start_reach.rs ▸ left_out); a
    /// spawn's, every field of its kind ([`Starts::spawned`]). Empty for
    /// any other node.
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

    /// The defaults spawn `n` runs: every field of its kind, at its
    /// default, or with none at its type's defaults. A spawn runs them all,
    /// the ones its arguments give included, before it sets the arguments
    /// (rulings ▸ Fifty-fifth round 3; ldh-interp lifecycle.rs ▸
    /// start_fields), unlike a record's construction, which runs only the
    /// defaults it leaves out (review rv186 F6).
    /// A protocol spawn (`spawn Has(k: 1) in p`) makes the kind of the pool
    /// passed, any conforming kind, so it runs every conformer's (review
    /// rv189 F1; ldh-interp lifecycle.rs ▸ spawn_in).
    fn spawned(&self, program: &CheckedProgram<'a>, n: Node<'a>) -> Vec<usize> {
        let Some(word) = n.words().nth(1).map(|w| w.text) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for &kind in self.spawnable(word) {
            let Some((_, fields)) = self.actors.get(kind) else {
                continue;
            };
            for (field, i) in fields.iter().zip(0..) {
                match field.default {
                    Some(j) => {
                        if seen.insert(j) {
                            out.push(j);
                        }
                    }
                    None => {
                        for j in self.implied(program, kind, i) {
                            if seen.insert(j) {
                                out.push(j);
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// The actor kinds a spawn naming `word` can make, in file and source
    /// order: the kind `word` names, or every kind that conforms to the
    /// protocol it names (the root `Actor` included); none for any other
    /// word.
    pub fn spawnable(&self, word: &str) -> &[&'a str] {
        self.spawnable.get(word).map_or(&[], Vec::as_slice)
    }

    /// The body keys of the parameters' defaults: an argument of every
    /// call that leaves one out, where a proc is refused even as the whole
    /// default (decl_calls.rs).
    pub fn param_defaults(&self) -> HashSet<NodeKey> {
        self.defaults
            .list
            .iter()
            .filter(|d| matches!(d.of, Of::Param { .. }))
            .map(|d| NodeKey::of(d.file, d.expr))
            .collect()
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

/// The kinds a spawn naming each word can make: each of the kinds
/// `order` lists, itself, and each protocol it conforms to, every kind
/// (symbols.rs ▸ KindSig::conforms_to).
fn spawnable<'a>(
    program: &CheckedProgram<'a>,
    order: &[&'a str],
) -> HashMap<&'a str, Vec<&'a str>> {
    let mut out: HashMap<&'a str, Vec<&'a str>> = HashMap::new();
    for &kind in order {
        out.entry(kind).or_default().push(kind);
        let conforms = program
            .symbols
            .kinds
            .get(kind)
            .map(|k| k.conforms.as_slice());
        for &p in conforms.unwrap_or_default() {
            if p != kind {
                out.entry(p).or_default().push(kind);
            }
        }
    }
    // Every kind conforms to the root protocol, which none lists, unless a
    // kind of that name stands for it.
    if !out.contains_key("Actor") {
        out.insert("Actor", order.to_vec());
    }
    out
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

/// The body of expression `expr` of declaration `name`, in `file`, which
/// no body holds and no scene owns: a map legend spawn's argument
/// (off_trail.rs walks it alone).
pub(super) fn alone<'a>(
    parse: &'a Parse,
    file: usize,
    expr: Node<'a>,
    name: &'a str,
    label: String,
) -> Body<'a> {
    body(parse, file, expr, name, None, label)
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
        params: Vec::new(),
    }
}
