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

pub(crate) fn first_waits(block: &ast::Block) -> FirstWaits {
    let mut acc = FALLS;
    for s in block {
        if !acc.falls {
            break;
        }
        let f = stmt_first(s);
        acc = FirstWaits {
            falls: f.falls,
            ..acc.union(FirstWaits { falls: false, ..f })
        };
    }
    acc
}

fn stmt_first(s: &ast::Stmt) -> FirstWaits {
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
        StmtKind::Kill(ast::KillTarget::SelfActor) | StmtKind::Goto { .. } => ends,
        // A cut's first wait is its fade's, or its arming, which no raise
        // reaches: every other owner is frozen until it lifts (cuts.rs).
        StmtKind::Cut { .. } => FirstWaits {
            timed: true,
            falls: false,
            ..FirstWaits::default()
        },
        StmtKind::If {
            then, otherwise, ..
        } => {
            let t = first_waits(then);
            match otherwise {
                Some(o) => t.union(first_waits(o)),
                None => t.union(FALLS),
            }
        }
        // A loop's body may run no time, or run and fall back to its head.
        StmtKind::While { body, .. }
        | StmtKind::Repeat { body, .. }
        | StmtKind::For { body, .. } => first_waits(body).union(FALLS),
        StmtKind::Suspend { body, .. } | StmtKind::AllowTear(body) => first_waits(body),
        _ => FALLS,
    }
}
