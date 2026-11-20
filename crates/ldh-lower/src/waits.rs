//! The `waits` fact as the lowering reads it off the code (06 ▸ Trails:
//! none, untimed or timed), which it asserts against the checker's, and
//! which waits an entry into a handler can leave first, which decides a
//! raise (patterns.md ▸ K8 raise).

use ldh_check::Waits;
use ldh_ir::ast::{self, StmtKind, WaitFor};

fn rank(w: Waits) -> u8 {
    match w {
        Waits::Never => 0,
        Waits::Untimed => 1,
        Waits::Timed => 2,
    }
}

fn max(a: Waits, b: Waits) -> Waits {
    if rank(b) > rank(a) { b } else { a }
}

/// The fact for a body, or None where it holds a construct this slice
/// does not read (an `await`), which the code lowering refuses
/// by name; the checker's fact stands there. A call never waits: a
/// `proc` that reaches a wait is D-PROC-WAITS, a `fn` cannot, a task is
/// called only under `await`, and the built-in waits are `await`s too
/// (races.rs ▸ record_waits reads it so; review rv148 counted a call as a
/// wait, which refused a `repeat` around one in a `proc`).
pub(crate) fn body_waits(p: &ast::Program, block: &ast::Block) -> Option<Waits> {
    let mut w = Waits::Never;
    for s in block {
        w = max(w, stmt_waits(p, s)?);
    }
    Some(w)
}

pub(crate) fn stmt_waits(p: &ast::Program, s: &ast::Stmt) -> Option<Waits> {
    let blocks = |bs: &[&ast::Block]| -> Option<Waits> {
        let mut w = Waits::Never;
        for b in bs {
            w = max(w, body_waits(p, b)?);
        }
        Some(w)
    };
    Some(match &s.kind {
        StmtKind::Wait(WaitFor::Frames(_)) => Waits::Timed,
        StmtKind::Wait(_) => Waits::Untimed,
        // A cut waits N ticks, or 1 (cuts.rs); its body may not wait.
        StmtKind::Cut { body, .. } => max(Waits::Timed, blocks(&[body])?),
        StmtKind::Await(_) => return None,
        StmtKind::Let { value, .. } | StmtKind::Assign { value, .. }
            if matches!(value.kind, ast::ExprKind::Await(_)) =>
        {
            return None;
        }
        StmtKind::If {
            then, otherwise, ..
        } => {
            let mut bs = vec![then];
            bs.extend(otherwise.iter());
            blocks(&bs)?
        }
        StmtKind::Guard { otherwise, .. } => blocks(&[otherwise])?,
        StmtKind::Match { arms, .. } => blocks(&arms.iter().map(|a| &a.body).collect::<Vec<_>>())?,
        StmtKind::While { body, .. }
        | StmtKind::Repeat { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::Suspend { body, .. }
        | StmtKind::AllowTear(body) => blocks(&[body])?,
        StmtKind::Race { branches, finally } | StmtKind::Par { branches, finally } => {
            let mut bs: Vec<&ast::Block> = branches.iter().collect();
            bs.extend(finally.iter());
            blocks(&bs)?
        }
        StmtKind::Spawn {
            otherwise: Some(b), ..
        } => blocks(&[b])?,
        _ => Waits::Never,
    })
}

/// Which waits an entry can leave first, and whether it can end without
/// waiting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FirstWaits {
    pub timed: bool,
    pub yields: bool,
    /// `wait press` or `wait release`.
    pub edge: bool,
    pub until: bool,
    /// The block can run to its end (or out of the trail) without waiting.
    pub falls: bool,
}

impl FirstWaits {
    /// Whether the entry can leave a wait the K8 raise must lift.
    pub fn raisable(&self) -> bool {
        self.timed || self.yields || self.edge
    }

    /// Whether the raise must tell a `wait until` apart from the others.
    pub fn mixed(&self) -> bool {
        self.until && self.raisable()
    }

    fn union(self, o: FirstWaits) -> FirstWaits {
        FirstWaits {
            timed: self.timed || o.timed,
            yields: self.yields || o.yields,
            edge: self.edge || o.edge,
            until: self.until || o.until,
            falls: self.falls || o.falls,
        }
    }
}

const FALLS: FirstWaits = FirstWaits {
    timed: false,
    yields: false,
    edge: false,
    until: false,
    falls: true,
};

/// The waits `block` can leave first. An `await` of a task leaves the
/// task body's (the task is lowered inline in the awaiting trail,
/// tasks.rs), and a built-in `await` the wait its lowering leaves first:
/// review rv167 F2 read every `await` as no wait, so a handler an `emit`
/// entered from ahead of it, whose first wait was a task's `yield`, was
/// never raised and resumed in the emit's own tick.
pub(crate) fn first_waits(p: &ast::Program, block: &ast::Block) -> FirstWaits {
    First {
        p,
        tasks: Vec::new(),
    }
    .block(block)
}

/// [`first_waits`]'s walk; `tasks` the tasks it is inside, so a task that
/// awaits itself (which the checker refuses) cannot loop it.
struct First<'p> {
    p: &'p ast::Program,
    tasks: Vec<usize>,
}

impl First<'_> {
    fn block(&mut self, block: &ast::Block) -> FirstWaits {
        let mut acc = FALLS;
        for s in block {
            if !acc.falls {
                break;
            }
            let f = self.stmt(s);
            acc = FirstWaits {
                falls: f.falls,
                ..acc.union(FirstWaits { falls: false, ..f })
            };
        }
        acc
    }

    fn stmt(&mut self, s: &ast::Stmt) -> FirstWaits {
        let ends = FirstWaits {
            falls: false,
            ..FirstWaits::default()
        };
        match &s.kind {
            StmtKind::Wait(w) => FirstWaits {
                timed: matches!(w, WaitFor::Frames(_)),
                yields: matches!(w, WaitFor::Yield),
                edge: matches!(w, WaitFor::Press(_) | WaitFor::Release(_)),
                until: matches!(w, WaitFor::Until(_)),
                falls: false,
            },
            StmtKind::Await(w) => self.wait(w),
            StmtKind::Let { value, .. } | StmtKind::Assign { value, .. } => match &value.kind {
                ast::ExprKind::Await(w) => self.wait(w),
                _ => FALLS,
            },
            StmtKind::Kill(ast::KillTarget::SelfActor) | StmtKind::Goto { .. } => ends,
            // A cut's first wait is its fade's, or its arming, which no
            // raise reaches: every other owner is frozen until it lifts
            // (cuts.rs).
            StmtKind::Cut { .. } => FirstWaits {
                timed: true,
                falls: false,
                ..FirstWaits::default()
            },
            StmtKind::If {
                then, otherwise, ..
            } => {
                let t = self.block(then);
                match otherwise {
                    Some(o) => t.union(self.block(o)),
                    None => t.union(FALLS),
                }
            }
            // A loop's body may run no time, or run and fall back to its
            // head.
            StmtKind::While { body, .. }
            | StmtKind::Repeat { body, .. }
            | StmtKind::For { body, .. } => self.block(body).union(FALLS),
            StmtKind::Suspend { body, .. } | StmtKind::AllowTear(body) => self.block(body),
            _ => FALLS,
        }
    }

    /// An `await`'s first waits: a task's body's; a fade's `wait 1` per
    /// step (none for a constant 0 frames, await_fade.rs); a `say`'s,
    /// `dialog`'s or `menu`'s `yield` per step, which may end at its first
    /// step (text_waits.rs).
    fn wait(&mut self, w: &ast::Wait) -> FirstWaits {
        match w {
            ast::Wait::Task(call) => {
                let ast::Callee::Task(id) = call.callee else {
                    return FALLS;
                };
                let id = id.index();
                if self.tasks.contains(&id) {
                    return FALLS;
                }
                self.tasks.push(id);
                let p = self.p;
                let f = self.block(&p.callables[id].body.block);
                self.tasks.pop();
                f
            }
            ast::Wait::Fade { frames, .. } => match crate::fold::fold(self.p, frames) {
                Some(v) if v.raw() == 0 => FALLS,
                Some(_) => FirstWaits {
                    timed: true,
                    falls: false,
                    ..FirstWaits::default()
                },
                None => FirstWaits {
                    timed: true,
                    ..FALLS
                },
            },
            ast::Wait::Say { .. } | ast::Wait::Dialog { .. } | ast::Wait::Menu(_) => FirstWaits {
                yields: true,
                ..FALLS
            },
        }
    }
}
