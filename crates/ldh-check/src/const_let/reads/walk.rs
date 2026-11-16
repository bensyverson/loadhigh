//! What each node of a body reads or calls, read in a [`Mode`], as
//! scene_current_steps.rs reads a body for the scene fields it names.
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
//! in a hole (08 ▸ D-LET-NOT-CONSTANT ▸ Revision 450; shown_params.rs). A
//! proc or a task in a hole is reported by const_let.rs ▸ calls_in_holes
//! (question 156).

use std::collections::HashSet;

use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use super::{Body, Event, Reads};
use crate::const_let::{RUN_TIME_BUILTINS, fn_reads, stream_rand};
use crate::holds_text::holds_no_text;
use crate::program::{NodeKey, Resolution};
use crate::shown_params::ShownArgs;
use crate::start_reach::Of;
use crate::symbols::Def;

/// How a walk reads the nodes it meets.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mode {
    /// What runs when a top-level `let` or a default is evaluated: outside
    /// its holes; a read of a stored template copies it. An argument
    /// passed to a parameter its `fn` shows is read as a body: the `fn`
    /// copies the text it holds as it runs (shown_params.rs).
    Run,
    /// A `fn`'s body: everything counts, its holes and the stored
    /// templates it reads included, a construction's defaults both what
    /// they run and the templates they hold.
    Body,
    /// What a stored template reads when shown: inside its holes as a
    /// body, and outside them only the stored templates it copies and the
    /// templates its constructions' left-out defaults hold.
    Shown,
}

/// A source range, `(start, end)`.
type Range = (usize, usize);

impl<'a> Reads<'_, 'a> {
    /// What each node under `n`, in `file`, reads or calls in `mode`, in
    /// source order.
    pub(super) fn events(
        &self,
        file: usize,
        n: Node<'a>,
        mode: Mode,
    ) -> Vec<(Node<'a>, Event<'a>)> {
        let mut out = Vec::new();
        // The bases of field reads and subscripts whose value holds no
        // text, so cannot show a stored template: `r` in `r.n`.
        let mut quiet: HashSet<Range> = HashSet::new();
        // A table read through a row's label, `lines.A`: its base is that
        // row.
        let mut row_base: Option<Range> = None;
        // The arguments met in [`Mode::Run`] that the `fn` they are passed
        // to shows: read as a body, since it copies their text as it runs
        // (shown_params.rs). The walk meets the nodes in source order.
        let mut args = ShownArgs::default();
        let mut stack = vec![(n, false)];
        while let Some((n, outer)) = stack.pop() {
            let mode = if args.inside(n.range().0) {
                Mode::Body
            } else {
                mode
            };
            let shows = mode != Mode::Run;
            let in_hole = outer || n.kind() == NodeKind::Hole;
            if in_hole && mode == Mode::Run {
                continue;
            }
            if mode == Mode::Run {
                args.push(self.shown.args(self.program, file, n));
            }
            // Whether the node runs where this body runs: not one a stored
            // template holds outside its holes.
            let live = mode != Mode::Shown || in_hole;
            match n.kind() {
                NodeKind::NameRef => {
                    if live && let Some(state) = self.name(file, n) {
                        out.push((n, Event::Reads(state)));
                    }
                    if shows && !quiet.contains(&n.range()) {
                        self.stored_name(file, n, row_base, &mut out);
                    }
                    continue;
                }
                NodeKind::CallExpr => {
                    if live && let Some(event) = self.call(file, n) {
                        out.push((n, event));
                    }
                    self.left_out(file, n, live, shows, &mut out);
                }
                // A payload variant written bare is a construction too.
                NodeKind::ImplicitMember => self.left_out(file, n, live, shows, &mut out),
                NodeKind::FieldExpr | NodeKind::IndexExpr => {
                    if n.kind() == NodeKind::FieldExpr {
                        self.left_out(file, n, live, shows, &mut out);
                    }
                    if shows {
                        let at = n.range();
                        if (quiet.contains(&at) || holds_no_text(self.program, file, n))
                            && let Some(base) = n.children().next()
                        {
                            quiet.insert(base.range());
                        }
                        if !quiet.contains(&at)
                            && let Some((base, row)) = self.labeled_row(file, n)
                        {
                            row_base = Some(base);
                            out.push((n, Event::Calls(row)));
                        }
                    }
                }
                _ => {}
            }
            let start = stack.len();
            stack.extend(n.children().map(|c| (c, in_hole)));
            stack[start..].reverse();
        }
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

    /// The stored templates name `n` reads: a top-level `let`'s, or every
    /// row of a table read by its name alone (not the base of `lines.A`,
    /// at `row_base`). A `var`'s read is run-time state itself.
    fn stored_name(
        &self,
        file: usize,
        n: Node<'a>,
        row_base: Option<Range>,
        out: &mut Vec<(Node<'a>, Event<'a>)>,
    ) {
        let name = n.text().trim();
        match self.program.resolutions.get(&NodeKey::of(file, n)) {
            Some(Resolution::Item(Def::Const)) => {
                if let Some((&key, _)) = self.stored.get_key_value(name) {
                    out.push((n, Event::Calls(Body::Stored(key))));
                }
            }
            Some(Resolution::Item(Def::Table)) if row_base != Some(n.range()) => {
                if let Some((&key, rows)) = self.rows.get_key_value(name) {
                    for k in 0..rows.rows.len() {
                        out.push((n, Event::Calls(Body::Row(key, k))));
                    }
                }
            }
            _ => {}
        }
    }

    /// The row field read `n` names through its label (`lines.A`), and
    /// its base's range.
    fn labeled_row(&self, file: usize, n: Node<'a>) -> Option<(Range, Body<'a>)> {
        if n.kind() != NodeKind::FieldExpr {
            return None;
        }
        let base = n.children().next()?;
        let res = self.program.resolutions.get(&NodeKey::of(file, base));
        if base.kind() != NodeKind::NameRef || res != Some(&Resolution::Item(Def::Table)) {
            return None;
        }
        let member = n.words().last().map(|w| w.text);
        let (&key, rows) = self.rows.get_key_value(base.text().trim())?;
        let k = rows
            .rows
            .iter()
            .position(|(l, _)| l.is_some() && *l == member)?;
        Some((base.range(), Body::Row(key, k)))
    }

    /// What call `n` reads by what it calls: a proc, a task, a `fn` by
    /// its effect facts or else its body, `rand` on any stream.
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
                _ => {}
            }
        }
        stream_rand(program, head).map(|stream| Event::Reads(format!("rng {stream}")))
    }

    /// Each default the call or construction `n` leaves out: what it runs
    /// where `n` runs (`live`), and the template a record's or payload's
    /// holds where `n`'s value can be shown (`shows`).
    fn left_out(
        &self,
        file: usize,
        n: Node<'a>,
        live: bool,
        shows: bool,
        out: &mut Vec<(Node<'a>, Event<'a>)>,
    ) {
        for i in self.defaults.left_out(self.program, file, n) {
            if live {
                out.push((n, Event::Calls(Body::Default(i))));
            }
            if shows && !matches!(self.defaults.list[i].of, Of::Param { .. }) {
                out.push((n, Event::Calls(Body::Shown(i))));
            }
        }
    }
}
