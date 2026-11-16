//! How a body's nodes are read in a [`Mode`], for the three rules that
//! follow a stored template to where its holes are read:
//! D-LET-NOT-CONSTANT (const_let/reads/walk.rs), D-SCENE-NOT-CURRENT
//! (scene_current_steps.rs) and D-VAR-NOT-STARTED (start_walk.rs). Each
//! takes what it needs from the nodes met: which run where the body runs,
//! the defaults each leaves out and in which layer, and the stored
//! template each reads.
//!
//! A stored template's holes are read where it is shown, not where it is
//! stored (03 ▸ Templates; Revision 206), so what runs at a top-level
//! initializer or a default passes over its holes, and a read of a stored
//! template there stores it again. A body reads the holes of each stored
//! template it reads, a top-level `var`'s or `let`'s or a table row's,
//! whether it shows the template in a hole of its own or only copies it,
//! since the checker does not follow the copy (03 ▸ Naming a scene's
//! field, Revision 208; question 578), unless what it reads holds no text
//! (Revision 213). An argument passed to a parameter its `fn` shows in a
//! hole is read as a body, since the `fn` copies the glyphs of the text it
//! holds as it runs (03 Revision 300; shown_params.rs), and so is the
//! default of such a parameter left out (review rv130 F2). A body that
//! leaves out a `fn`'s text default reads it as a shown argument whether
//! or not the `fn` shows the parameter, since what the `fn` returns or
//! writes through an `inout` parameter may hold it, and the checker does
//! not follow it there (rulings ▸ Ninety-sixth round 5, question 726
//! (a)); a top-level initializer that leaves one out stores what the
//! `fn` gives again, so its stored template holds the default too.

use std::collections::HashSet;

use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use crate::holds_text::{holds_no_text, type_holds_no_text};
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::shown_params::{ShownArgs, ShownParams};
use crate::start_reach::{Defaults, Of};
use crate::symbols::Def;

/// A source range, `(start, end)`.
type Range = (usize, usize);

/// How a walk reads the nodes it meets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    /// What runs when a top-level initializer or a default is evaluated:
    /// outside its holes, a construction's defaults' first layer; a read
    /// of a stored template copies it. An argument passed to a parameter
    /// its `fn` shows is read as a body.
    Run,
    /// A body: everything counts, its holes and the stored templates it
    /// reads included, a construction's defaults both what they run and
    /// the templates they hold.
    Body,
    /// What a stored template reads when shown: inside its holes as a
    /// body, and outside them only the stored templates it copies and the
    /// templates its constructions' left-out defaults hold.
    Shown,
}

/// How a default left out is read where the node leaving it out stands.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layer {
    /// What it runs, in [`Mode::Run`].
    Run,
    /// The template a record's or a payload's default holds, in
    /// [`Mode::Shown`].
    Shown,
    /// A parameter's default whose `fn` shows the parameter, or a `fn`'s
    /// text default a body or a stored template leaves out, read as a
    /// shown argument, in [`Mode::Body`].
    Passed,
}

/// A stored template a node reads.
#[derive(Clone, Copy)]
pub(crate) enum Stored<'a> {
    /// A top-level `var`'s or `let`'s, by its name and its kind.
    Global(&'a str, Def),
    /// Every row of the table of this name, read by its name alone.
    Rows(&'a str),
    /// The row of table `.0` labeled `.1` (`lines.A`).
    Row(&'a str, &'a str),
}

/// One node a walk meets, in source order.
pub(crate) struct Met<'a> {
    pub node: Node<'a>,
    /// Whether it runs where the body runs: not one a stored template
    /// holds outside its holes.
    pub live: bool,
    /// Each default it leaves out, and how it is read there.
    pub defaults: Vec<(usize, Layer)>,
    /// The stored template it reads, where its value can be shown.
    pub stored: Option<Stored<'a>>,
}

/// What a walk needs: the program, its defaults and the parameters each
/// `fn` shows.
#[derive(Clone, Copy)]
pub(crate) struct Walker<'p, 'a> {
    pub program: &'p CheckedProgram<'a>,
    pub defaults: &'p Defaults<'a>,
    pub shown: &'p ShownParams<'a>,
}

impl<'a> Walker<'_, 'a> {
    /// Calls `visit` on each node under `n` in `file` (`n` included) that
    /// `mode` reads, in source order. `has_row(table, label)` says whether
    /// a table has a row of that label.
    pub fn walk(
        &self,
        file: usize,
        n: Node<'a>,
        mode: Mode,
        has_row: impl Fn(&str, &str) -> bool,
        mut visit: impl FnMut(Met<'a>),
    ) {
        let program = self.program;
        // The end of the hole being walked through, or 0.
        let mut hole_end = 0;
        // A table read through a row's label, `lines.A`: its base is that
        // row.
        let mut row_base: Option<Range> = None;
        // The bases of field reads and subscripts whose value holds no
        // text, so cannot show a stored template (review rv108 F5): `r` in
        // `r.n`.
        let mut quiet: HashSet<Range> = HashSet::new();
        // The arguments met in [`Mode::Run`] that the `fn` they are passed
        // to shows.
        let mut args = ShownArgs::default();
        for d in n.node.descendants() {
            let n = Node::new(d, n.source);
            let at = n.range();
            let in_hole = at.0 < hole_end;
            if !in_hole && n.kind() == NodeKind::Hole {
                hole_end = at.1;
                continue;
            }
            let mode = if args.inside(at.0) { Mode::Body } else { mode };
            if mode == Mode::Run && in_hole {
                continue;
            }
            if mode == Mode::Run {
                args.push(self.shown.args(program, file, n));
            }
            let live = mode != Mode::Shown || in_hole;
            let shows = mode != Mode::Run;
            let mut defaults = Vec::new();
            let mut left_out = self.defaults.left_out(program, file, n);
            left_out.extend(self.defaults.stated(program, file, n));
            for i in left_out {
                let param = matches!(self.defaults.list[i].of, Of::Param { .. });
                // A top-level initializer runs a parameter's default as
                // a body only where its `fn` shows it, and stores what
                // the `fn` gives; a body or a stored template reads a
                // text default whole (question 726 (a)).
                let passed = param
                    && if mode == Mode::Run {
                        self.passed(i)
                    } else {
                        self.text_default(i)
                    };
                if live || passed {
                    defaults.push((i, if passed { Layer::Passed } else { Layer::Run }));
                }
                if shows && !param {
                    defaults.push((i, Layer::Shown));
                }
            }
            let mut stored = None;
            if shows {
                if matches!(n.kind(), NodeKind::FieldExpr | NodeKind::IndexExpr)
                    && (quiet.contains(&at) || holds_no_text(program, file, n))
                    && let Some(base) = n.children().next()
                {
                    quiet.insert(base.range());
                }
                if !quiet.contains(&at) {
                    stored = self.stored(file, n, &mut row_base, &has_row);
                }
            }
            visit(Met {
                node: n,
                live,
                defaults,
                stored,
            });
        }
    }

    /// Whether default `i` is a parameter's whose `fn` shows it.
    fn passed(&self, i: usize) -> bool {
        match self.defaults.list[i].of {
            Of::Param {
                word: "fn",
                callable,
                param,
            } => self.shown.shows(self.program, callable, param),
            _ => false,
        }
    }

    /// Whether default `i` is a `fn`'s parameter's whose type holds text.
    fn text_default(&self, i: usize) -> bool {
        let Of::Param {
            word: "fn",
            callable,
            param,
        } = self.defaults.list[i].of
        else {
            return false;
        };
        let sig = self.program.symbols.callables.get(callable);
        let p = sig.and_then(|s| s.params.iter().find(|p| p.name == param));
        p.is_some_and(|p| !type_holds_no_text(self.program, &p.ty))
    }

    /// The stored template node `n` in `file` reads: a top-level `var` or
    /// `let` it names, or a table's rows, through a row's label (`lines.A`)
    /// when it has one, else every row. `row_base` keeps the base of such
    /// a labeled read, met before its base.
    fn stored(
        &self,
        file: usize,
        n: Node<'a>,
        row_base: &mut Option<Range>,
        has_row: &impl Fn(&str, &str) -> bool,
    ) -> Option<Stored<'a>> {
        let at = n.range();
        let res = |m: Node<'_>| self.program.resolutions.get(&NodeKey::of(file, m));
        match n.kind() {
            NodeKind::FieldExpr => {
                let base = n.children().next()?;
                if base.kind() != NodeKind::NameRef
                    || res(base) != Some(&Resolution::Item(Def::Table))
                {
                    return None;
                }
                let table = base.text().trim();
                let label = n.words().last()?.text;
                if !has_row(table, label) {
                    return None;
                }
                *row_base = Some(base.range());
                Some(Stored::Row(table, label))
            }
            NodeKind::NameRef => {
                let name = n.text().trim();
                match res(n)? {
                    Resolution::Item(def @ (Def::Var | Def::Const)) => {
                        Some(Stored::Global(name, *def))
                    }
                    Resolution::Item(Def::Table) if *row_base != Some(at) => {
                        Some(Stored::Rows(name))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }
}
