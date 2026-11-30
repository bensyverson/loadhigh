//! `repeat N { … }` (04 §5; ldh-interp's `Frame::Repeat`): N is read once,
//! at entry, into a counter, and the body runs while the counter is above
//! 0, each pass taking one off first, so an N at or below 0 runs it no
//! time. A body that never waits counts in a temporary; one that can wait
//! counts where its owner keeps state across waits: a hidden field of the
//! owner's slot (each slot of a pool its own) or of the task frame the
//! repeat runs in, untraced, since the interpreter keeps the count in its
//! trail's frame stack. A body that leaves on every pass under a positive
//! count it can fold to a constant never reaches what follows the
//! statement, as 08's Revisions 1201 and 1202 rule for D-ELSE-MUST-LEAVE,
//! so that code lowers unreachable (code.rs ▸ reached).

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
/// its binder's origin (trail_frames.rs; patterns.md Errata 157), and each
/// `every N` handler whose body waits's phase counter, keyed by the
/// handler's origin (trail_code.rs ▸ every_phase).
#[derive(Clone, Debug, Default)]
pub(crate) struct Counters {
    pub repeats: HashMap<Origin, (u16, Scalar)>,
    pub ends: HashMap<Origin, (u16, Scalar)>,
    pub locals: HashMap<Origin, crate::trail_frames::TrailLocal>,
    pub phases: HashMap<Origin, Phase>,
    pub walks: HashMap<Origin, WalkBytes>,
}

/// A `for` over a pool or a protocol whose body waits, in a trail's code
/// (patterns.md Errata 256): where its cursor is parked across a wait
/// (the item's address and the walk's count, 3 bytes), and where its
/// snapshot of the walked slots' generations starts, one byte a slot of
/// every group it can walk, keyed by the `for`'s origin.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WalkBytes {
    pub park: u16,
    pub snap: u16,
    pub snap_len: u16,
}

/// An `every N` handler's phase counter, which counts its trigger's ticks
/// while its body waits (04 §3; question 809 (a)): its offset, its type,
/// and N.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Phase {
    pub offset: u16,
    pub ty: Scalar,
    pub n: u16,
}

/// Whether an `every N` handler's body can wait, so its phase is kept in
/// a counter of its own (an unread construct counts as one).
pub(crate) fn every_waits(p: &ast::Program, h: &ast::Handler) -> bool {
    matches!(h.trigger, ast::Trigger::Every(_)) && body_can_wait(p, &h.body.block)
}

/// The slots a walk over `src` can visit, for its snapshot (WalkBytes):
/// a named pool's group's, or every group's of a protocol's conforming
/// kinds; None for a walk over a pool parameter.
pub(crate) fn walk_slots(
    m: &crate::model::Model<'_>,
    groups: &[crate::statics::GroupSrc],
    src: &ast::ForSource,
) -> Option<u16> {
    let held = |f: &dyn Fn(&crate::statics::GroupSrc) -> bool| -> u16 {
        groups.iter().filter(|g| f(g)).map(|g| g.capacity).sum()
    };
    match src {
        ast::ForSource::Pool { pool, .. } => match pool.kind {
            ast::ExprKind::Name(ast::Name::Pool(pid)) => Some(held(&|g| g.pool == Some(pid))),
            _ => None,
        },
        ast::ForSource::Protocol { protocol, .. } => {
            let kinds = crate::protocols::conformers(m, *protocol);
            Some(held(&|g| kinds.contains(&g.kind)))
        }
        _ => None,
    }
}

/// Whether any code of the program holds a `cut`.
pub(crate) fn any_cut(p: &ast::Program) -> bool {
    let mut found = false;
    let bodies = p
        .kinds
        .iter()
        .flat_map(|k| std::iter::once(&k.script).chain(k.handlers.iter().map(|h| &h.body)))
        .chain(
            p.scenes
                .iter()
                .flat_map(|s| std::iter::once(&s.script).chain(s.handlers.iter().map(|h| &h.body))),
        )
        .chain(p.callables.iter().map(|c| &c.body));
    for b in bodies {
        visit(&b.block, &mut |s| {
            found |= matches!(s.kind, StmtKind::Cut { .. })
        });
    }
    found
}

/// The N an `every N` counts, clamped as its trail's timer is
/// (trail_code.rs ▸ idle_and_end).
pub(crate) fn every_n(n: u32) -> u16 {
    n.min(u32::from(u16::MAX - 1)) as u16
}

impl Counters {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Places, from `*next` on, each of `held` that `owner` is to keep and
    /// no wait already keeps (held.rs).
    pub(crate) fn hold(
        &mut self,
        m: &crate::model::Model<'_>,
        held: &[crate::held::HeldLocal],
        owner: ldh_ir::lir::ScriptOwner,
        next: &mut u16,
    ) {
        for h in held.iter().filter(|h| h.owner == owner) {
            if self.locals.contains_key(&h.origin) {
                continue;
            }
            // The wider reference form, as for a local a wait keeps; an
            // array of references has leaves only in the program's own.
            let lay = |refs| crate::composite::leaves(m.p, &h.ty, refs);
            let Some(lv) = lay(crate::refs::RefForm::Checked).or_else(|| lay(m.refs)) else {
                continue;
            };
            let bytes = crate::composite::size(&lv);
            let local = crate::trail_frames::TrailLocal {
                offset: *next,
                bytes,
                ty: h.ty.clone(),
            };
            self.locals.insert(h.origin, local);
            *next += bytes;
        }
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
            phases: self.phases,
            walks: self.walks,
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
/// await_fade.rs) and ends, each waiting walk's bytes (`slots` gives the
/// slots a walk's source can visit), then their locals live across a
/// wait (trail_frames.rs), placed from `*next` on.
pub(crate) fn place<'b>(
    p: &ast::Program,
    blocks: impl IntoIterator<Item = &'b ast::Block>,
    slots: &dyn Fn(&ast::ForSource) -> Option<u16>,
    next: &mut u16,
) -> Counters {
    let blocks: Vec<&ast::Block> = blocks.into_iter().collect();
    let mut out = place_task(p, blocks.iter().copied(), next);
    for b in &blocks {
        visit(b, &mut |s| {
            if let StmtKind::For { source, body } = &s.kind
                && body_can_wait(p, body)
                && !out.walks.contains_key(&s.origin)
                && let Some(n) = slots(source)
            {
                out.walks.insert(
                    s.origin,
                    WalkBytes {
                        park: *next,
                        snap: *next + 3,
                        snap_len: n,
                    },
                );
                *next += 3 + n;
            }
        });
    }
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
        if let ast::Trigger::Every(n) = h.trigger
            && every_waits(p, h)
            && blocks.iter().any(|b| std::ptr::eq(*b, &h.body.block))
            && !out.phases.contains_key(&h.origin)
        {
            let n = every_n(n);
            // It starts at N + 1, as the trail's idle timer would
            // (trail_code.rs ▸ idle_and_end).
            let ty = if n < 255 { Scalar::U8 } else { Scalar::U16 };
            out.phases.insert(
                h.origin,
                Phase {
                    offset: *next,
                    ty,
                    n,
                },
            );
            *next += ty.bytes() as u16;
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
    let mut v: Vec<(u16, Scalar, &str, i64)> =
        counters
            .repeats
            .values()
            .map(|&(o, ty)| (o, ty, "repeat", 0))
            .chain(counters.ends.values().map(|&(o, ty)| (o, ty, "end", 0)))
            .chain(
                counters
                    .phases
                    .values()
                    .map(|ph| (ph.offset, ph.ty, "phase", i64::from(ph.n) + 1)),
            )
            .chain(counters.walks.values().flat_map(|w| {
                (0..3 + w.snap_len).map(move |i| (w.park + i, Scalar::U8, "walk", 0))
            }))
            .chain(
                counters.locals.values().flat_map(|l| {
                    (0..l.bytes).map(move |i| (l.offset + i, Scalar::U8, "local", 0))
                }),
            )
            .collect();
    v.sort_by_key(|&(o, _, _, _)| o);
    v.into_iter()
        .map(|(offset, ty, what, start)| ldh_ir::lir::Field {
            name: format!("{what}@{offset}"),
            offset,
            ty,
            start,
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
            visit_reach(self.m, body, &mut |s| {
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
        self.loops.push(LoopExits::Plain {
            head,
            exit,
            jumped: false,
        });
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
        let jumped = matches!(
            self.loops.pop(),
            Some(LoopExits::Plain { jumped: true, .. })
        );
        lowered?;
        let falls = self.reached();
        if falls {
            self.finish(o, Term::Goto(head));
        }
        if waits {
            self.turn = head_turn;
        }
        // A `repeat N` whose N is a positive constant and whose every pass
        // leaves never reaches the block after it (08 Revision 1202): no
        // pass falls out to test the counter again, and no `break` or
        // `continue` in the body jumps anywhere. The test at the head is a
        // real branch, so the exit is the one block its edge does not
        // reach on its own.
        let leaves =
            !falls && !jumped && crate::fold::fold(self.m.p, count).is_some_and(|n| n.raw() > 0);
        if leaves {
            self.no_fall_through();
        } else {
            self.enter(exit);
        }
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
