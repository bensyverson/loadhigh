//! A trail: a handler's or a main script's resumable state, its frames of
//! statements still to run, its locals, and what it waits for (04 ▸ 3, 04 ▸
//! 4).

use std::fmt;

use ldh_ir::Button;
use ldh_syntax::ast::{Block, Expr, Stmt};
use ldh_tables::Scalar;

use crate::value::Val;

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
    Until(Expr<'a>),
    /// A `race` or `par` whose branches wait: the frame on top of the
    /// trail holds each branch's own wait.
    Branches,
    /// A `suspend others` reached while another trail's suspension is in
    /// force: frozen from that statement, it issues at its first turn
    /// after that suspension ends (04 ▸ 5; rulings ▸ Fourteenth round 3).
    Issue,
}

/// What a `for x in …` walks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForOver {
    /// A pool's live slots at loop entry: a slot killed this tick is
    /// skipped when the loop reaches it (04 ▸ 3, kill during iteration).
    Pool,
    /// An array's elements, every one visited; a reference to a killed or
    /// freed actor is visited as it reads.
    Array,
}

/// One level of a trail's control stack.
pub enum Frame<'a> {
    /// A block's statements; `env_len` is the locals' length on entry,
    /// restored on exit.
    Block {
        stmts: Vec<Stmt<'a>>,
        next: usize,
        env_len: usize,
    },
    /// `loop`: re-enters its body each time the body ends.
    Loop {
        body: Block<'a>,
    },
    /// `while c max N`: `count` iterations since entry, or since the last
    /// wait in a script or task (04 ▸ 4).
    While {
        cond: Expr<'a>,
        max: Option<u32>,
        count: u32,
        body: Block<'a>,
    },
    Repeat {
        left: i64,
        body: Block<'a>,
    },
    /// `for x in …`: the values, from loop entry, still to visit.
    For {
        binder: &'a str,
        items: Vec<Val<'a>>,
        over: ForOver,
        next: usize,
        body: Block<'a>,
        env_len: usize,
    },
    /// `for i in a..b`: the values still to visit, `next` up to `end`
    /// exclusive, counted rather than listed; `ty` is the binder's type,
    /// None for a range of literals.
    Range {
        binder: &'a str,
        next: i64,
        end: i64,
        ty: Option<Scalar>,
        body: Block<'a>,
        env_len: usize,
    },
    /// `race` (`all` false) or `par` (`all` true): the branches, the
    /// `finally` body, whether the branches have had their first turn, and
    /// the locals' length at the statement, where each branch's own locals
    /// start.
    Race {
        branches: Vec<Branch<'a>>,
        all: bool,
        finally: Option<Block<'a>>,
        started: bool,
        prefix: usize,
    },
    /// The end of a `suspend others` body: one level of the trail's
    /// suspension ends when this frame is left, by any path (04 ▸ 5).
    Suspend,
    /// A `suspend others` not yet issued (Wait::Issue): its body runs
    /// once it issues.
    Issue {
        body: Block<'a>,
    },
}

impl<'a> Frame<'a> {
    pub fn block(body: Block<'a>, env_len: usize) -> Self {
        Frame::Block {
            stmts: body.stmts().collect(),
            next: 0,
            env_len,
        }
    }

    pub fn is_loop(&self) -> bool {
        matches!(
            self,
            Frame::Loop { .. }
                | Frame::While { .. }
                | Frame::Repeat { .. }
                | Frame::For { .. }
                | Frame::Range { .. }
        )
    }
}

/// One branch of a `race` or `par`: its frames, its own locals (swapped
/// in above the statement's while it runs), its wait, and whether it is
/// done.
pub struct Branch<'a> {
    pub frames: Vec<Frame<'a>>,
    pub locals: Vec<(&'a str, Val<'a>)>,
    pub wait: Option<Wait<'a>>,
    pub done: bool,
}

/// Locals and parameters, innermost last. A call's frame starts at a base
/// index: names below it belong to the caller.
#[derive(Default)]
pub struct Env<'a> {
    pub slots: Vec<(&'a str, Val<'a>)>,
}

impl<'a> Env<'a> {
    /// The index of `name` at or above `base`, innermost first.
    pub fn find(&self, name: &str, base: usize) -> Option<usize> {
        (base..self.slots.len())
            .rev()
            .find(|&i| self.slots[i].0 == name)
    }

    pub fn push(&mut self, name: &'a str, v: Val<'a>) {
        self.slots.push((name, v));
    }
}

/// A trail's whole state.
pub struct Trail<'a> {
    pub file: usize,
    pub frames: Vec<Frame<'a>>,
    pub env: Env<'a>,
    /// None until the trail first runs, and while it runs.
    pub wait: Option<Wait<'a>>,
}

impl<'a> Trail<'a> {
    /// A trail that will run `stmts` with `locals` bound.
    pub fn new(file: usize, stmts: Vec<Stmt<'a>>, locals: Vec<(&'a str, Val<'a>)>) -> Self {
        let env_len = locals.len();
        Trail {
            file,
            frames: vec![Frame::Block {
                stmts,
                next: 0,
                env_len,
            }],
            env: Env { slots: locals },
            wait: None,
        }
    }
}
