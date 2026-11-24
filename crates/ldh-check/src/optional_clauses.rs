//! D-OPTIONAL-UNCHECKED's walk of conditions (optional_flow.rs has the
//! rule and its state): an `if`'s branches and a `guard`, each a chain of
//! clauses (rulings ▸ Forty-seventh round 8, 9 and 13), and what each
//! `let b` clause unwraps where it holds (rulings ▸ Seventy-sixth round 1:
//! no test narrows), and where that ends: an `if let`'s with its block, a
//! `guard let`'s with the block around it.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Clause, Node, UnwrapClause};

use crate::tile_handles::label;

use super::never::Form;
use super::{Flow, Key, State, Walk, join};
use crate::program::{NodeKey, Resolution};

impl<'a> Walk<'_, 'a> {
    /// Drops at a block's end the early exits noted in it and what its
    /// `guard let`s unwrapped.
    #[inline(never)]
    pub(super) fn close_block(&mut self) {
        let (exits, guarded) = self.marks.pop().unwrap_or((0, 0));
        self.exits.truncate(exits);
        let keys = self.guarded.split_off(guarded.min(self.guarded.len()));
        self.unscope(&keys);
    }

    /// Ends the unwrapping of each of `keys` as its scope closes: on the
    /// current path, and in the states a `finally` or a loop's end will
    /// start from, which were taken inside the scope (a `return` or a wait
    /// there is a way out, a `break` reaches its loop's end) but are walked
    /// outside it, where the elaborator reads the optional itself.
    pub(super) fn unscope(&mut self, keys: &[Key<'a>]) {
        if keys.is_empty() {
            return;
        }
        let strip = |f: &mut Flow<'a>| {
            for k in keys {
                f.narrowed.remove(k);
                f.ended.remove(k);
            }
        };
        if let Some(f) = &mut self.state {
            strip(f);
        }
        for fin in &mut self.finals {
            fin.strip(&strip);
        }
        for b in self.breaks.iter_mut().flatten().flatten() {
            strip(b);
        }
    }

    /// `if c1 { … } else if c2 { … } else { … }`: each block runs where its
    /// clauses held, on the path where the conditions before it failed;
    /// after the `if`, the paths that reach its end meet. A condition may
    /// be several clauses (a chain): each later clause, and the block, see
    /// what the earlier `let b` clauses unwrapped. An `if` that is an early
    /// exit on `b == none` is noted for the remedies after it.
    pub(super) fn if_stmt(&mut self, n: Node<'a>) {
        let mut cur = self.state.take();
        // The paths on which the current branch's clauses failed.
        let mut failed: State<'a> = None;
        let mut exits: State<'a> = None;
        // What this branch's `let b` clauses unwrapped, which its block
        // alone sees, as the elaborator scopes it (elab/flow.rs ▸ if_stmt):
        // `guard let` is the form that unwraps what follows.
        let mut unwrapped: Vec<Key<'a>> = Vec::new();
        // The clauses' binders are the `if`'s (a guard's, its block's).
        self.visible.open(false);
        for c in n.children() {
            self.state = cur;
            if c.kind() == NodeKind::Block {
                let lets = self.branch_lets.len();
                self.branch_lets.extend(unwrapped.iter().copied());
                self.node(c);
                self.branch_lets.truncate(lets);
                self.drop_unwrapped(&mut unwrapped);
                exits = join(exits, self.state.take());
                // The next condition, or the `else`, runs where these failed.
                cur = std::mem::take(&mut failed);
            } else {
                unwrapped.extend(self.branch_clause(c, &mut failed));
                cur = self.state.take();
            }
        }
        self.visible.close();
        // With no `else`, the last conditions' failure falls through.
        self.state = join(exits, cur);
        self.note_early_exit(n);
    }

    /// A clause of an `if`'s branch ([`Self::clause`]): what it unwrapped
    /// that was not unwrapped before it. Out of line, so the copy of the
    /// state stays off `if_stmt`'s frame (tests/it/depth.rs).
    #[inline(never)]
    fn branch_clause(&mut self, c: Node<'a>, failed: &mut State<'a>) -> Option<Key<'a>> {
        let before = self.state.as_ref().map(|f| f.narrowed.clone());
        let k = self.clause(c, failed)?;
        (!before.is_some_and(|b| b.contains(&k))).then_some(k)
    }

    /// Ends, after an `if`'s block, what its clauses unwrapped.
    #[inline(never)]
    fn drop_unwrapped(&mut self, unwrapped: &mut Vec<Key<'a>>) {
        self.unscope(unwrapped);
        unwrapped.clear();
    }

    /// Notes `if b == none { …; return }` for the remedies of the accesses
    /// after it in its block (crate::early_exit has the shape), where a
    /// `guard let b` there would unwrap `b` to the block's end
    /// (early_exit.rs ▸ ExitIndex::guard_holds), with where it ends.
    #[inline(never)]
    fn note_early_exit(&mut self, n: Node<'a>) {
        let Some((_, name, exit)) = crate::early_exit::of_if(n) else {
            return;
        };
        if self.exit_index().guard_holds(n.range().0, name) {
            let d = self.decl(name);
            self.exits.push((d, exit, n.range().1));
        }
    }

    /// `guard CLAUSES else { … }`: the `else` runs on the paths where a
    /// clause failed; after the guard, the path where every clause held
    /// meets the `else`'s end, which is no path when it leaves (as the
    /// D-ELSE-MUST-LEAVE requires: else_block).
    #[inline(never)]
    pub(super) fn guard_stmt(&mut self, n: Node<'a>) {
        let mut failed: State<'a> = None;
        let mut otherwise = None;
        for c in n.children() {
            if c.kind() == NodeKind::Block {
                otherwise = Some(c);
            } else if let Some(k) = self.branch_clause(c, &mut failed) {
                // The block around the guard sees it (optional_flow.rs ▸
                // close_block).
                self.guarded.push(k);
            }
        }
        let held = std::mem::replace(&mut self.state, failed);
        if let Some(b) = otherwise {
            self.else_block(n, b);
        }
        self.state = join(held, self.state.take());
    }

    /// The `else` block `b` of statement `s`, a `guard` or a `let … else`,
    /// walked from the paths where its clauses failed: D-ELSE-MUST-LEAVE
    /// where a path reaches its end (rulings ▸ Forty-seventh round 9). What
    /// the walk counts as leaving is what lets the code after `s` read the
    /// bindings, so the rule and the narrowing are one judgment (review
    /// rv26 F2, F7). An `else` no path enters, or one nested past the
    /// walk's depth, is not judged.
    #[inline(never)]
    pub(super) fn else_block(&mut self, s: Node<'a>, b: Node<'a>) {
        let outer = std::mem::replace(&mut self.truncated, false);
        let entered = self.state.is_some();
        self.node(b);
        if entered && self.state.is_some() && !self.truncated {
            let head = &s.text()[..b.range().0.saturating_sub(s.range().0)];
            let form = head.trim_end().strip_suffix("else").unwrap_or(head).trim();
            let (start, end) = b.range();
            let span = self.program.files[self.file].span(start, end);
            let d = Diagnostic::from_catalog(Code::ElseMustLeave, span, &[("form", form)])
                .expect("08's template, filled with its holes")
                .with_item(label(&self.item, start));
            // A `return` ending the block leaves, in a body with no result
            // (diagnostics audit ▸ Part 1).
            let parse = &self.program.files[self.file];
            let d = if crate::insertion::bare_return_leaves(parse, start) {
                let (at, text) = crate::insertion::append(parse.source(), start, end - 1, "return");
                d.clone()
                    .with_suggestion(parse.span(at, at), "", text)
                    .unwrap_or(d)
            } else {
                d
            };
            self.out.push(d);
        }
        self.truncated |= outer;
    }

    /// One clause of a condition, walked from the current state: the path
    /// where it fails joins `failed`, and the state becomes the path where
    /// it holds, on which `let b` has unwrapped `b`. A test narrows nothing,
    /// and `let s = v` binds `s` alone (rulings ▸ Seventy-sixth round 1).
    /// A field `let b` unwraps is refused (conditions.rs ▸ unwrap_clause);
    /// narrowing it keeps its uses from saying so again.
    /// Returns what it unwrapped.
    fn clause(&mut self, c: Node<'a>, failed: &mut State<'a>) -> Option<Key<'a>> {
        self.node(c);
        let unwrapped = match Clause::cast(c) {
            Some(Clause::Test(_)) => None,
            Some(Clause::Bind(l)) => {
                let binder = l.pattern().map_or("", |p| p.0.text().trim());
                self.judge_value(c, l.value(), Form::Bind(binder));
                self.bind_pattern(l.pattern());
                None
            }
            Some(Clause::Unwrap(u)) => self.unwrapped(u),
            None => return None,
        };
        *failed = join(failed.take(), self.state.clone());
        if let Some(k) = unwrapped {
            self.narrow(k);
        }
        unwrapped
    }

    /// What `let b` unwraps, as the checker resolved it (conditions.rs ▸
    /// unwrap_clause), refusing it where `b` is known to exist.
    fn unwrapped(&mut self, u: UnwrapClause<'a>) -> Option<Key<'a>> {
        let name = u.name()?.text;
        let r = self.program.resolutions.get(&NodeKey::of(self.file, u.0));
        let key = match r? {
            Resolution::Local | Resolution::Param => Key::Local(self.decl(name)),
            Resolution::OwnerField | Resolution::Item(_) => Key::Field(name),
            _ => return None,
        };
        self.judge_unwrap(u.0, name, key);
        // A kind nothing kills stays unwrapped across a wait, as a tested
        // name did before rulings ▸ Seventy-sixth round 1 (optional_waits.rs).
        self.note_lasting(key, u.0);
        Some(key)
    }
}
