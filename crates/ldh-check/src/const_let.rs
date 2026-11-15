//! D-LET-NOT-CONSTANT: every top-level `let` is evaluated at compile time
//! (03 ▸ Inference; rulings ▸ Thirty-third round 1, for an array rule in
//! one), so its initializer may not read run-time state: a `var`, a field,
//! a built-in the runtime keeps ([`RUN_TIME_BUILTINS`]), what a device
//! holds, or a proc's or task's result. A `fn` it calls is judged by the
//! reads its effect facts give, which is why this runs after the effect
//! analysis, and by the run-time built-ins its body reads, its callees'
//! included, which the effect facts leave out since none changes within a
//! tick (effects/storage.rs ▸ builtin_read). A template's holes are not
//! searched: a stored template reads them where it is shown (question 154).
//! A scene's field, named or read by a `fn`, is D-SCENE-NOT-CURRENT's
//! (question 523; review rv104 F3). A construction's left-out fields'
//! defaults, and a call's left-out parameters' defaults, are evaluated
//! with it, so their reads count at the construction or call (question
//! 558 (b); start_reach.rs), there and in the `fn` bodies searched.
//! Reported once per `let`, at the
//! first such name or call. A trap during the evaluation is the evaluator's
//! to report (the interpreter's and the backend's).

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Expr, ItemKind, Node};

use crate::effects::{Target, Waits};
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::start_reach::Defaults;
use crate::symbols::Def;
use crate::ty::Ty;

/// The built-in values that are run-time state, so a top-level `let` may not
/// read them: the buttons (03 ▸ Arrays names "a button"), sampled each tick,
/// and the tick count (04 ▸ 3); the camera, which the trace compares as
/// state (06 ▸ Trace); `loading`, the current scene's (04 §7); `bg`, whose
/// `bg.pal` is the palette last set (04 §7 ▸ The background's palette).
/// The design does not say whether the others (`line`, `screen`, `tear`,
/// `lag`, …) are, so they are not refused.
const RUN_TIME_BUILTINS: &[&str] = &[
    "held", "pressed", "released", "ticks", "camera", "loading", "bg",
];

/// The remedy for an array rule, which a `var` cannot hold unless it is a
/// fill (03 ▸ Arrays), so the catalog's "make it a var" would fail again.
const RULE_REMEDY: &str = "read only literals, top-level lets and fns over them, or declare a var and fill it with a for loop at run time";

/// The diagnostics of every top-level `let` in `program`.
pub(crate) fn check<'a>(program: &CheckedProgram<'a>, defaults: &Defaults<'a>) -> Vec<Diagnostic> {
    let mut fns = HashMap::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            if item.kind == ItemKind::Fn
                && let Some(name) = item.name()
            {
                fns.insert(
                    name.text,
                    (file, Node::new(item.syntax(), item.source_text())),
                );
            }
        }
    }
    let mut memo = Memo::default();
    let mut out = tables(program, defaults, &fns, &mut memo);
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            let decl = match item.kind {
                ItemKind::Const => "let",
                ItemKind::Var => "var",
                _ => continue,
            };
            let Some(b) = item.binding() else { continue };
            let (Some(name), Some(init)) = (b.name(), b.init()) else {
                continue;
            };
            let label = format!("{decl} {}", name.text);
            out.extend(calls_in_holes(program, file, &label, init.syntax()));
            if item.kind != ItemKind::Const {
                continue;
            }
            let mut walk = Walk {
                program,
                fns: &fns,
                defaults,
                seen: HashSet::new(),
                seen_defaults: HashSet::new(),
                memo: &mut memo,
                cut: false,
            };
            let Some((at, state)) = walk.run_time(file, init.syntax()) else {
                continue;
            };
            let (start, end) = at.range();
            let d = Diagnostic::from_catalog(
                Code::LetNotConstant,
                parse.span(start, end),
                &[("name", name.text), ("state", &state), ("expr", at.text())],
            )
            .expect("08's template for D-LET-NOT-CONSTANT")
            .with_item(format!("let {}", name.text));
            let d = if matches!(init, Expr::Rule(_)) {
                d.with_remedy(RULE_REMEDY)
            } else {
                d
            };
            out.push(d);
        }
    }
    out
}

/// D-TABLE-NOT-CONSTANT at each table with a row whose columns leave out
/// a field whose default reads run-time state, as a top-level `let` may
/// not (review rv108 F3): a table is ROM, built at compile time (03 ▸
/// Tables). Once per table and default, at the column list, the read
/// labeled. A cell holds no construction: a union with a payload is no
/// column's type (D-TABLE-PAYLOAD-UNION).
/// A scene's field is D-SCENE-NOT-CURRENT's, as it is for a `let`.
fn tables<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    fns: &HashMap<&'a str, (usize, Node<'a>)>,
    memo: &mut Memo<'a>,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for parse in program.files {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Table) {
            let Some(name) = item.name() else { continue };
            let Some(sig) = program.symbols.tables.get(name.text) else {
                continue;
            };
            if item.table_rows().is_empty() {
                continue;
            }
            let columns = item.table_columns();
            let at = match (columns.first(), columns.last()) {
                (Some(a), Some(b)) => (a.token.start, b.token.end()),
                _ => (name.token.start, name.token.end()),
            };
            let given: Vec<&str> = columns.iter().map(|c| c.text).collect();
            for i in defaults.left_out_of_record(program, sig.row, &given) {
                let d = &defaults.list[i];
                let mut walk = Walk {
                    program,
                    fns,
                    defaults,
                    seen: HashSet::new(),
                    seen_defaults: HashSet::from([i]),
                    memo,
                    cut: false,
                };
                let Some((read, state)) = walk.run_time(d.file, d.expr) else {
                    continue;
                };
                let field = d.field().unwrap_or_default();
                let column = field.rsplit('.').next().unwrap_or_default();
                let (start, end) = read.range();
                let diag = Diagnostic::from_catalog(
                    Code::TableNotConstant,
                    parse.span(at.0, at.1),
                    &[
                        ("table", name.text),
                        ("field", &field),
                        ("state", &state),
                        ("expr", read.text()),
                        ("column", column),
                    ],
                )
                .expect("08's template for D-TABLE-NOT-CONSTANT")
                .with_label(program.files[d.file].span(start, end), d.describe())
                .with_item(format!("table {}", name.text));
                out.push(diag);
            }
        }
    }
    out
}

/// D-PROC-IN-EXPRESSION's remedy for a proc in a hole of a top-level `let`
/// or `var`, where there is no line before to hoist it to: a top-level
/// `let` there would be evaluated at compile time too.
pub(crate) const TOP_PROC_REMEDY: &str =
    "call it in a proc, keep its result in a var, and name the var in the hole";

/// D-TASK-WITHOUT-AWAIT's remedy there (question 156): no statement stands
/// before a top-level declaration to `await` in.
const TOP_TASK_REMEDY: &str =
    "call it in a task, keep its result in a var, and name the var in the hole";

/// D-PROC-IN-EXPRESSION at each proc call (`rand` included) and
/// D-TASK-WITHOUT-AWAIT at each task call in a hole of the initializer `n`
/// of top-level declaration `label` (`let T`, `var T`), in `file`, by a
/// bare name or qualified (`sequencer.load(1)`), as a body draws them (08
/// ▸ D-PROC-IN-EXPRESSION ▸ Revision 42). The effect analysis finds the
/// calls in holes in bodies; a top-level declaration is no body, and a
/// top-level `let`'s holes are not searched for run-time state (question
/// 154), so these are found here. A task that never waits draws neither,
/// as in a body: its D-TASK-NEVER-WAITS makes it a proc; nor does a proc
/// with no result, whose D-NO-RESULT is its one diagnostic.
fn calls_in_holes<'a>(
    program: &CheckedProgram<'a>,
    file: usize,
    label: &str,
    n: Node<'a>,
) -> Vec<Diagnostic> {
    let parse = &program.files[file];
    let mut out = Vec::new();
    for hole in descendants(n).filter(|d| d.kind() == NodeKind::Hole) {
        let hole_text = {
            let (start, end) = hole.range();
            &parse.source()[start..end]
        };
        for call in descendants(hole).filter(|d| d.kind() == NodeKind::CallExpr) {
            let Some((def, name)) = hole_callee(program, file, call) else {
                continue;
            };
            let (start, end) = call.range();
            let span = parse.span(start, end);
            let d = match def {
                // A proc or task with no result is D-NO-RESULT alone
                // (rulings ▸ Forty-seventh round 1, Forty-eighth round 18).
                Def::Proc | Def::Task
                    if program.expr_types.get(&NodeKey::of(file, call)) == Some(&Ty::Unit) =>
                {
                    continue;
                }
                Def::Proc => Diagnostic::from_catalog(
                    Code::ProcInExpression,
                    span,
                    &[("call", call.text()), ("expr", hole_text), ("local", "v")],
                )
                .expect("08's template for D-PROC-IN-EXPRESSION")
                .with_remedy(TOP_PROC_REMEDY),
                _ => {
                    let waits = program.effects.callable(name);
                    if waits.is_some_and(|e| e.complete && e.waits == Waits::Never) {
                        continue;
                    }
                    let mut d = Diagnostic::from_catalog(
                        Code::TaskWithoutAwait,
                        span,
                        &[("task", name), ("call", call.text())],
                    )
                    .expect("08's template for D-TASK-WITHOUT-AWAIT");
                    d.message
                        .push_str("; not fixable: await cannot stand inside an expression");
                    d.with_remedy(TOP_TASK_REMEDY)
                }
            };
            out.push(d.with_item(label.to_owned()));
        }
    }
    out
}

/// What call `call` calls when it is a proc (`rand` included) or a task,
/// bare or a member of an embedded std module, and its name as the effect
/// facts key it (`sequencer.load`).
pub(crate) fn hole_callee<'a>(
    program: &CheckedProgram<'a>,
    file: usize,
    call: Node<'a>,
) -> Option<(Def, &'a str)> {
    let callee = call.children().next()?;
    match callee.kind() {
        NodeKind::NameRef => {
            let text = callee.text();
            match program.resolutions.get(&NodeKey::of(file, callee)) {
                Some(Resolution::Item(def @ (Def::Proc | Def::Task))) => Some((*def, text)),
                _ if text == "rand" && program.symbols.def(text).is_none() => {
                    Some((Def::Proc, "rand"))
                }
                _ => None,
            }
        }
        NodeKind::FieldExpr => {
            if stream_rand(program, callee).is_some() {
                return Some((Def::Proc, "rand"));
            }
            let base = callee.children().next()?;
            let member = callee.words().next()?;
            if base.kind() != NodeKind::NameRef {
                return None;
            }
            match program.symbols.std_member(base.text(), member.text)? {
                (q, def @ (Def::Proc | Def::Task)) => Some((def, q)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The stream `callee` draws from when it is `bag.rand`, `bag` an `rng`
/// (04 ▸ 6, `rand` streams): `rand` on another stream, so a proc call.
fn stream_rand<'a>(program: &CheckedProgram<'a>, callee: Node<'a>) -> Option<&'a str> {
    if callee.kind() != NodeKind::FieldExpr || callee.words().next()?.text != "rand" {
        return None;
    }
    let base = callee.children().next()?;
    let text = base.text();
    (base.kind() == NodeKind::NameRef && program.symbols.def(text) == Some(Def::Rng))
        .then_some(text)
}

/// `n` and every node under it, in source order.
pub(crate) fn descendants<'n>(n: Node<'n>) -> impl Iterator<Item = Node<'n>> {
    let source = n.source;
    n.node
        .descendants()
        .into_iter()
        .map(move |d| Node::new(d, source))
}

/// One `let`'s search for run-time state.
struct Walk<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    /// Each `fn` the program declares: its file and item.
    fns: &'p HashMap<&'a str, (usize, Node<'a>)>,
    defaults: &'p Defaults<'a>,
    /// The `fn`s whose bodies were searched, so a recursion (D-RECURSION)
    /// ends.
    seen: HashSet<&'a str>,
    /// The defaults searched, each once.
    seen_defaults: HashSet<usize>,
    /// What each `fn` body and default searched for any `let` found.
    memo: &'p mut Memo<'a>,
    /// Whether the search under way met a body already searched in this
    /// walk and not memoized: one still being searched, on a cycle, or one
    /// whose own search met such a body. What it reads is then known only
    /// in part, so it is not memoized (review rv111 F1: a partial answer
    /// stored for every later `let` made the verdict depend on the
    /// declaration order).
    cut: bool,
}

/// The first run-time state each `fn` body and default reads, found once
/// for every `let` and table (review rv108 F1's shape: a search per `let`
/// re-read a `fn` every `let` calls). Within a cycle, refused beside as
/// D-RECURSION, a body met again while it is searched counts as reading
/// nothing in that walk, and the bodies whose search met it are not
/// memoized.
#[derive(Default)]
struct Memo<'a> {
    fns: HashMap<&'a str, Option<String>>,
    defaults: HashMap<usize, Option<String>>,
}

impl<'a> Walk<'_, 'a> {
    /// The first name or call under `n` that reads run-time state, and what
    /// it reads.
    fn run_time<'n>(&mut self, file: usize, n: Node<'n>) -> Option<(Node<'n>, String)> {
        let program = self.program;
        let resolution = |n: Node<'_>| program.resolutions.get(&NodeKey::of(file, n));
        match n.kind() {
            // A template's holes are read where it is shown, not where it
            // is stored (03 ▸ Templates; question 154); a proc or a task
            // in one is reported by [`calls_in_holes`] (question 156).
            NodeKind::Hole => return None,
            NodeKind::NameRef => {
                let text = n.text();
                return match resolution(n)? {
                    Resolution::Item(Def::Var) => Some((n, format!("var {text}"))),
                    Resolution::Builtin if RUN_TIME_BUILTINS.contains(&text) => {
                        Some((n, text.to_owned()))
                    }
                    _ => None,
                };
            }
            NodeKind::CallExpr => {
                if let Some(callee) = n
                    .children()
                    .next()
                    .filter(|c| c.kind() == NodeKind::NameRef)
                {
                    let text = callee.text();
                    let state = match resolution(callee) {
                        Some(Resolution::Item(Def::Proc)) => Some(format!("proc {text}")),
                        Some(Resolution::Item(Def::Task)) => Some(format!("task {text}")),
                        Some(Resolution::Item(Def::Fn)) => {
                            fn_reads(program, text).or_else(|| self.fn_body(text))
                        }
                        _ if text == "rand" && program.symbols.def(text).is_none() => {
                            Some("proc rand".into())
                        }
                        _ => None,
                    };
                    if let Some(state) = state {
                        return Some((n, state));
                    }
                }
                if let Some(stream) = n.children().next().and_then(|c| stream_rand(program, c)) {
                    return Some((n, format!("rng {stream}")));
                }
                if let Some(state) = self.left_out(file, n) {
                    return Some((n, state));
                }
            }
            // A payload variant written bare is a construction too.
            NodeKind::ImplicitMember | NodeKind::FieldExpr => {
                if let Some(state) = self.left_out(file, n) {
                    return Some((n, state));
                }
            }
            _ => {}
        }
        n.children().find_map(|c| self.run_time(file, c))
    }

    /// The first run-time state a default that call or construction `n`
    /// leaves out reads, each default searched once.
    fn left_out(&mut self, file: usize, n: Node<'_>) -> Option<String> {
        let program = self.program;
        let defaults = self.defaults;
        for i in defaults.left_out(program, file, n) {
            if let Some(found) = self.memo.defaults.get(&i) {
                match found {
                    Some(state) => return Some(state.clone()),
                    None => continue,
                }
            }
            if !self.seen_defaults.insert(i) {
                self.cut = true;
                continue;
            }
            let d = &defaults.list[i];
            let outer = std::mem::take(&mut self.cut);
            let found = self.run_time(d.file, d.expr).map(|(_, state)| state);
            if !self.cut {
                self.memo.defaults.insert(i, found.clone());
            }
            self.cut |= outer;
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// The first run-time state the body of `fn` `name` reads that its
    /// effect facts do not give: a run-time built-in, its callees' included.
    fn fn_body(&mut self, name: &str) -> Option<String> {
        let (&key, &(file, item)) = self.fns.get_key_value(name)?;
        if let Some(found) = self.memo.fns.get(key) {
            return found.clone();
        }
        if !self.seen.insert(key) {
            self.cut = true;
            return None;
        }
        let outer = std::mem::take(&mut self.cut);
        let found = self.run_time(file, item).map(|(_, state)| state);
        if !self.cut {
            self.memo.fns.insert(key, found.clone());
        }
        self.cut |= outer;
        found
    }
}

/// The first run-time state `fn` `name` reads, its callees' reads included,
/// as the effect facts give them.
fn fn_reads(program: &CheckedProgram<'_>, name: &str) -> Option<String> {
    let effects = program.effects.callable(name)?;
    effects.reads.iter().find_map(|t| match t {
        Target::Global(g) if program.symbols.def(g) == Some(Def::Var) => Some(format!("var {g}")),
        // A scene's field is D-SCENE-NOT-CURRENT's, which follows the same
        // calls (question 523), as it is when the `let` names it itself.
        Target::Field { owner, .. } if program.symbols.scenes.contains_key(owner.as_str()) => None,
        Target::Field { .. } | Target::ProtocolField { .. } => Some(format!("field {t}")),
        Target::Device(_) => Some(t.to_string()),
        _ => None,
    })
}
