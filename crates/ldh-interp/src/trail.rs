//! A trail: a handler's or a main script's resumable state, its frames of
//! typed statements still to run (design part 12 ▸ The typed AST), its
//! locals, and what it waits for (04 ▸ 3, 04 ▸ 4).

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

use ldh_ir::Button;
use ldh_ir::ast::{Expr, LocalSlot, ParamIx, Stmt, Suspended};
use ldh_tables::Scalar;

use crate::value::Val;

/// Whether the code running now is inside an `allow tear { }` block
/// (question 518): `now` is true while the frames run innermost (a race
/// branch's, a called body's, an `emit`'s handler's, a `finally`'s) hold
/// the block's marker, or while the code that started that run was itself
/// inside one (`outer`). It belongs to the running [`crate::exec::Exec`],
/// so it starts false at every trail's turn and every phase 5 abort and
/// ends with them; inside one, every run of frames and every abort is
/// scoped by [`Opted::enter`] and [`Opted::restore`], so an opt-in ends
/// with the frames that hold the marker however they are left (review
/// rv97 F1). Outside any run both are false, so the runtime's own writes
/// (a map draw, the stream) are not opted in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Opted {
    outer: bool,
    pub now: bool,
}

impl Opted {
    /// A run of frames starts: what started it is its `outer`. Gives what
    /// to [`Opted::restore`] when the run ends.
    pub fn enter(&mut self) -> Opted {
        let saved = *self;
        self.outer = self.now;
        saved
    }

    pub fn restore(&mut self, saved: Opted) {
        *self = saved;
    }

    /// `now` for frames that hold the block's marker or not.
    pub fn note(&mut self, inside: bool) {
        self.now = self.outer || inside;
    }
}

/// Which of its owner's trails: a handler by declaration index, or the
/// main script.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TrailLabel {
    Handler(usize),
    Main,
}

impl fmt::Display for TrailLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TrailLabel::Handler(i) => write!(f, "h{i}"),
            TrailLabel::Main => f.write_str("main"),
        }
    }
}

/// What a waiting trail waits for.
#[derive(Clone, Copy)]
pub enum Wait<'a> {
    /// `wait N` and `yield`: due at tick `until`; `since` is the tick it was
    /// entered, so a freeze in that same tick does not count it (04 ▸ 5).
    Tick {
        until: u32,
        since: u32,
    },
    /// `wait press b`: a press in a tick after `since` (04 ▸ 3, rulings ▸
    /// Nineteenth round 4).
    Press {
        button: Button,
        since: u32,
    },
    Release {
        button: Button,
        since: u32,
    },
    /// `wait until c`, tested at the trail's turn.
    Until(&'a Expr),
    /// A `race` or `par` whose branches wait: the frame on top of the
    /// trail holds each branch's own wait.
    Branches,
    /// A `suspend others` reached while another trail's suspension is in
    /// force: frozen from that statement, it issues at its first turn
    /// after that suspension ends (04 ▸ 5; rulings ▸ Fourteenth round 3).
    Issue,
    /// A test's own statement (07 ▸ `ldh test`), which the test runner
    /// carries out between ticks (test_run.rs): only a `test` body reaches
    /// one, so a trail that did would never be due.
    Harness(&'a Stmt),
}

/// What a `for x in …` walks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForOver {
    /// A pool's live slots at loop entry: a slot killed this tick is
    /// skipped when the loop reaches it (04 ▸ 3, kill during iteration).
    Pool,
    /// An array's elements, every one visited; a reference to a killed or
    /// freed actor is visited as it reads. `for (i, x) in arr` binds `i`
    /// to each element's index, an integer of this scalar (03 ▸ Arrays).
    Array(Option<(Key, ldh_tables::Scalar)>),
    /// A table's rows' records, every one visited; `for (k, r) in t` binds
    /// `k` to each row, an integer of this scalar (03 ▸ Tables).
    Table(Option<(Key, ldh_tables::Scalar)>),
}

/// A block of typed statements.
pub type Stmts<'a> = &'a [Stmt];

/// One level of a trail's control stack.
pub enum Frame<'a> {
    /// A block's statements; `env_len` is the locals' length on entry,
    /// restored on exit.
    Block {
        stmts: Stmts<'a>,
        next: usize,
        env_len: usize,
    },
    /// `while c max N` (and `loop`, `while true`): `count` iterations
    /// since entry, or since the last wait in a script or task (04 ▸ 4).
    While {
        cond: &'a Expr,
        max: Option<u32>,
        count: u32,
        body: Stmts<'a>,
    },
    Repeat {
        left: i64,
        body: Stmts<'a>,
    },
    /// `for x in …`: the values, from loop entry, still to visit.
    For {
        binder: Key,
        items: Vec<Val>,
        over: ForOver,
        next: usize,
        body: Stmts<'a>,
        env_len: usize,
    },
    /// `for i in a..b`: the values still to visit, `next` up to `end`
    /// exclusive, counted rather than listed; `ty` is the binder's type,
    /// the bounds' one type in the typed AST.
    Range {
        binder: Key,
        next: i64,
        end: i64,
        ty: Scalar,
        body: Stmts<'a>,
        env_len: usize,
    },
    /// `race` (`all` false) or `par` (`all` true): the branches, the
    /// `finally` body, whether the branches have had their first turn, and
    /// the locals' length at the statement, where each branch's own locals
    /// start.
    Race {
        branches: Vec<Branch<'a>>,
        all: bool,
        finally: Option<Stmts<'a>>,
        started: bool,
        prefix: usize,
        /// An `await`ed task's frame (task.rs): its one branch is the
        /// task's body, found from `prefix`, and where its result goes.
        task: Option<crate::task::TaskEnd<'a>>,
    },
    /// The end of a `suspend` body: its level of the trail's suspension,
    /// freezing `which`, ends when this frame is left, by any path (04 ▸
    /// 5).
    Suspend {
        which: &'a Suspended,
    },
    /// A `cut` not yet issued (Wait::Issue): it issues, or waits to,
    /// when stepped (cut.rs).
    Cut {
        stmt: &'a Stmt,
    },
    /// The start of an `allow tear { }` body: a write made while this
    /// frame is on the trail opts its group in (queue.rs ▸ Opted).
    AllowTear,
    /// A built-in wait (`say`, `fade`, `menu`, `dialog`) in progress,
    /// stepped once a tick (waits.rs).
    Builtin(Box<crate::waits::Builtin<'a>>),
    /// A `suspend` not yet issued (Wait::Issue): its body runs once it
    /// issues.
    Issue {
        body: Stmts<'a>,
        /// What it freezes: `others`, or the kinds it names
        /// (memory.rs ▸ Suspension).
        which: &'a Suspended,
    },
}

impl<'a> Frame<'a> {
    pub fn block(stmts: Stmts<'a>, env_len: usize) -> Self {
        Frame::Block {
            stmts,
            next: 0,
            env_len,
        }
    }

    /// Whether `frames` hold an `allow tear { }` body.
    pub fn tear_allowed(frames: &[Frame<'_>]) -> bool {
        frames.iter().any(|f| matches!(f, Frame::AllowTear))
    }

    pub fn is_loop(&self) -> bool {
        matches!(
            self,
            Frame::While { .. } | Frame::Repeat { .. } | Frame::For { .. } | Frame::Range { .. }
        )
    }
}

/// One branch of a `race` or `par`: its frames, its own locals (swapped
/// in above the statement's while it runs), its wait, and whether it is
/// done.
pub struct Branch<'a> {
    pub frames: Vec<Frame<'a>>,
    pub locals: Vec<Slot>,
    pub wait: Option<Wait<'a>>,
    pub done: bool,
}

/// What a local or parameter is bound by: the typed AST's slot of its
/// body (hidden locals included), or its callable's parameter index.
/// Every binder has a slot of its own, so a slot needs no shadowing rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Local(LocalSlot),
    Param(ParamIx),
}

/// One binding's identity, fresh at every bind across the whole process,
/// so a stored template's hole tells the binding it named from a later
/// one at the same index with the same key: a later call's frame laid at
/// the same depth, a later turn of a loop, a new member of a reused pool
/// slot running the same script (text.rs ▸ still_there).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Birth(u64);

impl Birth {
    pub fn fresh() -> Birth {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Birth(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// A local or parameter bound: its key, its value and its binding's
/// identity.
pub type Slot = (Key, Val, Birth);

/// Locals and parameters, innermost last. A call's frame starts at a base
/// index: keys below it belong to the caller.
#[derive(Default)]
pub struct Env {
    pub slots: Vec<Slot>,
}

impl Env {
    /// An env with `locals` bound, each a fresh binding.
    pub fn with(locals: Vec<(Key, Val)>) -> Env {
        let mut env = Env::default();
        env.bind(locals);
        env
    }

    /// Binds each of `locals` in turn, a fresh binding each.
    pub fn bind(&mut self, locals: Vec<(Key, Val)>) {
        self.slots
            .extend(locals.into_iter().map(|(k, v)| (k, v, Birth::fresh())));
    }

    /// The index of `key` at or above `base`, innermost first.
    pub fn find(&self, key: Key, base: usize) -> Option<usize> {
        (base..self.slots.len())
            .rev()
            .find(|&i| self.slots[i].0 == key)
    }

    pub fn push(&mut self, key: Key, v: Val) {
        self.slots.push((key, v, Birth::fresh()));
    }
}

/// A trail's whole state.
pub struct Trail<'a> {
    pub frames: Vec<Frame<'a>>,
    pub env: Env,
    /// None until the trail first runs, and while it runs.
    pub wait: Option<Wait<'a>>,
}

impl<'a> Trail<'a> {
    /// A trail that will run `stmts` with `locals` bound.
    pub fn new(stmts: Stmts<'a>, locals: Vec<(Key, Val)>) -> Self {
        let env_len = locals.len();
        Trail {
            frames: vec![Frame::block(stmts, env_len)],
            env: Env::with(locals),
            wait: None,
        }
    }
}
