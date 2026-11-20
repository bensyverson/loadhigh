//! D-TYPE-HOLDS-ITSELF: a record or union that holds itself has no size
//! (03 ▸ Composite types: a record is a value, its fields summed; a union
//! a tag plus its largest payload). A field holds the records and unions
//! its type names, through any arrays and rings around them, whatever
//! their length; a reference (a kind or protocol, optional or not), a
//! typed index, a row, an asset or a text holds no value of them. A check
//! of declarations alone, a CST post-pass (design part 12 ▸ Where the
//! checks no judge owns live).
//!
//! The declarations that hold one another make a graph; each of its
//! strongly connected components with a cycle is one cause, reported once,
//! at the first of its declarations in source order (the files in order),
//! over the first of that declaration's fields that leads back into the
//! component, naming a shortest way from it back. The components are found
//! by an iterative Tarjan, and each search stays within its own component,
//! so the pass is linear in the fields and needs no stack per declaration
//! (project/gotchas.md: the checker's stack budget).

use std::collections::{HashMap, HashSet, VecDeque};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{ItemKind, Param};

use crate::program::CheckedProgram;
use crate::symbols::FieldSig;
use crate::ty::Ty;

/// A record or union declaration of the program.
struct Decl {
    file: usize,
    /// How the diagnostic names it: `record Q`, `union U`.
    label: String,
    name: String,
    holds: Vec<Edge>,
}

/// One field of a declaration holding another declaration.
struct Edge {
    to: usize,
    /// The field as the message names it: `Q.r`, `U.A.x`.
    step: String,
    /// The field's byte range, `r: Q[1]`.
    at: (usize, usize),
}

/// Every D-TYPE-HOLDS-ITSELF of `program`.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let decls = graph(program);
    let comp = components(&decls);
    let mut reported = vec![false; decls.len()];
    let mut out = Vec::new();
    for (start, d) in decls.iter().enumerate() {
        let c = comp[start];
        // A field into its own component: the component has a cycle (a
        // declaration on no cycle is a component alone, holding nothing
        // of itself), and `start` is its first declaration.
        let first = d.holds.iter().find(|e| comp[e.to] == c);
        let Some(first) = first.filter(|_| !reported[c]) else {
            continue;
        };
        reported[c] = true;
        let mut via = vec![first.step.as_str()];
        via.extend(way_back(&decls, &comp, first.to, start));
        let parse = &program.files[d.file];
        let diag = Diagnostic::from_catalog(
            Code::TypeHoldsItself,
            parse.span(first.at.0, first.at.1),
            &[("decl", &d.label), ("via", &via.join(", "))],
        )
        .expect("08's template, filled with its holes")
        .with_item(d.label.clone());
        out.push(diag);
    }
    out
}

/// The records and unions on a cycle of holding, each refused here, by
/// name.
pub(crate) fn holders(program: &CheckedProgram<'_>) -> HashSet<String> {
    let decls = graph(program);
    let comp = components(&decls);
    decls
        .iter()
        .enumerate()
        .filter(|(i, d)| d.holds.iter().any(|e| comp[e.to] == comp[*i]))
        .map(|(_, d)| d.name.clone())
        .collect()
}

/// The program's records and unions in source order, each with the fields
/// that hold another. An item refused for its name is not read, as the
/// declarations' post-pass reads none (decl_checks.rs).
fn graph(program: &CheckedProgram<'_>) -> Vec<Decl> {
    let syms = &program.symbols;
    let mut index: HashMap<&str, usize> = HashMap::new();
    let mut items = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            let record = item.kind == ItemKind::Record;
            if !(record || item.kind == ItemKind::Union) || syms.refused(&item) {
                continue;
            }
            let Some(name) = item.name().map(|n| n.text) else {
                continue;
            };
            if index.contains_key(name) {
                continue;
            }
            index.insert(name, items.len());
            items.push((file, item, name, record));
        }
    }
    let target = |ty: &Ty| holds(ty).and_then(|n| index.get(n).copied());
    let mut decls = Vec::with_capacity(items.len());
    for (file, item, name, record) in items {
        let mut holds = Vec::new();
        if record {
            let sigs = by_name(syms.records.get(name).map_or(&[][..], Vec::as_slice));
            for f in item.record_fields() {
                if let Some(e) = edge(f, &sigs, name, &target) {
                    holds.push(e);
                }
            }
        } else {
            // Indexed by name, so a union of many variants, or a variant of
            // many fields, is read in linear time (review rv157 F1). The
            // first of a name wins, as `find` gave.
            let mut variants: HashMap<&str, &[FieldSig<'_>]> = HashMap::new();
            for v in syms.unions.get(name).map_or(&[][..], Vec::as_slice) {
                variants.entry(v.name).or_insert(v.fields.as_slice());
            }
            for v in item.variants() {
                let vname = v.name().map_or("", |n| n.text);
                let sigs = by_name(variants.get(vname).copied().unwrap_or(&[]));
                let owner = format!("{name}.{vname}");
                for f in v.fields() {
                    if let Some(e) = edge(f, &sigs, &owner, &target) {
                        holds.push(e);
                    }
                }
            }
        }
        let word = if record { "record" } else { "union" };
        decls.push(Decl {
            file,
            label: format!("{word} {name}"),
            name: name.to_owned(),
            holds,
        });
    }
    decls
}

/// Fields `sigs` by name, the first of a name kept.
fn by_name<'s, 'a>(sigs: &'s [FieldSig<'a>]) -> HashMap<&'s str, &'s FieldSig<'a>> {
    let mut m = HashMap::with_capacity(sigs.len());
    for s in sigs {
        m.entry(&*s.name).or_insert(s);
    }
    m
}

/// Field `f` of `owner` (`Q`, `U.A`) as an edge, when its type, as the
/// symbols resolved it among `sigs`, holds a declaration `target` finds.
fn edge(
    f: Param<'_>,
    sigs: &HashMap<&str, &FieldSig<'_>>,
    owner: &str,
    target: &impl Fn(&Ty) -> Option<usize>,
) -> Option<Edge> {
    let name = f.name()?.text;
    let sig = sigs.get(name)?;
    let to = target(&sig.ty)?;
    Some(Edge {
        to,
        step: format!("{owner}.{name}"),
        at: f.syntax().range(),
    })
}

/// The record or union a field of type `ty` holds: through any arrays and
/// rings, the one at their bottom. A loop, not a recursion: a written type
/// may nest arrays deeply.
fn holds(mut ty: &Ty) -> Option<&str> {
    loop {
        match ty {
            Ty::Array(elem, _) | Ty::Ring(elem, _) => ty = elem,
            Ty::Record(n) | Ty::Union(n) => return Some(n),
            _ => return None,
        }
    }
}

/// The fields of a shortest way from `from` back to `start`, both in the
/// component `comp` gives them, which has one (breadth first, each
/// declaration's fields in order).
fn way_back<'d>(decls: &'d [Decl], comp: &[usize], from: usize, start: usize) -> Vec<&'d str> {
    if from == start {
        return Vec::new();
    }
    let c = comp[start];
    let mut came: HashMap<usize, (usize, &'d str)> = HashMap::new();
    let mut queue = VecDeque::from([from]);
    while let Some(v) = queue.pop_front() {
        for e in &decls[v].holds {
            if comp[e.to] != c || e.to == from || came.contains_key(&e.to) {
                continue;
            }
            came.insert(e.to, (v, e.step.as_str()));
            if e.to == start {
                let mut steps = Vec::new();
                let mut at = start;
                while let Some(&(prev, step)) = came.get(&at) {
                    steps.push(step);
                    at = prev;
                    if at == from {
                        break;
                    }
                }
                steps.reverse();
                return steps;
            }
            queue.push_back(e.to);
        }
    }
    Vec::new()
}

/// Each declaration's strongly connected component, by an iterative
/// Tarjan over the holding edges.
fn components(decls: &[Decl]) -> Vec<usize> {
    let n = decls.len();
    let mut t = Tarjan {
        index: vec![NONE; n],
        low: vec![0; n],
        on_stack: vec![false; n],
        comp: vec![NONE; n],
        stack: Vec::new(),
        calls: Vec::new(),
        next: 0,
        comps: 0,
    };
    for root in 0..n {
        if t.index[root] == NONE {
            t.open(root);
            t.run(decls);
        }
    }
    t.comp
}

const NONE: usize = usize::MAX;

/// Tarjan's state, its call stack explicit: each open declaration and the
/// next of its edges to follow.
struct Tarjan {
    index: Vec<usize>,
    low: Vec<usize>,
    on_stack: Vec<bool>,
    comp: Vec<usize>,
    stack: Vec<usize>,
    calls: Vec<(usize, usize)>,
    next: usize,
    comps: usize,
}

impl Tarjan {
    fn open(&mut self, v: usize) {
        self.index[v] = self.next;
        self.low[v] = self.next;
        self.next += 1;
        self.stack.push(v);
        self.on_stack[v] = true;
        self.calls.push((v, 0));
    }

    fn run(&mut self, decls: &[Decl]) {
        while let Some(&(v, i)) = self.calls.last() {
            if let Some(e) = decls[v].holds.get(i) {
                if let Some(top) = self.calls.last_mut() {
                    top.1 += 1;
                }
                let w = e.to;
                if self.index[w] == NONE {
                    self.open(w);
                } else if self.on_stack[w] {
                    self.low[v] = self.low[v].min(self.index[w]);
                }
                continue;
            }
            self.calls.pop();
            if let Some(&(u, _)) = self.calls.last() {
                self.low[u] = self.low[u].min(self.low[v]);
            }
            if self.low[v] == self.index[v] {
                while let Some(w) = self.stack.pop() {
                    self.on_stack[w] = false;
                    self.comp[w] = self.comps;
                    if w == v {
                        break;
                    }
                }
                self.comps += 1;
            }
        }
    }
}
