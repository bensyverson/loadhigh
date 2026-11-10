//! D-LET-NOT-CONSTANT: every top-level `let` is evaluated at compile time
//! (03 ▸ Inference; rulings ▸ Thirty-third round 1, for an array rule in
//! one), so its initializer may not read run-time state: a `var`, a field,
//! what a device holds, or a proc's or task's result. A `fn` it calls is
//! judged by the reads its effect facts give, which is why this runs after
//! the effect analysis. Reported once per `let`, at the first such name or
//! call. A trap during the evaluation is the evaluator's to report (the
//! interpreter's and the backend's).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{ItemKind, Node};

use crate::effects::Target;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;

/// The diagnostics of every top-level `let` in `program`.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            if item.kind != ItemKind::Const {
                continue;
            }
            let Some(b) = item.binding() else { continue };
            let (Some(name), Some(init)) = (b.name(), b.init()) else {
                continue;
            };
            let Some((at, state)) = run_time(program, file, init.syntax()) else {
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
            out.push(d);
        }
    }
    out
}

/// The first name or call under `n` that reads run-time state, and what it
/// reads.
fn run_time<'a>(
    program: &CheckedProgram<'_>,
    file: usize,
    n: Node<'a>,
) -> Option<(Node<'a>, String)> {
    let resolution = |n: Node<'_>| program.resolutions.get(&NodeKey::of(file, n));
    match n.kind() {
        NodeKind::NameRef => {
            return match resolution(n)? {
                Resolution::Item(Def::Var) => Some((n, format!("var {}", n.text()))),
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
                    Some(Resolution::Item(Def::Fn)) => fn_reads(program, text),
                    _ if text == "rand" && program.symbols.def(text).is_none() => {
                        Some("proc rand".into())
                    }
                    _ => None,
                };
                if let Some(state) = state {
                    return Some((n, state));
                }
            }
        }
        _ => {}
    }
    n.children().find_map(|c| run_time(program, file, c))
}

/// The first run-time state `fn` `name` reads, its callees' reads included,
/// as the effect facts give them.
fn fn_reads(program: &CheckedProgram<'_>, name: &str) -> Option<String> {
    let effects = program.effects.callable(name)?;
    effects.reads.iter().find_map(|t| match t {
        Target::Global(g) if program.symbols.def(g) == Some(Def::Var) => Some(format!("var {g}")),
        Target::Field { .. } | Target::ProtocolField { .. } => Some(format!("field {t}")),
        Target::Device(_) => Some(t.to_string()),
        _ => None,
    })
}
