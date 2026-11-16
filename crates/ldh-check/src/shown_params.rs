//! Which text parameters each `fn` shows in a hole of its own, for
//! D-LET-NOT-CONSTANT (const_let/reads/walk.rs) and D-SCENE-NOT-CURRENT
//! (scene_current_steps.rs) at a top-level initializer or a default that
//! passes a stored template to the `fn` (leaf `IztAHQ`).
//!
//! A hole naming a parameter copies the glyphs its text shows when the
//! template is stored, the text's own holes read then (03 ▸ Templates,
//! Revision 300; 04 §7 ▸ A stored text in the interpreter, Revision 302),
//! so a `fn` run at compile time or at power-on reads the holes of a
//! template passed to such a parameter then. A parameter counts when a
//! hole in the `fn`'s body names it, or a local of the body filled from
//! it by any binding or assignment (`let t: text = s`, then `"{t}"`; a
//! `for`'s, `match`'s or `if let`'s binders too), matched by name, or when
//! the body passes it to a parameter of another `fn` that counts.
//! The other uses, a parameter only copied into a local, returned whole
//! (the caller then stores it again: 03 ▸ Naming a scene's field,
//! Revision 208; rv104_fixes.rs), or never read, count for none of the
//! rules yet: question 655 (project/design/11-open-questions.md)
//! asks whether they should. A hole whose value holds no text shows no
//! template (Revision 213).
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
    let mut holds: HashMap<&'a str, HashSet<usize>> = HashMap::new();
    for (i, p) in sig.params.iter().enumerate() {
        if !type_holds_no_text(program, &p.ty) {
            holds.entry(p.name).or_default().insert(i);
        }
    }
    if holds.is_empty() {
        return None;
    }
    let body = Node::new(item.syntax(), item.source_text());
    // Each local filled, and the names its value reads; each hole's
    // names; each argument passed to another `fn`'s parameter, and its
    // names.
    let mut fills: Vec<(&'a str, Vec<&'a str>)> = Vec::new();
    let mut holes: Vec<Vec<&'a str>> = Vec::new();
    let mut passes: Vec<(Param<'a>, Vec<&'a str>)> = Vec::new();
    let mut hole_end = 0;
    for d in body.node.descendants() {
        let n = Node::new(d, body.source);
        let at = n.range();
        match n.kind() {
            NodeKind::Hole if at.0 >= hole_end => {
                hole_end = at.1;
                let shows = n
                    .children()
                    .next()
                    .is_none_or(|e| !holds_no_text(program, file, e));
                if shows {
                    holes.push(names(program, file, n));
                }
            }
            NodeKind::LetStmt
            | NodeKind::VarStmt
            | NodeKind::Assign
            | NodeKind::IfLet
            | NodeKind::LetClause
            | NodeKind::ForStmt
            | NodeKind::MatchStmt => {
                let (binders, sources) = filled(n);
                let read: Vec<&'a str> = sources
                    .into_iter()
                    .flat_map(|s| names(program, file, s))
                    .collect();
                fills.extend(binders.into_iter().map(|b| (b, read.clone())));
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
                        passes.push(((callee, q), names(program, file, args[i].0)));
                    }
                }
            }
            _ => {}
        }
    }
    fill_locals(&mut holds, &fills);
    let held = |names: &[&'a str]| -> HashSet<usize> {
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

/// The locals statement or clause `n` binds or assigns, and the nodes
/// whose names it fills them from: a `let`'s, `var`'s, `if let`'s or
/// clause's value, an assignment's (into its place's base), a `for`'s
/// sequence, a `match`'s scrutinee (into each arm's binders). A pattern's
/// every name counts as a binder, a variant's too, which no hole names
/// as a local.
fn filled<'a>(n: Node<'a>) -> (Vec<&'a str>, Vec<Node<'a>>) {
    let words = |p: Node<'a>| -> Vec<&'a str> {
        p.node
            .descendants()
            .into_iter()
            .map(|d| Node::new(d, p.source))
            .filter(|m| m.kind() == NodeKind::Path)
            .flat_map(|m| m.words().map(|w| w.text).collect::<Vec<_>>())
            .collect()
    };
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
            let arms = n.children().filter(|c| is(c, NodeKind::Arm));
            let binders = arms
                .flat_map(|a| a.children().filter(|c| is(c, NodeKind::Pattern)))
                .flat_map(words)
                .collect();
            let scrutinee = n
                .children()
                .filter(|c| !is(c, NodeKind::Arm) && !is(c, NodeKind::Block))
                .collect();
            (binders, scrutinee)
        }
        _ => {
            let binders = n
                .children()
                .filter(|c| is(c, NodeKind::Pattern))
                .flat_map(words)
                .collect();
            let sources = n
                .children()
                .filter(|c| {
                    !matches!(
                        c.kind(),
                        NodeKind::Pattern | NodeKind::Block | NodeKind::Type | NodeKind::LetClause
                    )
                })
                .collect();
            (binders, sources)
        }
    }
}

/// Spreads what each name holds to the locals filled from it, until no
/// local holds more: a worklist by name, so each name is revisited only
/// when what it holds grows.
fn fill_locals<'a>(
    holds: &mut HashMap<&'a str, HashSet<usize>>,
    fills: &[(&'a str, Vec<&'a str>)],
) {
    let mut readers: HashMap<&'a str, Vec<usize>> = HashMap::new();
    for (k, (_, reads)) in fills.iter().enumerate() {
        for &r in reads {
            readers.entry(r).or_default().push(k);
        }
    }
    let mut todo: Vec<&'a str> = holds.keys().copied().collect();
    while let Some(name) = todo.pop() {
        let Some(from) = holds.get(name).cloned() else {
            continue;
        };
        for &k in readers.get(name).into_iter().flatten() {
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

/// The locals and parameters named under `n` in `file`.
fn names<'a>(program: &CheckedProgram<'a>, file: usize, n: Node<'a>) -> Vec<&'a str> {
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
        if m.kind() == NodeKind::NameRef && local(m) {
            out.push(m.text().trim());
        }
    }
    out
}
