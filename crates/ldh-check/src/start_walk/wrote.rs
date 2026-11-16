//! The templates written into a top-level `var` through `inout` parameters
//! (global_writes.rs; review rv136 F1), as bodies a start reaches: a read
//! of the `var` reaches the latest write before it, which reaches the
//! write before it, down to the `var`'s own stored template.

use std::collections::HashSet;

use ldh_syntax::ast::Node;

use super::{Body, Reach, Reached};
use crate::global_writes::When;
use crate::template_walk::Mode;

/// The nodes and edges of a body being gathered, each edge once.
#[derive(Default)]
pub(super) struct Gathered<'a> {
    pub nodes: Vec<Node<'a>>,
    pub edges: Vec<usize>,
    seen: HashSet<usize>,
}

impl Gathered<'_> {
    pub fn add(&mut self, j: usize) {
        if self.seen.insert(j) {
            self.edges.push(j);
        }
    }
}

impl<'a> Reach<'_, 'a> {
    /// Adds what the nodes under `n` in `file` hold and reach in `mode`
    /// to `got`; `dated` when they run at a top-level initializer, so read
    /// each `var` as it stands there.
    pub(super) fn gather(
        &self,
        file: usize,
        n: Node<'a>,
        mode: Mode,
        dated: bool,
        got: &mut Gathered<'a>,
    ) {
        self.walker().walk(
            file,
            n,
            mode,
            |t, l| self.has_row(t, l),
            |m| {
                for j in self.edges(file, &m, dated) {
                    got.add(j);
                }
                if m.live {
                    got.nodes.push(m.node);
                }
            },
        );
    }

    /// The body `var` `name` is read through at `at` in declaration order,
    /// or with none anywhere: the latest write into it there, else its own
    /// stored template.
    pub(super) fn global(&self, name: &'a str, at: Option<When>) -> Option<usize> {
        let body = match self.writes.as_of(name, at) {
            Some(k) => Body::Wrote(k),
            None => Body::Stored(name),
        };
        self.ids.get(&body).copied()
    }

    /// Write `k`'s body: the arguments it stores into its `var`, read as a
    /// stored template is, each `var` passed by place as it stands at the
    /// call, the parameter defaults it stores, and what the `var` held
    /// before, a `fn` being free to leave it as it was. A write in a
    /// default holds no earlier write: the `var`'s own template reaches it.
    pub(super) fn wrote(&self, k: usize) -> Reached<'a> {
        let w = &self.writes.list[k];
        let at = w.when.map(|_| (w.file, w.at.0));
        let mut got = Gathered::default();
        for &arg in &w.args {
            self.gather(w.file, arg, Mode::Shown, at.is_some(), &mut got);
        }
        for &place in &w.places {
            if let Some(j) = self.global(place, at) {
                got.add(j);
            }
        }
        for &i in &w.defaults {
            if let Some(&j) = self.ids.get(&Body::Passed(i)) {
                got.add(j);
            }
        }
        if at.is_some() {
            let before = w.before.map_or(Body::Stored(w.global), Body::Wrote);
            if let Some(&j) = self.ids.get(&before) {
                got.add(j);
            }
        }
        Reached {
            body: Body::Wrote(k),
            file: w.file,
            nodes: got.nodes,
            edges: got.edges,
        }
    }
}
