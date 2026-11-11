//! D-LET-NOT-CONSTANT: every top-level `let` is evaluated at compile time
//! (03 ▸ Inference; rulings ▸ Thirty-third round 1, for an array rule in
//! one), so its initializer may not read run-time state: a `var`, a field,
//! a built-in the runtime keeps ([`RUN_TIME_BUILTINS`]), what a device
//! holds, or a proc's or task's result. A `fn` it calls is judged by the
//! reads its effect facts give, which is why this runs after the effect
//! analysis, and by the run-time built-ins its body reads, its callees'
//! included, which the effect facts leave out since none changes within a
//! tick (effects/storage.rs ▸ builtin_read). Reported once per `let`, at the
//! first such name or call. A trap during the evaluation is the evaluator's
//! to report (the interpreter's and the backend's).

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Expr, ItemKind, Node};

use crate::effects::Target;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;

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
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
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
            let mut walk = Walk {
                program,
                fns: &fns,
                seen: HashSet::new(),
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

/// One `let`'s search for run-time state.
struct Walk<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    /// Each `fn` the program declares: its file and item.
    fns: &'p HashMap<&'a str, (usize, Node<'a>)>,
    /// The `fn`s whose bodies were searched, so a recursion (D-RECURSION)
    /// ends.
    seen: HashSet<&'a str>,
}

impl<'a> Walk<'_, 'a> {
    /// The first name or call under `n` that reads run-time state, and what
    /// it reads.
    fn run_time<'n>(&mut self, file: usize, n: Node<'n>) -> Option<(Node<'n>, String)> {
        let program = self.program;
        let resolution = |n: Node<'_>| program.resolutions.get(&NodeKey::of(file, n));
        match n.kind() {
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
            }
            _ => {}
        }
        n.children().find_map(|c| self.run_time(file, c))
    }

    /// The first run-time state the body of `fn` `name` reads that its
    /// effect facts do not give: a run-time built-in, its callees' included.
    fn fn_body(&mut self, name: &str) -> Option<String> {
        let (&key, &(file, item)) = self.fns.get_key_value(name)?;
        if !self.seen.insert(key) {
            return None;
        }
        self.run_time(file, item).map(|(_, state)| state)
    }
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
