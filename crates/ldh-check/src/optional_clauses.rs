//! D-OPTIONAL-UNCHECKED's walk of conditions (optional_flow.rs has the
//! rule and its state): an `if`'s branches and a `guard`, each a chain of
//! clauses (rulings ▸ Forty-seventh round 8, 9 and 13), and what each
//! clause narrows where it holds and where it fails.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Clause, Node, UnwrapClause};

use crate::tile_handles::label;

use super::never::Form;
use super::{Key, Narrowed, State, Walk, join};
use crate::program::{NodeKey, Resolution};

impl<'a> Walk<'_, 'a> {
    /// `if c1 { … } else if c2 { … } else { … }`: each block is narrowed by
    /// what its condition rules out true, on the path where the conditions
    /// before it were false; after the `if`, the paths that reach its end
    /// meet. A condition may be several clauses (a chain): each later
    /// clause, and the block, see what the earlier ones narrowed.
    pub(super) fn if_stmt(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        let mut cur = self.state.take();
        // The paths on which the current branch's clauses failed.
        let mut failed: State<'a> = None;
        let mut exits: State<'a> = None;
        let mut inner = narrowed.to_vec();
        // The clauses' binders are the `if`'s (a guard's, its block's).
        self.visible.open(false);
        for c in n.children() {
            self.state = cur;
            if c.kind() == NodeKind::Block {
                self.node(c, &[]);
                exits = join(exits, self.state.take());
                // The next condition, or the `else`, runs where these failed.
                cur = std::mem::take(&mut failed);
                inner = narrowed.to_vec();
            } else {
                self.clause(c, &mut inner, &mut failed);
                cur = self.state.take();
            }
        }
        self.visible.close();
        // With no `else`, the last conditions' failure falls through.
        self.state = join(exits, cur);
    }

    /// `guard CLAUSES else { … }`: the `else` runs on the paths where a
    /// clause failed; after the guard, the path where every clause held
    /// meets the `else`'s end, which is no path when it leaves (as the
    /// D-ELSE-MUST-LEAVE requires: else_block).
    #[inline(never)]
    pub(super) fn guard_stmt(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        let mut failed: State<'a> = None;
        let mut inner = narrowed.to_vec();
        let mut otherwise = None;
        for c in n.children() {
            if c.kind() == NodeKind::Block {
                otherwise = Some(c);
            } else {
                self.clause(c, &mut inner, &mut failed);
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
        self.node(b, &[]);
        if entered && self.state.is_some() && !self.truncated {
            let head = &s.text()[..b.range().0.saturating_sub(s.range().0)];
            let form = head.trim_end().strip_suffix("else").unwrap_or(head).trim();
            let (start, end) = b.range();
            let span = self.program.files[self.file].span(start, end);
            let d = Diagnostic::from_catalog(Code::ElseMustLeave, span, &[("form", form)])
                .expect("08's template, filled with its holes")
                .with_item(label(&self.item, start));
            self.out.push(d);
        }
        self.truncated |= outer;
    }

    /// One clause of a condition, walked from the current state: the state
    /// becomes the path where it holds, the path where it fails joins
    /// `failed`, and `inner` gains the fields it narrows for the clauses
    /// after it (a local's narrowing is in the state, so a chain of tests
    /// of one local adds nothing per clause: rv24_depth.rs).
    fn clause(&mut self, c: Node<'a>, inner: &mut Vec<(Key<'a>, u32)>, failed: &mut State<'a>) {
        self.node(c, &inner[..]);
        let (t, f) = match Clause::cast(c) {
            Some(Clause::Test(e)) => (self.tested(e, true), self.tested(e, false)),
            // `let s = v` holds where `v` exists, and `let b` where `b` does.
            Some(Clause::Bind(l)) => {
                let binder = l.pattern().map_or("", |p| p.0.text().trim());
                self.judge_value(c, l.value(), Form::Bind(binder));
                let k = l.value().and_then(|v| self.key_of(v));
                self.bind_pattern(l.pattern());
                (k.into_iter().collect(), Vec::new())
            }
            Some(Clause::Unwrap(u)) => {
                let k = self.unwrapped(u);
                (k.into_iter().collect(), Vec::new())
            }
            None => return,
        };
        let held = self.state.take();
        self.state = held.clone();
        self.narrow(&f);
        *failed = join(failed.take(), self.state.take());
        self.state = held;
        self.narrow(&t);
        // A field `let b` unwraps is refused (conditions.rs ▸
        // unwrap_clause); narrowing it keeps its uses from saying so again.
        if let (Some(fl), Some(Clause::Unwrap(_))) = (&mut self.state, Clause::cast(c)) {
            fl.narrowed
                .extend(t.iter().filter(|k| matches!(k, Key::Field(_))));
        }
        let waits = self.waits;
        let fields = t.into_iter().filter(|k| matches!(k, Key::Field(_)));
        inner.extend(fields.map(|k| (k, waits)));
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
        Some(key)
    }
}
