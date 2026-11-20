//! `repeat N { … }` (04 §5; ldh-interp's `Frame::Repeat`): N is read once,
//! at entry, into a counter, and the body runs while the counter is above
//! 0, each pass taking one off first, so an N at or below 0 runs it no
//! time. A body that never waits counts in a temporary; one that can wait
//! counts where its owner keeps state across waits: a hidden field of the
//! owner's slot (each slot of a pool its own) or of the task frame the
//! repeat runs in, untraced, since the interpreter keeps the count in its
//! trail's frame stack.

use std::collections::HashMap;

use ldh_check::Waits;
use ldh_ir::ast::{self, Origin, StmtKind};
use ldh_ir::lir::{Arith, Compare, Cond, Op, Operand, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::{Lower, Turn};
use crate::code_flow::LoopExits;
use crate::reach::visit_reach;
use crate::statics::visit;

/// What an owner (or a task frame) keeps across waits besides its
/// declared fields, at offsets from its record's start (a task frame's:
/// at addresses): each `repeat` whose body can wait's counter, keyed by
/// the statement's origin; each range `for` whose body can wait's end,
/// where it does not fold to a constant (ranges.rs), keyed by the `for`'s
/// origin; and in a trail's code, each local live across a wait, keyed by
/// its binder's origin (trail_frames.rs; patterns.md Errata 157).
#[derive(Clone, Debug, Default)]
pub(crate) struct Counters {
    pub repeats: HashMap<Origin, (u16, Scalar)>,
    pub ends: HashMap<Origin, (u16, Scalar)>,
    pub locals: HashMap<Origin, crate::trail_frames::TrailLocal>,
}

impl Counters {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// The counter of the `repeat` at `o`.
    pub(crate) fn get(&self, o: &Origin) -> Option<&(u16, Scalar)> {
        self.repeats.get(o)
    }

    /// The same, every offset moved by `base` (a task frame's address).
    pub(crate) fn shifted(self, base: u16) -> Self {
        let move_all = |m: HashMap<Origin, (u16, Scalar)>| {
            m.into_iter()
                .map(|(o, (at, ty))| (o, (base + at, ty)))
                .collect()
        };
        Counters {
            repeats: move_all(self.repeats),
            ends: move_all(self.ends),
            locals: self
                .locals
                .into_iter()
                .map(|(o, l)| {
                    let offset = base + l.offset;
                    (o, crate::trail_frames::TrailLocal { offset, ..l })
                })
                .collect(),
        }
    }
}

/// Whether a `repeat`'s body can wait (an unread construct counts as one,
/// as `while` takes it: code_flow.rs ▸ while_stmt).
fn body_can_wait(p: &ast::Program, body: &ast::Block) -> bool {
    crate::waits::body_waits(p, body) != Some(Waits::Never)
}

/// What an owner's trails (`blocks`) keep across waits: [`place_task`]'s
/// counters (a waiting `repeat`'s, and a looping `await fade`'s,
/// await_fade.rs) and ends, then their locals live across a wait
/// (trail_frames.rs), placed from `*next` on.
pub(crate) fn place<'b>(
    p: &ast::Program,
    blocks: impl IntoIterator<Item = &'b ast::Block>,
    next: &mut u16,
) -> Counters {
    let blocks: Vec<&ast::Block> = blocks.into_iter().collect();
    let mut out = place_task(p, blocks.iter().copied(), next);
    // A `when c` handler's last value of `c`, keyed by `c`'s origin
    // (trail_code.rs ▸ when_edge): the handler whose body is the block.
    let handlers = p
        .kinds
        .iter()
        .flat_map(|k| k.handlers.iter())
        .chain(p.scenes.iter().flat_map(|s| s.handlers.iter()));
    for h in handlers {
        if let ast::Trigger::When(c) = &h.trigger
            && blocks.iter().any(|b| std::ptr::eq(*b, &h.body.block))
            && !out.repeats.contains_key(&c.origin)
        {
            out.repeats.insert(c.origin, (*next, Scalar::U8));
            *next += 1;
        }
    }
    out.locals = crate::trail_frames::place(p, &blocks, next);
    out
}

/// The counters and range ends of the `repeat`s and `for`s in `blocks`
/// (not in the tasks or callables they call, which keep their own) whose
/// bodies can wait, placed from `*next` on in statement order. A task's
/// locals are its frame's already.
pub(crate) fn place_task<'b>(
    p: &ast::Program,
    blocks: impl IntoIterator<Item = &'b ast::Block>,
    next: &mut u16,
) -> Counters {
    let mut out = Counters::new();
    for b in blocks {
        visit(b, &mut |s| match &s.kind {
            StmtKind::Repeat { count, body }
                if body_can_wait(p, body) && !out.repeats.contains_key(&s.origin) =>
            {
                if let Some(ty) = crate::expr::scalar(&count.ty) {
                    out.repeats.insert(s.origin, (*next, ty));
                    *next += ty.bytes() as u16;
                }
            }
            // A `par`'s count of branches not done, and a `race`'s with
            // a `finally` byte that it has not ended (finals.rs).
            StmtKind::Par { .. }
            | StmtKind::Race {
                finally: Some(_), ..
            } if !out.repeats.contains_key(&s.origin) => {
                out.repeats.insert(s.origin, (*next, Scalar::U8));
                *next += 1;
            }
            StmtKind::Await(w) if !out.repeats.contains_key(&s.origin) => {
                if let Some(ty) = crate::await_fade::counter(p, w) {
                    out.repeats.insert(s.origin, (*next, ty));
                    *next += ty.bytes() as u16;
                }
            }
            StmtKind::For {
                source: ast::ForSource::Range { to, .. },
                body,
            } if body_can_wait(p, body)
                && !out.ends.contains_key(&s.origin)
                && crate::fold::fold(p, to).is_none() =>
            {
                if let Some(ty) = crate::expr::scalar(&to.ty) {
                    out.ends.insert(s.origin, (*next, ty));
                    *next += ty.bytes() as u16;
                }
            }
            _ => {}
        });
    }
    out
}

/// The untraced LIR fields of `counters`, one per counter and range end,
/// and one byte per byte a local reserves (its leaves depend on the
/// program's reference form: trail_frames.rs ▸ TrailLocal).
pub(crate) fn fields(counters: &Counters) -> Vec<ldh_ir::lir::Field> {
    let mut v: Vec<(u16, Scalar, &str)> = counters
        .repeats
        .values()
        .map(|&(o, ty)| (o, ty, "repeat"))
        .chain(counters.ends.values().map(|&(o, ty)| (o, ty, "end")))
        .chain(
            counters
                .locals
                .values()
                .flat_map(|l| (0..l.bytes).map(move |i| (l.offset + i, Scalar::U8, "local"))),
        )
        .collect();
    v.sort_by_key(|&(o, _, _)| o);
    v.into_iter()
        .map(|(offset, ty, what)| ldh_ir::lir::Field {
            name: format!("{what}@{offset}"),
            offset,
            ty,
            start: 0,
            traced: false,
            when: None,
        })
        .collect()
}

impl Lower<'_> {
    pub(crate) fn repeat_stmt(
        &mut self,
        o: &Origin,
        count: &ast::Expr,
        body: &ast::Block,
    ) -> Result<(), LowerError> {
        let waits = body_can_wait(self.m.p, body);
        let counter = if waits {
            self.repeat_counter(o)?
        } else {
            self.temp(&count.ty, o)?
        };
        let ty = counter.ty();
        self.expr_into(count, counter.clone())?;
        // As `while`'s (code_flow.rs): a body that waits reaches its head
        // again past the wait, so no local before the loop is live in it,
        // and the head runs at the trail's own turn too.
        if waits {
            self.kill_locals();
            let mut until = false;
            visit_reach(self.m.p, body, &mut |s| {
                until |= matches!(s.kind, StmtKind::Wait(ast::WaitFor::Until(_)));
            });
            self.turn = self.turn.join(Turn {
                nested: false,
                own: true,
                unstored: until,
            });
        }
        let head_turn = self.turn;
        let head = self.new_block(o);
        self.finish(o, Term::Goto(head));
        let b = self.new_block(o);
        let exit = self.new_block(o);
        self.enter(head);
        let zero = Operand::Imm { value: 0, ty };
        let op = if ty.signed() {
            Compare::Gt
        } else {
            Compare::Ne
        };
        self.finish(
            o,
            Term::If {
                cond: Cond::Compare {
                    op,
                    a: counter.clone(),
                    b: zero,
                },
                then: b,
                otherwise: exit,
            },
        );
        self.loops.push(LoopExits::Plain { head, exit });
        self.enter(b);
        self.op(
            o,
            Op::Bin {
                op: Arith::Sub,
                dst: counter.clone(),
                a: counter,
                b: Operand::Imm { value: 1, ty },
            },
        );
        let lowered = self.block(body);
        self.loops.pop();
        lowered?;
        if self.is_open() {
            self.finish(o, Term::Goto(head));
        }
        if waits {
            self.turn = head_turn;
        }
        self.enter(exit);
        Ok(())
    }

    /// The counter of the `repeat` at `o`, whose body can wait: its task
    /// frame's, or its owner's hidden field.
    pub(crate) fn repeat_counter(&self, o: &Origin) -> Result<Operand, LowerError> {
        if let Some(f) = self.tasks.last() {
            let &(address, ty) = f
                .repeats
                .get(o)
                .ok_or_else(|| self.unsupported("this `repeat` (its task frame's counter)", o))?;
            return Ok(Operand::Abs { address, ty });
        }
        if self.routine.is_some() {
            return Err(self.unsupported("a `repeat` that waits in a proc or fn", o));
        }
        let &(offset, ty) = self
            .statics
            .repeats(self.owner)
            .get(o)
            .ok_or_else(|| self.unsupported("this `repeat` (its owner's counter)", o))?;
        Ok(if self.item.is_some() {
            Operand::Saved { offset, ty }
        } else {
            Operand::Base { offset, ty }
        })
    }
}
