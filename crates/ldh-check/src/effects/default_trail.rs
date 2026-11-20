//! D-DEFAULT-NEEDS-TRAIL (rulings ▸ Hundred-sixteenth round 3, question
//! 952 (a); Hundred-seventeenth round 1 and 2): an actor's field defaults
//! run at the spawn that makes it and a scene's at the scene's start (04 ▸
//! 3 ▸ Spawn at the statement), and a spawn's arguments inside the spawn,
//! after the new actor's defaults: all outside every trail, the spawner's
//! included, so none may reach a `goto`, which stops a trail, a `cut` or
//! an `await`, which wait in one, or a `suspend`, which issues as one.
//! The interpreter stopped the run there (ldh-interp error.rs ▸
//! outside_trail; control.rs ▸ suspend_stmt for a default's `suspend`) and
//! the lowering refuses a default's by name (ldh-lower field_defaults.rs);
//! both guards stay, unreachable from a checked program.
//!
//! The roots and the ways a default runs code are D-DEFAULT-SPAWNS-OWN-KIND's
//! (default_spawns.rs): each kind's field, at its written default or, with
//! none, at its type's defaults, and through any depth a proc call, a
//! record's, payload's or parameter's left-out default, and another kind's
//! spawn, which runs every default of that kind, given or not (rulings ▸
//! Fifty-fifth round 3); and here each scene's field too. No body runs a
//! scene's defaults (its start does), so they are not among the pass's
//! bodies: each written one is walked here alone. Every other expression
//! the runtime evaluates outside every trail is a root too (off_trail.rs):
//! a spawn's arguments, a handler's condition, a `wait until` condition,
//! a scene's map index and a legend spawn's argument (review rv189 F4).
//! In a body, each default a construction or call in one leaves out
//! counts, at any depth; a callable called there does not: a proc is
//! D-PROC-IN-EXPRESSION, whose fix lets it on the line before, on the
//! trail, as this code's remedy does, and a `fn` reaches no such statement
//! (D-FN-IMPURE). A record's default constructed in any other statement
//! runs on that statement's trail, where a `goto` stops the trail as any
//! call in an expression does (question 352), so it is no root. A std member's body is not the
//! program's, and it cannot name the program's scenes.
//!
//! A default holds no statement, so the report stands at the call or
//! construction in the default that leads to one, or at the field for a
//! default it is written without, naming the statement and the callable
//! that holds it, the first found breadth first; a spawn's argument's, at
//! the first construction or call in its arguments whose left-out default
//! leads to one, once per spawn, with 08's second wording; any other such
//! expression's likewise, once per expression, with 08's third. A `cut` or an
//! `await` in a proc is D-PROC-WAITS there too.
//!
//! Linear in the bodies and calls: which bodies lead to such a statement
//! is one walk back along the calls from the bodies that hold one, and
//! each call finds the expression that holds it by a binary search.

use std::collections::{HashSet, VecDeque};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, ItemKind, Node};

use super::body::Body;
use super::callables::{Context, head};
use super::calls::Callee;
use super::default_spawns::{Root, field_roots, reached_from, written_as};
use super::env::Env;
use super::local::{Local, local};
use super::off_trail::{What, detached, sites};
use super::starts::scene_default;
use super::walk::preorder;
use crate::arg_binding::param_for;
use crate::program::CheckedProgram;

/// What a field's start runs.
enum Start<'a> {
    /// A kind's written default, by its index among the pass's bodies.
    Body(usize),
    /// A scene's written default, walked alone.
    Alone(Box<(Body<'a>, Local<'a>)>),
    /// With no default, the bodies of its type's defaults, and the
    /// construction it stands for (`Q()`).
    Implied(Vec<usize>, String),
}

/// An actor's or scene's field whose start runs a default.
struct Field<'a> {
    /// The kind or scene.
    owner: &'a str,
    file: usize,
    /// The field's declaration.
    node: Node<'a>,
    start: Start<'a>,
}

/// Every D-DEFAULT-NEEDS-TRAIL of the program.
pub(super) fn check(
    ctx: &Context<'_, '_>,
    env: &Env<'_>,
    program: &CheckedProgram<'_>,
) -> Vec<Diagnostic> {
    let fields = fields(env, program);
    let sites = sites(ctx);
    let detached = detached(env, program);
    if fields.is_empty() && sites.is_empty() && detached.is_empty() {
        return Vec::new();
    }
    let edges: Vec<Vec<usize>> = ctx
        .locals
        .iter()
        .map(|l| entries(ctx, l).map(|(_, j)| j).collect())
        .collect();
    let from: Vec<usize> = fields
        .iter()
        .flat_map(|f| match &f.start {
            Start::Body(j) => edges[*j].clone(),
            Start::Alone(b) => entries(ctx, &b.1).map(|(_, j)| j).collect(),
            Start::Implied(js, _) => js.clone(),
        })
        .chain(sites.iter().flat_map(|s| s.calls.iter().map(|&(_, j)| j)))
        .chain(
            detached
                .iter()
                .flat_map(|d| entries(ctx, &d.local).map(|(_, j)| j)),
        )
        .collect();
    let reached = reached_from(&from, &edges);
    let own: Vec<Option<Node<'_>>> = ctx
        .bodies
        .iter()
        .zip(&reached)
        .map(|(b, &r)| if r { needs_trail(b) } else { None })
        .collect();
    let leads = leads(&edges, &reached, &own);

    let mut out = Vec::new();
    for f in &fields {
        // The body the report follows down to the statement, the call that
        // leads there, and where the report stands: a written default's
        // call, or the field itself.
        let found = match &f.start {
            Start::Body(j) => written(ctx, &ctx.locals[*j], &leads),
            Start::Alone(b) => written(ctx, &b.1, &leads),
            Start::Implied(js, call) => js
                .iter()
                .find(|&&i| leads[i])
                .map(|&i| (i, call.clone(), f.node)),
        };
        let Some((callee, call, at)) = found else {
            continue;
        };
        let Some((holder, stmt)) = holder(&edges, &own, &leads, callee) else {
            continue;
        };
        let h = &ctx.bodies[holder];
        let line = h.line(stmt.range().0).to_string();
        let name = f.node.words().next().map_or("", |w| w.text);
        let field = format!("{}.{name}", f.owner);
        let shown = shown(stmt);
        let args = [
            ("field", field.as_str()),
            ("call", call.as_str()),
            ("stmt", shown.as_str()),
            ("line", line.as_str()),
            ("proc", h.label.as_str()),
            ("owner", f.owner),
        ];
        let (start, end) = at.range();
        out.push(
            Diagnostic::from_catalog(
                Code::DefaultNeedsTrail,
                program.files[f.file].span(start, end),
                &args,
            )
            .expect("08's template, filled with its holes")
            .with_item(format!("the default of {field}")),
        );
    }
    let trail = Trail {
        edges: &edges,
        own: &own,
        leads: &leads,
    };
    for d in &detached {
        if let Some((callee, _, at)) = written(ctx, &d.local, &leads) {
            out.extend(at_place(ctx, &d.body, d.place, at, callee, &trail));
        }
    }
    for s in &sites {
        let Some(&(call, callee)) = s.calls.iter().find(|&&(_, j)| leads[j]) else {
            continue;
        };
        let body = &ctx.bodies[s.body];
        out.extend(match s.what {
            What::Spawn(spawn) => argument(ctx, program, body, spawn, call, callee, &trail),
            What::Place(place) => at_place(ctx, body, place, call, callee, &trail),
        });
    }
    out
}

/// What the reports follow down to a statement that needs a trail: the
/// bodies' calls, each body's own such statement, and which bodies lead
/// to one.
struct Trail<'t, 'a> {
    edges: &'t [Vec<usize>],
    own: &'t [Option<Node<'a>>],
    leads: &'t [bool],
}

/// The report of `call` in body `body`, the first construction or call in
/// the expression `place` names whose code leads to such a statement
/// through `callee`'s body: 08's third wording.
fn at_place(
    ctx: &Context<'_, '_>,
    body: &Body<'_>,
    place: &str,
    call: Node<'_>,
    callee: usize,
    t: &Trail<'_, '_>,
) -> Option<Diagnostic> {
    let (holder, stmt) = holder(t.edges, t.own, t.leads, callee)?;
    let h = &ctx.bodies[holder];
    let line = h.line(stmt.range().0).to_string();
    let shown = shown(stmt);
    let text = head(call.text());
    let args = [
        ("call", text.as_str()),
        ("place", place),
        ("stmt", shown.as_str()),
        ("line", line.as_str()),
        ("proc", h.label.as_str()),
        // The row's remedy names a field and an owner; this wording's
        // replaces it.
        ("field", text.as_str()),
        ("owner", body.name),
    ];
    Some(
        body.at_alternative(Code::DefaultNeedsTrail, 1, call, &args)
            .with_remedy(format!(
            "compute {text} in a script, where it runs on the trail, keep it in a var, and name the var here"
        )),
    )
}

/// The report of `spawn`, in body `body`, whose argument holds `call`,
/// the first construction or call in its arguments whose left-out default
/// leads to such a statement through `callee`'s body, naming the argument
/// that holds it.
fn argument(
    ctx: &Context<'_, '_>,
    program: &CheckedProgram<'_>,
    body: &Body<'_>,
    spawn: Node<'_>,
    call: Node<'_>,
    callee: usize,
    t: &Trail<'_, '_>,
) -> Option<Diagnostic> {
    let (holder, stmt) = holder(t.edges, t.own, t.leads, callee)?;
    let h = &ctx.bodies[holder];
    let line = h.line(stmt.range().0).to_string();
    let shown = shown(stmt);
    let kind = spawn.words().nth(1).map_or("", |w| w.text);
    let (field, value) = argument_of(program, spawn, kind, call);
    let text = head(call.text());
    let args = [
        ("call", text.as_str()),
        ("field", field.as_str()),
        ("kind", kind),
        ("stmt", shown.as_str()),
        ("line", line.as_str()),
        ("proc", h.label.as_str()),
        // The row's remedy names the owner; this wording's replaces it.
        ("owner", kind),
    ];
    Some(
        body.at_also(Code::DefaultNeedsTrail, call, &args)
            .with_remedy(format!(
                "write let v = {value} on the line before, where it runs on the trail, and pass {field}: v"
            )),
    )
}

/// The field of `kind`, an actor kind or a protocol (review rv189 F2),
/// that the argument of `spawn` holding `call` gives, and that argument's
/// value, written on one line.
fn argument_of(
    program: &CheckedProgram<'_>,
    spawn: Node<'_>,
    kind: &str,
    call: Node<'_>,
) -> (String, String) {
    let args: Vec<Arg<'_>> = spawn
        .child(NodeKind::Args)
        .into_iter()
        .flat_map(|a| a.children().filter_map(Arg::cast))
        .collect();
    let (s, e) = call.range();
    let Some(i) = args.iter().position(|a| {
        let (from, to) = a.0.range();
        from <= s && e <= to
    }) else {
        return (String::new(), head(call.text()));
    };
    let a = &args[i];
    let field = match a.label() {
        Some(l) => l.text.to_owned(),
        None => program
            .symbols
            .kinds
            .get(kind)
            .map(|k| &k.fields)
            .or_else(|| program.symbols.protocols.get(kind))
            .and_then(|fields| param_for(fields, &args, i))
            .map_or_else(String::new, |(_, f)| f.name.to_owned()),
    };
    let value = a.value().map_or(a.0.text(), |v| v.syntax().text());
    (
        field,
        value.split_whitespace().collect::<Vec<_>>().join(" "),
    )
}

/// Statement `stmt` as a report names it.
fn shown(stmt: Node<'_>) -> String {
    match stmt.kind() {
        NodeKind::CutStmt => "cut".to_owned(),
        _ => head(stmt.text()),
    }
}

/// In a written default's walk `l`, the first call that leads to such a
/// statement: its callee's body, the call as the report names it, and the
/// call, where the report stands.
fn written<'a>(
    ctx: &Context<'_, '_>,
    l: &Local<'a>,
    leads: &[bool],
) -> Option<(usize, String, Node<'a>)> {
    entries(ctx, l)
        .find(|&(_, j)| leads[j])
        .map(|(c, j)| (j, head(c.node.text()), c.node))
}

/// Each kind's field and then each scene's, in source order, whose start
/// runs a default: its written default, or with none its type's.
fn fields<'a>(env: &Env<'a>, program: &CheckedProgram<'a>) -> Vec<Field<'a>> {
    let starts = &env.starts;
    let mut out: Vec<Field<'a>> = field_roots(starts, program)
        .into_iter()
        .map(|r| Field {
            owner: r.kind,
            file: r.file,
            node: r.field,
            start: match r.root {
                Root::Written(j) => Start::Body(j),
                Root::Implied(js, call) => Start::Implied(js, call),
            },
        })
        .collect();
    let mut seen = HashSet::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Scene) {
            let Some(scene) = item.name().map(|n| n.text) else {
                continue;
            };
            // A scene declared twice is D-DECLARED-TWICE: the first stands.
            if !seen.insert(scene) {
                continue;
            }
            let sigs = program.symbols.scenes.get(scene);
            for (i, f) in item.fields().into_iter().enumerate() {
                let start = match f.default() {
                    Some(e) => {
                        let name = f.name().map_or("", |n| n.text);
                        let label = format!("the default of {scene}.{name}");
                        let b = scene_default(parse, file, e.syntax(), scene, label);
                        let l = local(program, &b, env);
                        Start::Alone(Box::new((b, l)))
                    }
                    None => match sigs.and_then(|s| s.get(i)) {
                        Some(sig) => {
                            let js = starts.of_type(program, &sig.ty);
                            if js.is_empty() {
                                continue;
                            }
                            Start::Implied(js, written_as(program, &sig.ty))
                        }
                        None => continue,
                    },
                };
                out.push(Field {
                    owner: scene,
                    file,
                    node: f.0,
                    start,
                });
            }
        }
    }
    out
}

/// Each call in `l` whose body the program declares, with that body: a
/// callable's, or a left-out default's. A ring's method runs none.
pub(super) fn entries<'l, 'a>(
    ctx: &'l Context<'_, '_>,
    l: &'l Local<'a>,
) -> impl Iterator<Item = (&'l super::calls::Call<'a>, usize)> + 'l {
    l.calls
        .iter()
        .filter(|c| c.callee != Callee::Ring)
        .filter_map(move |c| Some((c, ctx.callee_body(c)?)))
}

/// The first `goto`, `cut`, `await` or `suspend` written in body `b`, in
/// source order.
fn needs_trail<'a>(b: &Body<'a>) -> Option<Node<'a>> {
    b.stmts
        .iter()
        .map(|s| s.syntax())
        .chain(b.conds.iter().copied())
        .flat_map(|r| preorder(r, |_| true))
        .find(|n| {
            matches!(
                n.kind(),
                NodeKind::GotoStmt
                    | NodeKind::CutStmt
                    | NodeKind::AwaitStmt
                    | NodeKind::AwaitExpr
                    | NodeKind::SuspendStmt
            )
        })
}

/// Which reached bodies hold such a statement or call one that leads to
/// one: one walk back along the calls.
fn leads(edges: &[Vec<usize>], reached: &[bool], own: &[Option<Node<'_>>]) -> Vec<bool> {
    let mut back = vec![Vec::new(); edges.len()];
    for (v, ws) in edges.iter().enumerate().filter(|(v, _)| reached[*v]) {
        for &w in ws {
            back[w].push(v);
        }
    }
    let mut leads: Vec<bool> = own.iter().map(Option::is_some).collect();
    let mut stack: Vec<usize> = (0..edges.len()).filter(|&v| leads[v]).collect();
    while let Some(w) = stack.pop() {
        for &v in &back[w] {
            if !std::mem::replace(&mut leads[v], true) {
                stack.push(v);
            }
        }
    }
    leads
}

/// The first body, from `start` down the calls that lead to one, that
/// holds such a statement itself, and the statement: breadth first, so a
/// cycle is left by the first member that holds one.
fn holder<'a>(
    edges: &[Vec<usize>],
    own: &[Option<Node<'a>>],
    leads: &[bool],
    start: usize,
) -> Option<(usize, Node<'a>)> {
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(v) = queue.pop_front() {
        if let Some(n) = own[v] {
            return Some((v, n));
        }
        for &w in &edges[v] {
            if leads[w] && seen.insert(w) {
                queue.push_back(w);
            }
        }
    }
    None
}
