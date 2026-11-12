//! One body's own effects, before its callees': the places it writes and
//! reads, its primitive waits, the calls it makes and the kinds it kills.
//!
//! Every read of state is a name (`g`, `hp`), a field (`b.hp`), a
//! template hole, or a built-in's; every write is an assignment's place, a
//! call's `&place`, a statement's device, or a built-in's. Each goes
//! through storage.rs, which names it or says it cannot, and a place it
//! cannot name makes the facts incomplete; nothing is dropped.

use std::collections::{HashMap, HashSet};

use ldh_syntax::ast::{Arg, Node, Place};
use ldh_syntax::{NodeKind, TokenKind};

use super::body::Body;
use super::calls::{Call, Callee};
use super::env::Env;
use super::facts::{Device, Target, Waits};
use super::fontwait::text_font;
use super::names;
use super::scope::Scope;
use super::site::{CallPos, StmtSite};
use super::storage::Storage;
use super::walk::{NodeId, id};
use crate::program::{CheckedProgram, Resolution};
use crate::symbols::Def;
use crate::ty::Ty;

// Not `local/calls.rs`: the repo ignores every `local/` directory.
#[path = "local_args.rs"]
mod args;
#[path = "local_calls.rs"]
mod calls;
#[path = "local_chain.rs"]
mod chain;
#[path = "local_methods.rs"]
mod methods;
#[path = "local_record.rs"]
mod record;

/// A primitive wait (a wait statement, `yield`, `cut`, `text` in a
/// variable font, or an awaited built-in): where, what it is, and how it
/// counts.
#[derive(Clone, Copy)]
pub(crate) struct Wait<'a> {
    pub node: Node<'a>,
    pub waits: Waits,
}

/// What a `kill` kills.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Killed {
    Kind(String),
    Protocol(String),
}

#[derive(Default)]
pub(crate) struct Local<'a> {
    pub writes: Vec<(Target, Node<'a>)>,
    pub reads: Vec<Target>,
    pub waits: Vec<Wait<'a>>,
    pub calls: Vec<Call<'a>>,
    /// Each awaited call's index in `calls`, by its node.
    pub awaited: HashMap<NodeId, usize>,
    pub kills: Vec<(Killed, Node<'a>)>,
    pub complete: bool,
    /// Each write whose place the facts cannot name, at its node, with
    /// the place's text: still a write, for D-FN-IMPURE.
    pub unplaced: Vec<(Node<'a>, &'a str)>,
    /// Each by-value argument of a declared callee that names a place
    /// beyond the body's locals (ruling 38's exclusivity; by_value.rs).
    pub passed: Vec<args::Passed<'a>>,
    /// Every statement of the body, for the calls' sites.
    pub stmts: Vec<StmtSite<'a>>,
    /// The nodes of `waits`, so a later pass asks whether a statement is a
    /// primitive wait from the same record.
    wait_nodes: HashSet<NodeId>,
}

impl Local<'_> {
    /// Whether `n` is one of the body's primitive waits.
    pub fn primitive_wait(&self, n: Node<'_>) -> bool {
        self.wait_nodes.contains(&id(n))
    }
}

/// How the walk reaches a node: the position a call there would take, its
/// innermost statement, and whether it runs conditionally within it.
#[derive(Clone, Copy)]
struct Frame {
    pos: CallPos,
    stmt: Option<usize>,
    cond: bool,
    /// The any/all predicate `it` names here (scope.rs ▸ open_it).
    it: Option<usize>,
    /// The byte range of the template hole the node is in, if any.
    hole: Option<(usize, usize)>,
    /// On the chain heading a `??` that is a whole right-hand side, whose
    /// calls count as that right-hand side (local_chain.rs).
    head: bool,
}

/// A step of the walk: visit a node, or, once a call's arguments are
/// walked, record what follows them.
enum Step<'a> {
    Visit(Node<'a>, Frame),
    /// The call at this index of `calls` runs, its arguments evaluated.
    Leave(usize, Frame),
    /// A read that follows what the visit queued before it: a field
    /// expression's field, after its base; a compound assignment's target,
    /// after the target's indices and before its value.
    Read(Storage, Frame),
}

pub(crate) fn local<'a>(program: &CheckedProgram<'a>, body: &Body<'a>, env: &Env<'_>) -> Local<'a> {
    let top = Frame {
        pos: CallPos::Whole,
        stmt: None,
        cond: false,
        it: None,
        hole: None,
        head: false,
    };
    let mut w = Walker {
        program,
        body,
        env,
        scope: Scope::of_body(program, body),
        out: Local {
            complete: true,
            ..Local::default()
        },
        queued: Vec::new(),
        leaves: Vec::new(),
        written: HashSet::new(),
        read: HashSet::new(),
        cur: top,
    };
    // An explicit stack rather than recursion, so an expression as deep as
    // the parser allows costs no call stack. Each visit queues its
    // children in source order; they go on the stack reversed, so the walk
    // stays in source order, and a statement's events are in evaluation
    // order: a call follows its arguments.
    //
    // A handler's conditions come first: the runtime evaluates them each
    // tick, outside any statement, so a call there has no line before it
    // to move to, and runs as often as the conditions are tested.
    let cond = Frame {
        pos: CallPos::Inner,
        cond: true,
        ..top
    };
    let mut stack: Vec<Step<'a>> = body
        .stmts
        .iter()
        .rev()
        .map(|s| Step::Visit(s.syntax(), top))
        .chain(body.conds.iter().rev().map(|&c| Step::Visit(c, cond)))
        .collect();
    while let Some(step) = stack.pop() {
        match step {
            Step::Visit(n, frame) => {
                w.enter(n, frame);
                w.visit(n);
                // A call's leave follows everything its visit queued.
                let leaves = std::mem::take(&mut w.leaves);
                w.queued.extend(leaves);
            }
            Step::Leave(i, frame) => {
                w.cur = frame;
                w.leave(i);
            }
            Step::Read(s, frame) => {
                w.cur = frame;
                w.read_storage(s);
            }
        }
        stack.extend(w.queued.drain(..).rev());
    }
    w.out
}

struct Walker<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    body: &'p Body<'a>,
    env: &'p Env<'p>,
    scope: Scope<'p, 'a>,
    out: Local<'a>,
    /// The steps the current visit leaves for the walk, in order.
    queued: Vec<Step<'a>>,
    /// The leaves of the calls the current visit records, queued after
    /// their arguments.
    leaves: Vec<Step<'a>>,
    /// The targets in `out.writes` and `out.reads`, for a linear walk.
    written: HashSet<Target>,
    read: HashSet<Target>,
    /// The frame of the node being visited.
    cur: Frame,
}

impl<'a> Walker<'_, 'a> {
    /// Queues child `c` of the node being visited at position `pos`.
    fn queue(&mut self, c: Node<'a>, pos: CallPos, cond: bool) {
        let it = self.cur.it;
        self.queue_in(c, pos, cond, it);
    }

    /// [`Walker::queue`], where `it` names predicate `it` (scope.rs).
    fn queue_in(&mut self, c: Node<'a>, pos: CallPos, cond: bool, it: Option<usize>) {
        let pos = if c.kind() == NodeKind::Block {
            CallPos::Whole
        } else {
            pos
        };
        let cond = self.cur.cond || cond;
        self.queued.push(Step::Visit(
            c,
            Frame {
                pos,
                cond,
                it,
                head: false,
                ..self.cur
            },
        ));
    }

    fn children(&mut self, n: Node<'a>, pos: CallPos) {
        use NodeKind as N;
        // The children from this one on run when, or as often as, the
        // statement does not: a condition evaluated each iteration or tick
        // (`while`, `wait until`), a match arm, an if-expression's
        // branches (its condition always runs), and the right operand of
        // `&&` or `||` (the left always runs). `wait N` reads N once (04
        // §3).
        let cond_from = match n.kind() {
            N::WhileStmt | N::Arm => Some(0),
            N::WaitStmt if n.tokens().any(|t| t.text(n.source) == "until") => Some(0),
            N::IfExpr => Some(1),
            N::BinExpr if n.has_token(TokenKind::AmpAmp) || n.has_token(TokenKind::PipePipe) => {
                Some(1)
            }
            _ => None,
        };
        // A spawn's arguments: a full pool fails the spawn at the statement
        // (04 ▸ 3), and whether they are evaluated then is not designed.
        let spawn = matches!(n.kind(), N::SpawnStmt | N::SpawnExpr);
        let last = n.children().count().saturating_sub(1);
        let mut past_block = false;
        for (i, c) in n.children().enumerate() {
            let cond = cond_from.is_some_and(|k| i >= k) || spawn && c.kind() == N::Args;
            let p = match n.kind() {
                N::Block => CallPos::Whole,
                // The arm's expression, after its pattern and guard.
                N::Arm if i == last && i > 0 => CallPos::Arm,
                _ => pos,
            };
            // Past an if statement's first block, a condition is an `else
            // if`'s, evaluated only when the branches before it fail; past
            // a condition's first clause, a clause is evaluated only when
            // those before it hold (an `if`'s or a guard's chain).
            let chained = i > 0 && c.kind() != N::Block;
            let else_if = matches!(n.kind(), N::IfStmt | N::GuardStmt) && (past_block || chained);
            past_block |= c.kind() == N::Block;
            self.queue(c, p, cond || else_if);
        }
    }

    fn visit(&mut self, n: Node<'a>) {
        use NodeKind as N;
        let pos = self.cur.pos;
        match n.kind() {
            N::CallStmt => {
                if let Some(p) = n.child(N::Place) {
                    self.place_call(n, Place(p), None, CallPos::Whole);
                }
                self.args(n);
            }
            N::CallExpr => {
                let callee = n.children().next();
                match callee {
                    Some(c) if c.kind() == N::NameRef => {
                        let name = c.words().next().map_or("", |w| w.text);
                        let kind = self.callee_of(c, name);
                        self.call(name, kind, n, None, pos);
                        if kind == Callee::Builtin && matches!(name, "any" | "all") {
                            self.predicate(n);
                            return;
                        }
                    }
                    // `.Fight(target: t)` builds a variant: no effect.
                    Some(c) if c.kind() == N::ImplicitMember => {}
                    Some(c) if c.kind() == N::FieldExpr => self.method_expr(n, c, pos),
                    Some(_) => self.incomplete(),
                    None => {}
                }
                self.args(n);
            }
            N::AwaitStmt | N::AwaitExpr => {
                let kw = n
                    .tokens()
                    .find(|t| t.text(n.source) == "await")
                    .map(|t| (t.start, t.end()));
                if let Some(w) = n.child(N::WaitExpr) {
                    if let Some(p) = w.child(N::Place) {
                        self.place_call(w, Place(p), kw, CallPos::Whole);
                    } else if let Some(word) = w.words().next() {
                        self.builtin(word.text, w, true);
                    }
                    self.args(w);
                    for c in w.children().filter(|c| c.kind() != N::Args) {
                        self.queue(c, CallPos::Inner, false);
                    }
                }
            }
            N::WaitStmt => {
                let untimed = n
                    .tokens()
                    .any(|t| matches!(t.text(n.source), "until" | "press" | "release"));
                self.wait(
                    n,
                    if untimed {
                        Waits::Untimed
                    } else {
                        Waits::Timed
                    },
                );
                self.children(n, CallPos::Inner);
            }
            N::YieldStmt => self.wait(n, Waits::Untimed),
            N::CutStmt => {
                // A cut's timeline counts ticks (04 ▸ 7), so its trail has a
                // timer (rulings ▸ Twenty-fifth round 8).
                self.wait(n, Waits::Timed);
                self.children(n, CallPos::Inner);
            }
            N::Assign => {
                if let Some(p) = n.child(N::Place) {
                    let to = self.place_write(Place(p), n);
                    self.children(p, CallPos::Inner);
                    // `x op= e` reads x before it evaluates e (04 §6).
                    if compound(n) {
                        self.queued.push(Step::Read(to, self.cur));
                    }
                }
                for c in n.children().filter(|c| c.kind() != N::Place) {
                    self.queue(c, CallPos::Whole, false);
                }
            }
            N::LetStmt | N::VarStmt => self.children(n, CallPos::Whole),
            N::PlayStmt => self.device(Device::Sound, n),
            N::MusicStmt => self.device(Device::Music, n),
            N::TextStmt => {
                // A variable font draws over ticks (04 §7 ▸ Fonts in text);
                // `speed N` counts them, and without it the game's typing
                // speed does.
                if text_font(n).is_some_and(|f| self.env.variable_fonts.contains(f)) {
                    self.wait(n, Waits::Timed);
                }
                self.device(Device::Background, n)
            }
            N::SpawnStmt | N::SpawnExpr => {
                // The spawn sets the new actor's fields from its kind's
                // defaults, reading what they read (04 ▸ 3: at the
                // statement).
                let kind = n.words().nth(1).map_or("", |w| w.text);
                match self.env.spawn_reads.get(kind) {
                    Some(reads) => {
                        for s in reads.clone() {
                            self.read_storage(s);
                        }
                    }
                    None => self.incomplete(),
                }
                self.device(Device::Actors, n)
            }
            N::EmitStmt => self.device(Device::Events, n),
            N::GotoStmt => self.device(Device::Scene, n),
            N::AnimStmt => {
                match self.body.actor {
                    Some(a) => {
                        let t = Target::Field {
                            owner: a.to_owned(),
                            field: "anim".to_owned(),
                        };
                        self.write(t, n);
                    }
                    None => self.incomplete(),
                }
                self.children(n, CallPos::Inner);
            }
            N::KillStmt => {
                self.kill(n);
                self.device(Device::Actors, n);
            }
            N::NameRef => {
                let name = n.words().next().map_or("", |w| w.text);
                if let Some(s) = self.scope.name_read(self.resolution(n), name) {
                    self.read_storage(s);
                }
            }
            N::CoalesceExpr => self.coalesce(n, pos),
            N::IndexExpr if self.cur.head => self.link_children(n),
            N::FieldExpr | N::OptFieldExpr => {
                self.link_children(n);
                // The field is read after its base is evaluated.
                for s in self.scope.field_read(n) {
                    self.queued.push(Step::Read(s, self.cur));
                }
            }
            N::Hole => {
                // A call in a hole stands inside its string, where no fix
                // can hoist it (03 ▸ Templates); hoist.rs reads this.
                self.cur.hole = Some(n.range());
                self.children(n, CallPos::Inner);
            }
            _ => self.children(n, CallPos::Inner),
        }
    }

    fn args(&mut self, call: Node<'a>) {
        if let Some(args) = call.child(NodeKind::Args) {
            self.children(args, CallPos::Inner);
        }
    }

    /// The arguments of `any(pool, predicate)` or `all(…)`: the pool once,
    /// then the predicate once per live actor, stopping early, and never
    /// for an empty pool (05 ▸ core), with `it` naming the actor.
    fn predicate(&mut self, call: Node<'a>) {
        let Some(args) = call.child(NodeKind::Args) else {
            return;
        };
        let mut it = None;
        for (i, a) in args.children().enumerate() {
            if i == 0 {
                let ty = self.element_ty(a);
                it = Some(self.scope.open_it(ty));
                self.queue(a, CallPos::Inner, false);
            } else {
                self.queue_in(a, CallPos::Inner, true, it);
            }
        }
    }

    /// The element type of the pool, protocol or array argument `a`.
    fn element_ty(&self, a: Node<'_>) -> Ty {
        let Some(e) = Arg::cast(a).and_then(|a| a.value()).map(|e| e.syntax()) else {
            return Ty::Unknown;
        };
        let name = e.words().next().map_or("", |w| w.text);
        match (self.scope.ty(e), self.resolution(e)) {
            (Ty::Array(t, _) | Ty::Ring(t, _), _) => *t,
            (_, Some(Resolution::Item(Def::Pool))) => self
                .program
                .symbols
                .pools
                .get(name)
                .map_or(Ty::Unknown, |(k, _)| Ty::Kind((*k).to_owned())),
            (_, Some(Resolution::Item(Def::Protocol))) => Ty::Protocol(name.to_owned()),
            (_, Some(Resolution::Item(Def::Kind))) => Ty::Kind(name.to_owned()),
            _ => Ty::Unknown,
        }
    }

    fn device(&mut self, d: Device, n: Node<'a>) {
        self.write(Target::Device(d), n);
        self.children(n, CallPos::Inner);
    }

    fn wait(&mut self, n: Node<'a>, waits: Waits) {
        self.out.wait_nodes.insert(id(n));
        self.out.waits.push(Wait { node: n, waits });
    }

    fn kill(&mut self, n: Node<'a>) {
        if let Some(k) = names::killed(self.program, self.body, n) {
            self.out.kills.push((k, n));
        }
    }

    fn callee_of(&self, at: Node<'_>, name: &str) -> Callee {
        names::callee_of(self.program, self.body.file, at, name)
    }
}

/// Whether assignment `n` is compound, `x op= e`: its operator is not `=`.
fn compound(n: Node<'_>) -> bool {
    n.tokens().any(|t| {
        let op = t.text(n.source);
        op.len() > 1 && op.ends_with('=')
    })
}
