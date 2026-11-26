//! What each node of a body reads or calls, read in a [`Mode`]
//! (template_walk.rs, which D-SCENE-NOT-CURRENT and D-VAR-NOT-STARTED
//! share).
//!
//! A stored template's holes are read where it is shown, not where it is
//! stored (03 ▸ Templates; question 154), so a top-level `let`'s own holes
//! are not searched; but a `fn` the `let` calls that reads a stored
//! template, a top-level `let`'s, a table row's or a default's a `let`
//! holds, reads its holes at compile time, whether it shows the template
//! in its own or only copies it, since the checker does not follow the
//! copy (as 03 ▸ Naming a scene's field, Revision 208, has it for a
//! scene's field), unless what it reads holds no text (Revision 213). So
//! does a `let` or a default that passes one to a parameter the `fn` shows
//! in a hole, or leaves out such a parameter whose default holds one (08
//! ▸ D-LET-NOT-CONSTANT ▸ Revisions 450 and 480; shown_params.rs); a body
//! that leaves out a `fn`'s text default reads it whether or not the `fn`
//! shows it (Revision 543, question 726 (a)). A
//! proc or a task in a hole is reported by const_let.rs ▸ calls_in_holes
//! (question 156).

use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use super::{Body, Event, Reads};
use crate::const_let::{RUN_TIME_BUILTINS, fn_reads, stream_rand};
use crate::effects::{Device, Target, builtin_reads};
use crate::program::{NodeKey, Resolution};
use crate::symbols::Def;
use crate::ty::{AssetKind, Ty};

use crate::template_walk::{Layer, Mode, Stored, Walker};

impl<'a> Reads<'_, 'a> {
    /// What each node under `n`, in `file`, reads or calls in `mode`, in
    /// source order.
    pub(super) fn events(
        &self,
        file: usize,
        n: Node<'a>,
        mode: Mode,
    ) -> Vec<(Node<'a>, Event<'a>)> {
        let walker = Walker {
            program: self.program,
            defaults: self.defaults,
            shown: self.shown,
        };
        let has_row = |table: &str, label: &str| {
            self.rows
                .get(table)
                .is_some_and(|r| r.labels.contains_key(label))
        };
        let mut out = Vec::new();
        walker.walk(file, n, mode, has_row, |m| {
            let n = m.node;
            match n.kind() {
                NodeKind::NameRef if m.live => {
                    if let Some(state) = self.name(file, n) {
                        out.push((n, Event::Reads(state)));
                    }
                }
                NodeKind::CallExpr if m.live => {
                    if let Some(event) = self.call(file, n) {
                        out.push((n, event));
                    }
                }
                NodeKind::FieldExpr if m.live => {
                    if let Some(state) = self.canvas_pending(file, n) {
                        out.push((n, Event::Reads(state)));
                    }
                }
                _ => {}
            }
            for (i, layer) in m.defaults {
                let body = match layer {
                    Layer::Run => Body::Default(i),
                    Layer::Shown => Body::Shown(i),
                    Layer::Passed => Body::Passed(i),
                };
                out.push((n, Event::Calls(body)));
            }
            match m.stored {
                // A `var`'s read is run-time state itself.
                Some(Stored::Global(name, Def::Const)) => {
                    if let Some((&key, _)) = self.stored.get_key_value(name) {
                        out.push((n, Event::Calls(Body::Stored(key))));
                    }
                }
                // Every row, through the table's one body (review rv133
                // F2).
                Some(Stored::Rows(table)) => {
                    if let Some((&key, _)) = self.rows.get_key_value(table) {
                        out.push((n, Event::Calls(Body::Table(key))));
                    }
                }
                Some(Stored::Row(table, label)) => {
                    if let Some((&key, rows)) = self.rows.get_key_value(table)
                        && let Some(&k) = rows.labels.get(label)
                    {
                        out.push((n, Event::Calls(Body::Row(key, k))));
                    }
                }
                _ => {}
            }
        });
        out
    }

    /// What name `n` reads, when it is run-time state: a `var`, a built-in
    /// the runtime keeps, or which actors are live and in which slots,
    /// read through a kind's name (`P.hp`, a single kind's actor `P`), as
    /// the effect facts read it (effects/storage.rs ▸ def_read). A pool's
    /// name bound whole is D-POOL-TYPE-PLACE's (one diagnostic per cause).
    fn name(&self, file: usize, n: Node<'a>) -> Option<String> {
        let text = n.text();
        match self.program.resolutions.get(&NodeKey::of(file, n))? {
            Resolution::Item(Def::Var) => Some(format!("var {text}")),
            Resolution::Item(Def::Kind) => Some("actor slots".into()),
            Resolution::Builtin if RUN_TIME_BUILTINS.contains(&text) => Some(text.to_owned()),
            _ => None,
        }
    }

    /// What field read `n` reads when it is a canvas's `pending`, the
    /// dirty bits the trickle clears, which a canvas handle or its name
    /// reads alike; a side is a constant (04 §7 ▸ Canvases).
    fn canvas_pending(&self, file: usize, n: Node<'a>) -> Option<String> {
        let base = n.children().next()?;
        let field = n.words().last()?;
        let key = NodeKey::of(file, base);
        let named = matches!(
            self.program.resolutions.get(&key),
            Some(Resolution::Item(Def::Asset(AssetKind::Canvas)))
        );
        let held = self.program.expr_types.get(&key) == Some(&Ty::Asset(AssetKind::Canvas));
        (field.text == "pending" && (named || held))
            .then(|| Target::Device(Device::Canvas).to_string())
    }

    /// What call `n` reads by what it calls: a proc, a task, a `fn` by
    /// its effect facts or else its body, `rand` on any stream, a built-in
    /// that reads run-time state.
    fn call(&self, file: usize, n: Node<'a>) -> Option<Event<'a>> {
        let program = self.program;
        let head = n.children().next()?;
        if head.kind() == NodeKind::NameRef {
            let text = head.text();
            let reads = |state: String| Some(Event::Reads(state));
            match program.resolutions.get(&NodeKey::of(file, head)) {
                Some(Resolution::Item(Def::Proc)) => return reads(format!("proc {text}")),
                Some(Resolution::Item(Def::Task)) => return reads(format!("task {text}")),
                Some(Resolution::Item(Def::Fn)) => {
                    if let Some(state) = fn_reads(program, text) {
                        return reads(state);
                    }
                    if let Some((&key, _)) = self.fns.get_key_value(text) {
                        return Some(Event::Calls(Body::Fn(key)));
                    }
                }
                _ if text == "rand" && program.symbols.def(text).is_none() => {
                    return reads("proc rand".into());
                }
                // A built-in that reads run-time state, named as the
                // effect facts name it through a `fn` (review rv262 F3).
                Some(Resolution::Builtin) => {
                    if let Some(&d) = builtin_reads(text).first() {
                        return reads(Target::Device(d).to_string());
                    }
                }
                _ => {}
            }
        }
        stream_rand(program, head).map(|stream| Event::Reads(format!("rng {stream}")))
    }
}
