//! D-LET-NOT-CONSTANT: every top-level `let` is evaluated at compile time
//! (03 ▸ Inference; rulings ▸ Thirty-third round 1, for an array rule in
//! one), so its initializer may not read run-time state: a `var`, a field,
//! a built-in the runtime keeps ([`RUN_TIME_BUILTINS`]), what a device
//! holds (a built-in call that reads one, `ink_at` or `has_save`, as its
//! effects name it: effects/facts.rs ▸ builtin_reads), or a proc's or
//! task's result. A `fn` it calls is judged by the
//! reads its effect facts give, which is why this runs after the effect
//! analysis, and by the run-time built-ins its body reads, its callees'
//! included, which the effect facts leave out since none changes within a
//! tick (effects/storage.rs ▸ builtin_read). The `let`'s own holes are not
//! searched: a stored template reads them where it is shown (question 154);
//! but a `fn` it calls that reads a stored template (a `let`'s, a table
//! row's, a default's), to show or only to copy it, reads its holes then
//! (08 ▸ D-LET-NOT-CONSTANT ▸ Revision 425; const_let/reads/walk.rs).
//! A scene's field, named or read by a `fn`, is D-SCENE-NOT-CURRENT's
//! (question 523; review rv104 F3). A construction's left-out fields'
//! defaults, and a call's left-out parameters' defaults, are evaluated
//! with it, so their reads count at the construction or call (question
//! 558 (b); start_reach.rs), there and in the `fn` bodies searched.
//! Reported once per `let`, at the
//! first such name or call. A trap during the evaluation is the evaluator's
//! to report (the interpreter's and the backend's). Each `fn` body and
//! default is searched once for every `let` and table (const_let/reads.rs).

mod reads;

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Expr, ItemKind, Node};

use crate::effects::{Target, Waits};
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::shown_params::ShownParams;
use crate::start_reach::Defaults;
use crate::symbols::Def;
use crate::ty::Ty;
use reads::Reads;

/// The built-in values that are run-time state, so a top-level `let` may not
/// read them: the buttons (03 ▸ Arrays names "a button"), sampled each tick,
/// and the tick count (04 ▸ 3); the camera, which the trace compares as
/// state (06 ▸ Trace); `loading`, the current scene's (04 §7). Not `bg`:
/// a read of `bg.pal` is D-PALETTE-WRITE-ONLY wherever it stands (rulings
/// ▸ Hundred-twenty-sixth round 1), one fault with one error.
/// The design does not say whether the others (`line`, `screen`, `tear`,
/// `lag`, …) are, so they are not refused.
const RUN_TIME_BUILTINS: &[&str] = &["held", "pressed", "released", "ticks", "camera", "loading"];

/// The remedy for an array rule, which a `var` cannot hold unless it is a
/// fill (03 ▸ Arrays), so the catalog's "make it a var" would fail again.
const RULE_REMEDY: &str = "read only literals, top-level lets and fns over them, or declare a var and fill it with a for loop at run time";

/// The diagnostics of every top-level `let` in `program`.
pub(crate) fn check<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    shown: &ShownParams<'a>,
) -> Vec<Diagnostic> {
    // Each `fn`'s body, not its parameters' defaults, which a call runs
    // only when it leaves the parameter out (review rv130 F2).
    let mut fns = HashMap::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            if item.kind == ItemKind::Fn
                && let Some(name) = item.name()
                && let Some(body) = item.callable().and_then(|c| c.body())
            {
                fns.insert(name.text, (file, body.0));
            }
        }
    }
    let mut reads = Reads::new(program, &fns, defaults, shown);
    let mut out = tables(program, defaults, &mut reads);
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
            let Some((at, state)) = reads.first(file, init.syntax()) else {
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
            out.push(as_var(program, file, &item, &b, d));
        }
    }
    out
}

/// `d` with the suggestion that makes the `let` of `item` a `var`, with
/// the initializer's type written where the `let` names none and the type
/// is one a declaration spells (diagnostics audit ▸ Part 1): the value is
/// then computed at power-on, so a suggestion.
fn as_var(
    program: &CheckedProgram<'_>,
    file: usize,
    item: &ldh_syntax::ast::Item<'_>,
    b: &ldh_syntax::ast::Binding<'_>,
    d: Diagnostic,
) -> Diagnostic {
    let parse = &program.files[file];
    let Some(word) = item.item_words().into_iter().find(|w| w.text == "let") else {
        return d;
    };
    let (Some(name), Some(init)) = (b.name(), b.init()) else {
        return d;
    };
    let ty = if b.ty().is_some() {
        None
    } else {
        match program.expr_types.get(&NodeKey::of(file, init.syntax())) {
            Some(t) if spelled(t) => Some(t.to_string()),
            _ => return d,
        }
    };
    let at = word.token.start;
    let Ok(mut out) = d
        .clone()
        .with_suggestion(parse.span(at, at + 3), "let", "var")
    else {
        return d;
    };
    if let Some(ty) = ty {
        let end = name.token.end();
        match out
            .clone()
            .with_suggestion(parse.span(end, end), "", format!(": {ty}"))
        {
            Ok(o) => out = o,
            Err(_) => return d,
        }
    }
    out
}

/// Whether a declaration can write `t` as `Display` spells it.
fn spelled(t: &Ty) -> bool {
    match t {
        Ty::Bool | Ty::Int(_) | Ty::Fx | Ty::FixedLit | Ty::Px | Ty::V2 | Ty::Vel2 | Ty::Text => {
            true
        }
        Ty::Enum(_) | Ty::Union(_) | Ty::Record(_) => true,
        Ty::Optional(t) => spelled(t),
        _ => false,
    }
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
    reads: &mut Reads<'_, 'a>,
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
                let Some((read, state)) = reads.first(d.file, d.expr) else {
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

/// The first run-time state `fn` `name` reads, its callees' reads included,
/// as the effect facts give them.
fn fn_reads(program: &CheckedProgram<'_>, name: &str) -> Option<String> {
    let effects = program.effects.callable(name)?;
    effects.reads().find_map(|t| match t {
        Target::Global(g) if program.symbols.def(g) == Some(Def::Var) => Some(format!("var {g}")),
        // A scene's field is D-SCENE-NOT-CURRENT's, which follows the same
        // calls (question 523), as it is when the `let` names it itself.
        Target::Field { owner, .. } if program.symbols.scenes.contains_key(owner.as_str()) => None,
        Target::Field { .. } | Target::ProtocolField { .. } => Some(format!("field {t}")),
        Target::Device(_) => Some(t.to_string()),
        _ => None,
    })
}
