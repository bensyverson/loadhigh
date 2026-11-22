//! The task calls a start outside every trail reaches through a record's
//! or payload's default, for D-TASK-NEVER-WAITS's conversion (leaf
//! `6na0mV`): decl_calls.rs's walk of the same starts, for a task where
//! that file's looks for a proc.

use std::collections::HashMap;

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{ItemKind, Node};

use super::{Call, Place, StartCalls, off_trail_place, reached, values};
use crate::const_let::{descendants, hole_callee};
use crate::global_writes::Writes;
use crate::program::CheckedProgram;
use crate::shown_params::ShownParams;
use crate::start_reach::{Defaults, Of};
use crate::start_walk::{Body, Reach};
use crate::symbols::Def;

/// Each call of a task in a record's or payload's default that a start
/// outside every trail reaches (a top-level `var`'s, a scene's map index,
/// a legend spawn's argument, a band), by its file and range, with the
/// first such start in source order (`var g's start`, `scene S's map
/// index`). A proc there is D-PROC-IN-EXPRESSION even as the default's
/// whole value, so D-TASK-NEVER-WAITS withholds its `task` → `proc`
/// conversion for these (effects/never_waits.rs; leaf `6na0mV`), which the
/// effect pass, walking bodies, cannot see. The start walk is built only
/// when some such default calls a task.
pub(crate) fn start_task_calls(program: &CheckedProgram<'_>) -> HashMap<Call, String> {
    let mut out = HashMap::new();
    let task_call = |file: usize, n: Node<'_>| {
        n.kind() == NodeKind::CallExpr
            && matches!(hole_callee(program, file, n), Some((Def::Task, _)))
    };
    let defaults = Defaults::collect(program);
    let in_record = |of: &Of<'_>| !matches!(of, Of::Param { .. });
    if !defaults
        .list
        .iter()
        .any(|d| in_record(&d.of) && descendants(d.expr).any(|n| task_call(d.file, n)))
    {
        return out;
    }
    let shown = ShownParams::new(program);
    let writes = Writes::collect(program, &defaults, &shown);
    let reach = Reach::collect(program, &defaults, &shown, &writes);
    let own = reach.own(|body, file, node| {
        let Body::Default(i) = body else { return None };
        (in_record(&defaults.list[i].of) && task_call(file, node)).then(|| (file, node.range()))
    });
    let any = reach.reachable_max(|i| (!own[i].is_empty()).then_some(()));
    let mut calls: StartCalls<'_> = (own, any, reach.visits());
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            for (_, value, place) in values(&item) {
                if matches!(place, Place::Band | Place::MapIndex | Place::Legend) {
                    let roots = reach.expr_roots(file, value);
                    for (_, key, _) in reached(&reach, &mut calls, roots) {
                        out.entry(key)
                            .or_insert_with(|| off_trail_place(&item, place));
                    }
                }
            }
            if item.kind == ItemKind::Var
                && let Some(var) = item.binding().and_then(|b| b.name()).map(|n| n.text)
            {
                for (_, key, _) in reached(&reach, &mut calls, reach.roots(file, &item)) {
                    out.entry(key)
                        .or_insert_with(|| format!("var {var}'s start"));
                }
            }
        }
    }
    out
}
