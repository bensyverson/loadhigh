//! What a `race`'s or `par`'s `finally` sees narrowed (optional_flow.rs has
//! the rule and its state): it runs on every way out of the statement (04
//! §3 ▸ `finally`), so it is walked from where they all meet: the
//! branches' normal ends, each `return`, `goto` or trail's own `kill` in
//! them, each `break` or `continue` of a loop around the statement, and
//! each wait, where the statement may be aborted (by a sibling branch that
//! ends a race, or from outside).
//!
//! The statement after it is reached only by the normal ends, and the end
//! of a loop around it by each `break` through it, after the `finally`. The `finally`
//! is walked once, not again from them, since a `finally` may hold a race
//! with a `finally` of its own and a walk per way out would double at each
//! level (crates/ldh-interp's 250 nested ones): what follows is the walk's
//! end, plus each narrowing the normal ends held that nothing in the
//! `finally` touched (no assignment, `&`, loop or wait could end it there),
//! which it then holds after the `finally` too.

use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use super::{Flow, Key, State, Walk, join};

/// A `finally` the walk is inside the branches of: the ways out of its
/// statement found so far, met, and how many loops were open at the
/// statement, so a `break` of a loop inside a branch is no way out.
pub(super) struct Final<'a> {
    exits: State<'a>,
    loops: usize,
    /// The state at each `break` of a loop around the statement: it leaves
    /// the loop only after the `finally` runs (04 §4, Revision 48).
    breaks: Vec<Flow<'a>>,
}

impl<'a> Final<'a> {
    /// Applies `strip` to each state the frame holds (optional_flow.rs ▸
    /// unscope).
    pub(super) fn strip(&mut self, strip: &dyn Fn(&mut Flow<'a>)) {
        if let Some(f) = &mut self.exits {
            strip(f);
        }
        for b in &mut self.breaks {
            strip(b);
        }
    }
}

impl<'a> Walk<'_, 'a> {
    /// Opens a `finally`'s frame before its statement's branches.
    pub(super) fn open_finally(&mut self) {
        self.finals.push(Final {
            exits: None,
            loops: self.breaks.len(),
            breaks: Vec::new(),
        });
    }

    /// The state at a `break`, which reaches the end of its loop: at once,
    /// or, when the loop is around an open `finally`'s statement, once that
    /// `finally` has run (finally_block).
    #[inline(never)]
    pub(super) fn break_state(&mut self, state: State<'a>) {
        let loops = self.breaks.len();
        match self.finals.last_mut() {
            Some(f) if f.loops == loops => f.breaks.extend(state),
            _ => {
                if let Some(b) = self.breaks.last_mut() {
                    b.push(state);
                }
            }
        }
    }

    /// The current path leaves at `n`, a wait or a statement that leaves:
    /// the innermost open `finally` runs from here.
    #[inline(never)]
    pub(super) fn way_out(&mut self, n: Node<'a>) {
        let loops = self.breaks.len();
        let Some(f) = self.finals.last_mut() else {
            return;
        };
        // A `break` or `continue` of a loop inside the branch stays in it.
        let in_branch =
            matches!(n.kind(), NodeKind::BreakStmt | NodeKind::ContinueStmt) && loops > f.loops;
        if in_branch || self.state.is_none() {
            return;
        }
        f.exits = join(f.exits.take(), self.state.clone());
    }

    /// Walks `f`, the `finally` of the statement whose frame is open, from
    /// every way out of it; leaves the state its normal ends give.
    #[inline(never)]
    pub(super) fn finally_block(&mut self, f: Node<'a>) {
        let (exits, breaks) = self
            .finals
            .pop()
            .map_or((None, Vec::new()), |f| (f.exits, f.breaks));
        let normal = self.state.take();
        if exits.is_none() {
            self.state = normal;
            self.node(f);
            return;
        }
        let (touched, waits) = (self.touched.len(), self.waits);
        self.state = join(normal.clone(), exits);
        self.node(f);
        let end = self.state.take();
        // Each way out goes on out of an enclosing statement's branches.
        if let Some(outer) = self.finals.last_mut() {
            outer.exits = join(outer.exits.take(), end.clone());
        }
        // Each `break` that left through the `finally` holds what it ended
        // and what it left alone, then goes on to its loop.
        if let Some(e) = &end {
            for b in breaks {
                let after = self.after_finally(b, e.clone(), touched, waits);
                self.break_state(Some(after));
            }
        }
        self.state = match (normal, end) {
            (Some(normal), Some(end)) => Some(self.after_finally(normal, end, touched, waits)),
            _ => None,
        };
    }

    /// The state after a `finally` walked to `end` from every way out, on
    /// the normal ends' path, which held `normal`: `end`, and each of
    /// `normal`'s narrowings the walk did not touch (no name it ended since
    /// `touched` in the log, and no wait since `waits` that ends it).
    fn after_finally(
        &self,
        normal: Flow<'a>,
        mut end: Flow<'a>,
        touched: usize,
        waits: u32,
    ) -> Flow<'a> {
        let since = &self.touched[touched..];
        let waited = self.waits != waits;
        let lasting = self.lasting.borrow();
        let kept = |k: &Key<'a>| match k {
            Key::Local(d) => !since.contains(&d.name()) && (!waited || lasting.contains(k)),
            Key::Field(_) => false,
        };
        for k in normal.narrowed.iter().filter(|k| kept(k)) {
            end.narrowed.insert(*k);
            end.ended.remove(k);
        }
        for (k, why) in normal.ended {
            if kept(&k) && !end.narrowed.contains(&k) {
                end.ended.insert(k, why);
            }
        }
        end
    }
}
