//! Which text parameters each `fn` shows in a hole of its own, for the
//! rules that follow a stored template to where its holes are read
//! (template_walk.rs): D-LET-NOT-CONSTANT, D-SCENE-NOT-CURRENT and
//! D-VAR-NOT-STARTED, at a top-level initializer or a default that passes
//! a stored template to the `fn` (leaf `IztAHQ`; review rv130 F3).
//!
//! A hole naming a parameter copies the glyphs its text shows when the
//! template is stored, the text's own holes read then (03 ▸ Templates,
//! Revision 300; 04 §7 ▸ A stored text in the interpreter, Revision 302),
//! so a `fn` run at compile time or at power-on reads the holes of a
//! template passed to such a parameter then. A parameter counts when a
//! hole in the `fn`'s body names it, or a local of the body filled from
//! it by any binding or assignment (`let t: text = s`, then `"{t}"`; a
//! `for`'s, `match`'s, `if let`'s or `guard let`'s binders too), each name
//! read as the binder its scope gives it (review rv130 F1), or when the
//! body passes it to a parameter of another `fn` that counts. Only such a
//! parameter makes an initializer read the holes of a template it passes
//! (rulings ▸ Ninety-fifth round 2, question 655): one never read, only
//! copied into a local never shown, or returned whole (the caller then
//! stores it again: 03 ▸ Naming a scene's field, Revision 208;
//! rv104_fixes.rs) reads no hole. A hole whose value holds no text shows
//! no template (Revision 213).
//!
//! Each `fn` is walked once, and the counting parameters are found from
//! the holes by a worklist over the calls, so a chain of `fn`s passing a
//! parameter on costs time in proportion to its length.

use std::collections::{HashMap, HashSet};

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, AssignStmt, CallExpr, Item, ItemKind, Node, VarStmt};

use crate::arg_binding::param_for;
use crate::holds_text::{holds_no_text, type_holds_no_text};
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;

mod scopes;
use scopes::{Name, Scopes};

/// A source range, `(start, end)`.
type Range = (usize, usize);

/// A parameter of a `fn`: its name and the parameter's index.
type Param<'a> = (&'a str, usize);

/// The text parameters each `fn` shows, by index.
pub(crate) struct ShownParams<'a> {
    shown: HashMap<&'a str, HashSet<usize>>,
}

/// What one `fn`'s body does with its text parameters.
#[derive(Default)]
struct Uses<'a> {
    /// The parameters its holes name.
    shown: HashSet<usize>,
    /// Each parameter it passes to another `fn`'s parameter.
    passed: Vec<(usize, Param<'a>)>,
}

impl<'a> ShownParams<'a> {
    pub(crate) fn new(program: &CheckedProgram<'a>) -> Self {
        let mut uses: HashMap<&'a str, Uses<'a>> = HashMap::new();
        for (file, parse) in program.files.iter().enumerate() {
            for item in parse.file().items() {
                if item.kind != ItemKind::Fn {
                    continue;
                }
                let Some(name) = item.name().map(|n| n.text) else {
                    continue;
                };
                if !uses.contains_key(name)
                    && let Some(u) = fn_uses(program, file, name, &item)
                {
                    uses.insert(name, u);
                }
            }
        }
        // Each parameter passed on, by the parameter it is passed to.
        let mut callers: HashMap<Param<'a>, Vec<Param<'a>>> = HashMap::new();
        let mut todo: Vec<Param<'a>> = Vec::new();
        for (&name, u) in &uses {
            todo.extend(u.shown.iter().map(|&p| (name, p)));
            for &(p, to) in &u.passed {
                callers.entry(to).or_default().push((name, p));
            }
        }
        let mut shown: HashMap<&'a str, HashSet<usize>> = HashMap::new();
        while let Some((name, p)) = todo.pop() {
            if !shown.entry(name).or_default().insert(p) {
                continue;
            }
            todo.extend(callers.get(&(name, p)).into_iter().flatten().copied());
        }
        ShownParams { shown }
    }

    /// Whether the program's `fn` `callable` shows its parameter `param`.
    pub(crate) fn shows(&self, program: &CheckedProgram<'a>, callable: &str, param: &str) -> bool {
        let (Some(shown), Some(sig)) = (
            self.shown.get(callable),
            program.symbols.callables.get(callable),
        ) else {
            return false;
        };
        sig.params
            .iter()
            .position(|p| p.name == param)
            .is_some_and(|i| shown.contains(&i))
    }

    /// The arguments of call `n` in `file` passed to a parameter the
    /// program's `fn` it calls shows: each argument's range.
    pub(crate) fn args(
        &self,
        program: &CheckedProgram<'a>,
        file: usize,
        n: Node<'a>,
    ) -> Vec<Range> {
        let Some((name, args)) = fn_call(program, file, n) else {
            return Vec::new();
        };
        let (Some(shown), Some(sig)) = (self.shown.get(name), program.symbols.callables.get(name))
        else {
            return Vec::new();
        };
        (0..args.len())
            .filter(|&i| param_for(&sig.params, &args, i).is_some_and(|(p, _)| shown.contains(&p)))
            .map(|i| args[i].0.range())
            .collect()
    }
}

/// The arguments a walk in source order has entered that a `fn` shows,
/// the earliest on top: ranges met later lie inside a node met before the
/// next one pending.
#[derive(Default)]
pub(crate) struct ShownArgs {
    pending: Vec<Range>,
}

impl ShownArgs {
    /// Adds the ranges of one call's shown arguments, in source order.
    pub(crate) fn push(&mut self, ranges: Vec<Range>) {
        self.pending.extend(ranges.into_iter().rev());
    }

    /// Whether the node starting at `start`, met after every node before
    /// it, is inside a shown argument.
    pub(crate) fn inside(&mut self, start: usize) -> bool {
        while self.pending.last().is_some_and(|r| r.1 <= start) {
            self.pending.pop();
        }
        self.pending.last().is_some_and(|r| r.0 <= start)
    }
}

/// The program's `fn` call `n` calls by a bare name, and its arguments.
fn fn_call<'a>(
    program: &CheckedProgram<'a>,
    file: usize,
    n: Node<'a>,
) -> Option<(&'a str, Vec<Arg<'a>>)> {
    if n.kind() != NodeKind::CallExpr {
        return None;
    }
    let head = n.children().next()?;
    let res = program.resolutions.get(&NodeKey::of(file, head));
    if head.kind() != NodeKind::NameRef || res != Some(&Resolution::Item(Def::Fn)) {
        return None;
    }
    let name = head.text().trim();
    Some((name, CallExpr(n).args().collect()))
}

/// What `fn` `name`, item `item` in `file`, does with its text
/// parameters; none when it has none.
fn fn_uses<'a>(
    program: &CheckedProgram<'a>,
    file: usize,
    name: &'a str,
    item: &Item<'a>,
) -> Option<Uses<'a>> {
    let sig = program.symbols.callables.get(name)?;
    // What each name of the body may hold of the text parameters: each
    // parameter itself, and each local filled from one.
    let mut holds: HashMap<Name, HashSet<usize>> = HashMap::new();
    for (i, p) in sig.params.iter().enumerate() {
        if !type_holds_no_text(program, &p.ty) {
            holds.entry(i).or_default().insert(i);
        }
    }
    if holds.is_empty() {
        return None;
    }
    let body = item.callable().and_then(|c| c.body())?.0;
    let mut scopes = Scopes {
        params: sig
            .params
            .iter()
            .enumerate()
            .map(|(i, p)| (p.name, i))
            .collect(),
        open: Vec::new(),
        pending: Vec::new(),
        next: sig.params.len(),
    };
    // Each local filled, and the names its value reads; each hole's
    // names; each argument passed to another `fn`'s parameter, and its
    // names.
    let mut fills: Vec<(Name, Vec<Name>)> = Vec::new();
    let mut holes: Vec<Vec<Name>> = Vec::new();
    let mut passes: Vec<(Param<'a>, Vec<Name>)> = Vec::new();
    // Each open `match`'s end and its scrutinee's names, which its arms'
    // binders are filled from.
    let mut matches: Vec<(usize, Vec<Name>)> = Vec::new();
    let mut hole_end = 0;
    for d in body.node.descendants() {
        let n = Node::new(d, body.source);
        let at = n.range();
        scopes.advance(at.0);
        while matches.last().is_some_and(|(end, _)| *end <= at.0) {
            matches.pop();
        }
        let read = |scopes: &Scopes<'a>, sources: Vec<Node<'a>>| -> Vec<Name> {
            sources
                .into_iter()
                .flat_map(|s| names(program, file, scopes, s))
                .collect()
        };
        match n.kind() {
            NodeKind::Hole if at.0 >= hole_end => {
                hole_end = at.1;
                let shows = n
                    .children()
                    .next()
                    .is_none_or(|e| !holds_no_text(program, file, e));
                if shows {
                    holes.push(names(program, file, &scopes, n));
                }
            }
            NodeKind::Block | NodeKind::IfStmt | NodeKind::IfLet => {
                scopes.open.push((at.1, HashMap::new()));
            }
            NodeKind::LetStmt | NodeKind::VarStmt | NodeKind::Assign | NodeKind::ForStmt => {
                let (binders, sources) = filled(n);
                let from = read(&scopes, sources);
                let base = (n.kind() == NodeKind::Assign)
                    .then(|| binders.first().and_then(|b| scopes.lookup(b)))
                    .flatten();
                let ids: Vec<Name> = match n.kind() {
                    NodeKind::Assign => base.into_iter().collect(),
                    NodeKind::ForStmt => {
                        scopes.open.push((at.1, HashMap::new()));
                        binders.iter().map(|b| scopes.bind(b, None)).collect()
                    }
                    _ => binders.iter().map(|b| scopes.bind(b, Some(at.1))).collect(),
                };
                fills.extend(ids.into_iter().map(|id| (id, from.clone())));
            }
            NodeKind::MatchStmt => {
                let (_, sources) = filled(n);
                matches.push((at.1, read(&scopes, sources)));
            }
            NodeKind::Arm => {
                scopes.open.push((at.1, HashMap::new()));
                let from = matches.last().map(|(_, m)| m.clone()).unwrap_or_default();
                for b in pattern_words(n) {
                    fills.push((scopes.bind(b, None), from.clone()));
                }
            }
            // A `guard`'s clauses bind in the block it stands in, its
            // `else` included, which can only read more.
            NodeKind::LetClause | NodeKind::UnwrapClause => {
                fills.extend(clause(&mut scopes, program, file, n));
            }
            NodeKind::CallExpr => {
                let Some((callee, args)) = fn_call(program, file, n) else {
                    continue;
                };
                let Some(to) = program.symbols.callables.get(callee) else {
                    continue;
                };
                for i in 0..args.len() {
                    if let Some((q, _)) = param_for(&to.params, &args, i) {
                        passes.push(((callee, q), names(program, file, &scopes, args[i].0)));
                    }
                }
            }
            _ => {}
        }
    }
    fill_locals(&mut holds, &fills);
    let held = |names: &[Name]| -> HashSet<usize> {
        names
            .iter()
            .filter_map(|n| holds.get(n))
            .flatten()
            .copied()
            .collect()
    };
    let mut uses = Uses::default();
    for h in &holes {
        uses.shown.extend(held(h));
    }
    for (to, ns) in &passes {
        uses.passed.extend(held(ns).into_iter().map(|p| (p, *to)));
    }
    Some(uses)
}

/// The fills of condition clause `c`: a `let PATTERN = e`'s binders from
/// `e`'s names, a `let NAME`'s unwrapped name from the name it unwraps,
/// each bound from here in the innermost scope.
fn clause<'a>(
    scopes: &mut Scopes<'a>,
    program: &CheckedProgram<'a>,
    file: usize,
    c: Node<'a>,
) -> Vec<(Name, Vec<Name>)> {
    if c.kind() == NodeKind::UnwrapClause {
        let Some(name) = c.words().last().map(|w| w.text) else {
            return Vec::new();
        };
        let from = scopes.lookup(name).into_iter().collect();
        return vec![(scopes.bind(name, None), from)];
    }
    let (binders, sources) = filled(c);
    let from: Vec<Name> = sources
        .into_iter()
        .flat_map(|s| names(program, file, scopes, s))
        .collect();
    binders
        .into_iter()
        .map(|b| (scopes.bind(b, None), from.clone()))
        .collect()
}

/// Every name in pattern children of `n`, a variant's too, which no hole
/// names as a local.
fn pattern_words<'a>(n: Node<'a>) -> Vec<&'a str> {
    n.children()
        .filter(|c| c.kind() == NodeKind::Pattern)
        .flat_map(|p| {
            p.node
                .descendants()
                .into_iter()
                .map(move |d| Node::new(d, p.source))
                .filter(|m| m.kind() == NodeKind::Path)
                .flat_map(|m| m.words().map(|w| w.text).collect::<Vec<_>>())
        })
        .collect()
}

/// The locals statement or clause `n` binds or assigns, and the nodes
/// whose names it fills them from: a `let`'s, `var`'s or clause's value,
/// an assignment's (into its place's base), a `for`'s sequence, a
/// `match`'s scrutinee (its arms bind).
fn filled<'a>(n: Node<'a>) -> (Vec<&'a str>, Vec<Node<'a>>) {
    let is = |c: &Node<'_>, k: NodeKind| c.kind() == k;
    match n.kind() {
        NodeKind::VarStmt => {
            let s = VarStmt(n);
            let binder = s.name().map(|b| b.text).into_iter().collect();
            (binder, s.value().map(|v| v.syntax()).into_iter().collect())
        }
        NodeKind::Assign => {
            let s = AssignStmt(n);
            let base = s.place().and_then(|p| p.0.words().next()).map(|w| w.text);
            let value = s.value().map(|v| v.syntax());
            (base.into_iter().collect(), value.into_iter().collect())
        }
        NodeKind::MatchStmt => {
            let scrutinee = n
                .children()
                .filter(|c| !is(c, NodeKind::Arm) && !is(c, NodeKind::Block))
                .collect();
            (Vec::new(), scrutinee)
        }
        _ => {
            let sources = n
                .children()
                .filter(|c| {
                    !matches!(
                        c.kind(),
                        NodeKind::Pattern | NodeKind::Block | NodeKind::Type | NodeKind::LetClause
                    )
                })
                .collect();
            (pattern_words(n), sources)
        }
    }
}

/// Spreads what each name holds to the locals filled from it, until no
/// local holds more: a worklist by name, so each name is revisited only
/// when what it holds grows.
fn fill_locals(holds: &mut HashMap<Name, HashSet<usize>>, fills: &[(Name, Vec<Name>)]) {
    let mut readers: HashMap<Name, Vec<usize>> = HashMap::new();
    for (k, (_, reads)) in fills.iter().enumerate() {
        for &r in reads {
            readers.entry(r).or_default().push(k);
        }
    }
    let mut todo: Vec<Name> = holds.keys().copied().collect();
    while let Some(name) = todo.pop() {
        let Some(from) = holds.get(&name).cloned() else {
            continue;
        };
        for &k in readers.get(&name).into_iter().flatten() {
            let target = fills[k].0;
            let into = holds.entry(target).or_default();
            let before = into.len();
            into.extend(from.iter().copied());
            if into.len() > before {
                todo.push(target);
            }
        }
    }
}

/// The locals and parameters named under `n` in `file`, each as the
/// binder `scopes` sees it as.
fn names<'a>(
    program: &CheckedProgram<'a>,
    file: usize,
    scopes: &Scopes<'a>,
    n: Node<'a>,
) -> Vec<Name> {
    let local = |m: Node<'a>| {
        matches!(
            program.resolutions.get(&NodeKey::of(file, m)),
            Some(Resolution::Local | Resolution::Param)
        )
    };
    let mut out = Vec::new();
    // `descendants` starts at `n` itself.
    for d in n.node.descendants() {
        let m = Node::new(d, n.source);
        if m.kind() == NodeKind::NameRef
            && local(m)
            && let Some(id) = scopes.lookup(m.text().trim())
        {
            out.push(id);
        }
    }
    out
}
