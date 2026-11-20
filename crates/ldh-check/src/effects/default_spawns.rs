//! D-DEFAULT-SPAWNS-OWN-KIND (rulings ▸ Hundred-seventh round 4; review
//! rv109 F3): a kind's field defaults run at the spawn that makes the
//! actor, which then holds its slot but is not yet in its pool's spawn
//! order (04 §3), so a default may not spawn another actor of its own
//! kind. A full one-slot `recycle` pool had no member to replace there,
//! and the program sat on a cycle through the kind's default that no
//! other rule reports (a spawn runs the defaults it leaves out,
//! starts.rs), whose waits fact the lowering could not match (leaf
//! `i1OUnK`).
//!
//! Every spawn of the kind counts, whatever its pool: a declared pool,
//! `recycle` or fixed, a pool parameter, or no pool (a single kind's one
//! slot, which the half-made actor holds); and every way a default runs
//! code counts: a proc call, a record's or a call's left-out default, and
//! another kind's spawn that leaves out a default of its own, through any
//! depth. A field written with no default starts at its type's defaults,
//! as if written `Q()` (04 ▸ Power-on; review rv169 F1), so those count
//! as the field's default: a record's, an array element's, a nested
//! record's, a union's first payload's. A spawn cannot be written in a
//! default itself (`spawn` is a statement or a `let`'s value), so the
//! report stands at the call, construction or spawn in the default that
//! leads to one, or at the field for a default it is written without,
//! naming the callable whose body spawns. A std member's body is not the
//! program's, and it cannot name the program's kinds.
//!
//! The kinds each body can spawn, its callees' included, close over the
//! call graph's components, callees first: linear in the bodies and
//! calls, times the number of kinds with a field default over 64.

use std::collections::{HashMap, HashSet, VecDeque};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use super::body::Body;
use super::callables::{Context, head};
use super::calls::Callee;
use super::starts::Starts;
use super::walk::preorder;
use crate::components::components;
use crate::program::CheckedProgram;
use crate::ty::Ty;

/// A set of kinds, one bit each, by their index among the kinds with a
/// field default.
type Kinds = Vec<u64>;

fn has(set: &Kinds, k: usize) -> bool {
    set[k / 64] & (1 << (k % 64)) != 0
}

/// What a kind's field runs when a spawn leaves it out.
pub(super) enum Root {
    /// Its written default's body.
    Written(usize),
    /// With none, the bodies of its type's defaults, and the construction
    /// it stands for (`Q()`).
    Implied(Vec<usize>, String),
}

/// A field of a kind whose start runs a default.
pub(super) struct FieldRoot<'a> {
    pub kind: &'a str,
    pub file: usize,
    /// The field's declaration.
    pub field: Node<'a>,
    pub root: Root,
}

impl FieldRoot<'_> {
    pub fn bodies(&self) -> &[usize] {
        match &self.root {
            Root::Written(j) => std::slice::from_ref(j),
            Root::Implied(js, _) => js,
        }
    }
}

/// Every D-DEFAULT-SPAWNS-OWN-KIND of the program.
pub(super) fn check(
    ctx: &Context<'_, '_>,
    starts: &Starts<'_>,
    program: &CheckedProgram<'_>,
) -> Vec<Diagnostic> {
    let bodies = ctx.bodies;
    let roots = field_roots(starts, program);
    let mut kinds: HashMap<&str, usize> = HashMap::new();
    for r in &roots {
        let next = kinds.len();
        kinds.entry(r.kind).or_insert(next);
    }
    if kinds.is_empty() {
        return Vec::new();
    }
    let edges: Vec<Vec<usize>> = ctx
        .locals
        .iter()
        .map(|l| {
            l.calls
                .iter()
                .filter(|c| c.callee != Callee::Ring)
                .filter_map(|c| ctx.callee_body(c))
                .collect()
        })
        .collect();
    let from: Vec<usize> = roots.iter().flat_map(|r| r.bodies()).copied().collect();
    let reached = reached_from(&from, &edges);
    let own: Vec<Vec<(usize, Node<'_>)>> = bodies
        .iter()
        .enumerate()
        .map(|(i, b)| {
            if reached[i] {
                spawns(b, starts, &kinds)
            } else {
                Vec::new()
            }
        })
        .collect();
    let sets = closed_sets(&edges, &own, kinds.len());

    let mut out = Vec::new();
    for r in &roots {
        let k = kinds[r.kind];
        // The body the report follows down to its spawn, the call that
        // leads there, and where it stands: a written default's call in its
        // body, or the field itself.
        let (callee, call, at) = match &r.root {
            Root::Written(j) => {
                let first = ctx.locals[*j]
                    .calls
                    .iter()
                    .filter(|c| c.callee != Callee::Ring)
                    .find_map(|c| {
                        let callee = ctx.callee_body(c)?;
                        has(&sets[callee], k).then_some((c, callee))
                    });
                let Some((c, callee)) = first else {
                    continue;
                };
                (callee, head(c.node.text()), Some((c.node, &bodies[*j])))
            }
            Root::Implied(js, call) => match js.iter().find(|&&i| has(&sets[i], k)) {
                Some(&i) => (i, call.clone(), None),
                None => continue,
            },
        };
        let Some((holder, spawn)) = spawner(&edges, &own, &sets, callee, k) else {
            continue;
        };
        let h = &bodies[holder];
        let line = h.line(spawn.range().0).to_string();
        let name = r.field.words().next().map_or("", |w| w.text);
        let field = format!("{}.{name}", r.kind);
        let args = [
            ("field", field.as_str()),
            ("call", call.as_str()),
            ("kind", r.kind),
            ("line", line.as_str()),
            ("proc", h.label.as_str()),
        ];
        out.push(match at {
            Some((node, b)) => b.at(Code::DefaultSpawnsOwnKind, node, &args),
            None => {
                let (start, end) = r.field.range();
                Diagnostic::from_catalog(
                    Code::DefaultSpawnsOwnKind,
                    program.files[r.file].span(start, end),
                    &args,
                )
                .expect("08's template, filled with its holes")
                .with_item(format!("the default of {field}"))
            }
        });
    }
    out
}

/// Each field of each kind, in source order, whose start runs a default:
/// its written default, or with none its type's.
pub(super) fn field_roots<'a>(
    starts: &Starts<'a>,
    program: &CheckedProgram<'a>,
) -> Vec<FieldRoot<'a>> {
    let mut out = Vec::new();
    for (kind, file, fields) in starts.kinds() {
        let sigs = program.symbols.kinds.get(kind).map(|s| &s.fields);
        for (i, f) in fields.iter().enumerate() {
            let root = match f.default {
                Some(j) => Root::Written(j),
                None => {
                    let js = starts.implied(program, kind, i);
                    match sigs.and_then(|s| s.get(i)) {
                        Some(sig) if !js.is_empty() => {
                            Root::Implied(js, written_as(program, &sig.ty))
                        }
                        _ => continue,
                    }
                }
            };
            out.push(FieldRoot {
                kind,
                file,
                field: f.node,
                root,
            });
        }
    }
    out
}

/// The construction a field of type `ty` with no default stands for:
/// `Q()` for a record or an array of them, `U.A()` for a union, its first
/// variant.
pub(super) fn written_as(program: &CheckedProgram<'_>, mut ty: &Ty) -> String {
    while let Ty::Array(e, _) = ty {
        ty = e;
    }
    match ty {
        Ty::Union(n) => match program
            .symbols
            .unions
            .get(n.as_str())
            .and_then(|v| v.first())
        {
            Some(v) => format!("{n}.{}()", v.name),
            None => format!("{n}()"),
        },
        Ty::Record(n) => format!("{n}()"),
        _ => format!("{ty}()"),
    }
}

/// Which bodies the bodies `from` can run, themselves included.
pub(super) fn reached_from(from: &[usize], edges: &[Vec<usize>]) -> Vec<bool> {
    let mut reached = vec![false; edges.len()];
    let mut stack = from.to_vec();
    while let Some(v) = stack.pop() {
        if std::mem::replace(&mut reached[v], true) {
            continue;
        }
        stack.extend(edges[v].iter().copied().filter(|&w| !reached[w]));
    }
    reached
}

/// Each spawn written in body `b` that can make a kind in `kinds`, with
/// that kind's index, in source order: a protocol spawn once for each
/// conforming kind, since it makes whichever kind's pool is passed (review
/// rv189 F1).
fn spawns<'a>(
    b: &Body<'a>,
    starts: &Starts<'_>,
    kinds: &HashMap<&str, usize>,
) -> Vec<(usize, Node<'a>)> {
    let roots = b
        .stmts
        .iter()
        .map(|s| s.syntax())
        .chain(b.conds.iter().copied());
    roots
        .flat_map(|r| preorder(r, |_| true))
        .filter(|n| matches!(n.kind(), NodeKind::SpawnStmt | NodeKind::SpawnExpr))
        .flat_map(|n| {
            let word = n.words().nth(1).map_or("", |w| w.text);
            starts
                .spawnable(word)
                .iter()
                .filter_map(|kind| Some((*kinds.get(kind)?, n)))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The kinds each body spawns, its callees' included: the members of a
/// cycle share theirs.
fn closed_sets(edges: &[Vec<usize>], own: &[Vec<(usize, Node<'_>)>], kinds: usize) -> Vec<Kinds> {
    let words = kinds.div_ceil(64);
    let mut sets = vec![vec![0u64; words]; edges.len()];
    // Callees come first; a member of the same component is still empty
    // when it is read, and takes the whole component's set after.
    for comp in components(edges) {
        let mut set = vec![0u64; words];
        for &v in &comp {
            for &(k, _) in &own[v] {
                set[k / 64] |= 1 << (k % 64);
            }
            for &w in &edges[v] {
                for (s, t) in set.iter_mut().zip(&sets[w]) {
                    *s |= t;
                }
            }
        }
        for &v in &comp {
            sets[v].clone_from(&set);
        }
    }
    sets
}

/// The first body, from `start` down the calls whose callees spawn kind
/// `k`, that spawns it itself, and its spawn: breadth first, so a cycle
/// whose members share the set is left by the first member that spawns.
fn spawner<'a>(
    edges: &[Vec<usize>],
    own: &[Vec<(usize, Node<'a>)>],
    sets: &[Kinds],
    start: usize,
    k: usize,
) -> Option<(usize, Node<'a>)> {
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(v) = queue.pop_front() {
        if let Some(&(_, n)) = own[v].iter().find(|(kk, _)| *kk == k) {
            return Some((v, n));
        }
        for &w in &edges[v] {
            if has(&sets[w], k) && seen.insert(w) {
                queue.push_back(w);
            }
        }
    }
    None
}
