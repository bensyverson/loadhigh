//! D-EVENT-CYCLE (04 §3 ▸ `emit`; ruling 2: events are synchronous, with
//! a compile-time depth bound; leaf `1RMWGH`). An `emit` runs its event's
//! handlers' entry blocks inside the emitting statement, each up to its
//! first wait, so the events an entry block can emit before a wait (by
//! itself, or through a proc or an awaited task it calls) nest inside the
//! event that entered it. Where that relation has a cycle, nesting has no
//! bound; without one, it is bounded by the longest chain of events. Each
//! cycle (a strongly connected set of events) is reported once, at its
//! first `emit` in source order. An `emit` after a wait on every path to it
//! runs in a later turn and nests nothing.
//!
//! Linear in the program: each body is walked once, and the graph, whose
//! nodes are the events and the callables (an entry block reaches an event
//! through a chain of calls as edges, never as a copied set), is split into
//! its strongly connected sets in one pass (emit_graph.rs).

use std::collections::HashMap;

use ldh_diag::Diagnostic;
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Block, Node, Stmt, StmtKind};

use super::body::BodyKind;
use super::callables::Context;
use super::calls::{Call, Callee, call_waits};
use super::emit_graph::{Edge, Hit, Key};
use super::facts::Waits;
use super::local::Local;
use super::walk::{self, NodeId};

/// Whether some wait-free path runs through a statement to its end, to a
/// `continue`, or to a `break` (as cfg.rs's paths, without witnesses).
#[derive(Default, Clone, Copy)]
struct Flow {
    through: bool,
    cont: bool,
    brk: bool,
}

impl Flow {
    const THROUGH: Flow = Flow {
        through: true,
        cont: false,
        brk: false,
    };

    fn or(self, o: Flow) -> Flow {
        Flow {
            through: self.through || o.through,
            cont: self.cont || o.cont,
            brk: self.brk || o.brk,
        }
    }
}

/// The walk of one body's wait-free prefix.
struct Prefix<'c, 'a> {
    local: &'c Local<'a>,
    ctx: &'c Context<'c, 'a>,
    /// Each call's index in `local.calls`, by its node: a construction
    /// holds a call of each default it leaves out (starts.rs).
    calls: HashMap<NodeId, Vec<usize>>,
    out: Vec<Hit<'a>>,
}

impl<'a> Prefix<'_, 'a> {
    fn seq(&mut self, stmts: impl Iterator<Item = Stmt<'a>>) -> Flow {
        let mut out = Flow::default();
        for s in stmts {
            let f = self.stmt(s);
            out.cont |= f.cont;
            out.brk |= f.brk;
            if !f.through {
                return out;
            }
        }
        out.through = true;
        out
    }

    fn block(&mut self, b: Option<Block<'a>>) -> Flow {
        b.map_or(Flow::THROUGH, |b| self.seq(b.stmts()))
    }

    fn stmt(&mut self, s: Stmt<'a>) -> Flow {
        let n = s.syntax();
        if self.calls_wait(n) {
            return Flow::default();
        }
        match s.kind() {
            StmtKind::Wait | StmtKind::Yield | StmtKind::Cut => Flow::default(),
            StmtKind::Text if self.local.primitive_wait(n) => Flow::default(),
            StmtKind::Emit => {
                if let Some(e) = n.words().nth(1) {
                    self.out.push(Hit {
                        to: Key::Event(e.text),
                        site: n,
                    });
                }
                Flow::THROUGH
            }
            StmtKind::Break => Flow {
                brk: true,
                ..Flow::default()
            },
            StmtKind::Continue => Flow {
                cont: true,
                ..Flow::default()
            },
            StmtKind::Return | StmtKind::Goto => Flow::default(),
            StmtKind::If => {
                let Stmt::If(i) = s else { return Flow::THROUGH };
                let branches = i.if_branches();
                let mut out = Flow::default();
                for b in &branches {
                    out = out.or(self.block(Some(b.block)));
                }
                // No `else`: the conditions can all fail.
                out.through |= branches.last().is_some_and(|b| !b.clauses.is_empty());
                out
            }
            StmtKind::IfLet => {
                let Stmt::IfLet(i) = s else {
                    return Flow::THROUGH;
                };
                let a = self.block(i.then_block());
                a.or(self.block(i.else_block()))
            }
            StmtKind::Guard => {
                let Stmt::Guard(g) = s else {
                    return Flow::THROUGH;
                };
                Flow::THROUGH.or(self.block(g.else_block()))
            }
            StmtKind::Match => {
                let Stmt::Match(m) = s else {
                    return Flow::THROUGH;
                };
                let mut out = Flow::THROUGH;
                for (i, arm) in m.arms().enumerate() {
                    let f = self.block(arm.block());
                    out = if i == 0 { f } else { out.or(f) };
                }
                out
            }
            StmtKind::Loop => Flow {
                through: self.block(s.blocks().next()).brk,
                ..Flow::default()
            },
            // A `while` may not enter its body.
            StmtKind::While => {
                self.block(s.blocks().next());
                Flow::THROUGH
            }
            StmtKind::Repeat | StmtKind::For => {
                let f = self.block(s.blocks().next());
                Flow {
                    through: f.through || f.cont || f.brk,
                    ..Flow::default()
                }
            }
            // A `continue` or `break` inside leaves it (review rv26 F1).
            StmtKind::Suspend | StmtKind::Allow => self.block(s.blocks().next()),
            StmtKind::Race | StmtKind::Par => self.branches(s),
            // A spawn's `else`, run when the pool is full, and a `let …
            // else`'s: the statement goes on, or the `else` runs, and its
            // `continue` or `break` leaves (review rv26 F1).
            _ => s
                .blocks()
                .fold(Flow::THROUGH, |out, b| out.or(self.block(Some(b)))),
        }
    }

    /// A `race` or `par`: each branch runs in its turn, in textual order;
    /// a race ends with its first branch to end, a par with its last. A
    /// race's `finally` may not `emit` (D-FINALLY-EFFECT) and is not read.
    fn branches(&mut self, s: Stmt<'a>) -> Flow {
        let n = s.syntax();
        let mut blocks: Vec<Block<'a>> = s.blocks().collect();
        if n.tokens().any(|t| t.text(n.source) == "finally") {
            blocks.pop();
        }
        let each: Vec<Flow> = blocks.into_iter().map(|b| self.block(Some(b))).collect();
        let any = each.iter().fold(Flow::default(), |a, f| a.or(*f));
        let through = if s.kind() == StmtKind::Race {
            any.through
        } else {
            each.iter().all(|f| f.through)
        };
        Flow { through, ..any }
    }

    /// Records the calls of declared callables in statement `n` (outside
    /// its blocks); whether one of them, or an await form there, can wait,
    /// after which the statement's rest runs in a later turn.
    fn calls_wait(&mut self, n: Node<'a>) -> bool {
        let mut waits = false;
        // A call statement is its own call node.
        for d in std::iter::once(n).chain(walk::outside_blocks(n)) {
            if d.kind() == NodeKind::WaitExpr && self.ctx.await_waits(self.local, d) != Waits::Never
            {
                waits = true;
            }
            for &i in self.calls.get(&walk::id(d)).into_iter().flatten() {
                let c = &self.local.calls[i];
                let Some(to) = hit_of(self.ctx, c) else {
                    continue;
                };
                self.out.push(Hit { to, site: c.node });
                if call_waits(c, self.ctx.effects_of(c).map(|e| e.waits)) != Waits::Never {
                    waits = true;
                }
            }
        }
        waits
    }
}

/// The node call `c` leads to: a declared callable, or a default left out.
fn hit_of<'a>(ctx: &Context<'_, 'a>, c: &Call<'a>) -> Option<Key<'a>> {
    match c.callee {
        Callee::User(_) if ctx.index.contains_key(c.name) => Some(Key::Callable(c.name)),
        Callee::Default(j) => Some(Key::Default(j)),
        _ => None,
    }
}

/// The emits and calls `b`'s wait-free prefix reaches. A default is an
/// expression and cannot wait: every call in it runs.
fn prefix<'a>(ctx: &Context<'_, 'a>, b: usize) -> Vec<Hit<'a>> {
    let local = &ctx.locals[b];
    if ctx.bodies[b].kind == BodyKind::Default {
        return local
            .calls
            .iter()
            .filter_map(|c| {
                Some(Hit {
                    to: hit_of(ctx, c)?,
                    site: c.node,
                })
            })
            .collect();
    }
    let mut calls: HashMap<NodeId, Vec<usize>> = HashMap::new();
    for (i, c) in local.calls.iter().enumerate() {
        calls.entry(walk::id(c.node)).or_default().push(i);
    }
    let mut p = Prefix {
        local,
        ctx,
        calls,
        out: Vec::new(),
    };
    p.seq(ctx.bodies[b].stmts.iter().copied());
    p.out
}

pub(crate) fn check(ctx: &Context<'_, '_>) -> Vec<Diagnostic> {
    let mut ids: HashMap<Key<'_>, usize> = HashMap::new();
    let mut keys: Vec<Key<'_>> = Vec::new();
    let mut edges: Vec<Edge<'_>> = Vec::new();
    for (b, body) in ctx.bodies.iter().enumerate() {
        let from = match body.kind {
            BodyKind::Handler => body.event.map(Key::Event),
            BodyKind::Fn | BodyKind::Proc | BodyKind::Task => Some(Key::Callable(body.name)),
            BodyKind::Default => Some(Key::Default(b)),
            // A test is never in `bodies` (body.rs ▸ tests).
            BodyKind::Script | BodyKind::Test => None,
        };
        let Some(from) = from else { continue };
        for hit in prefix(ctx, b) {
            let mut intern = |k| {
                *ids.entry(k).or_insert_with(|| {
                    keys.push(k);
                    keys.len() - 1
                })
            };
            let (from, to) = (intern(from), intern(hit.to));
            edges.push(Edge {
                from,
                to,
                body: b,
                site: hit.site,
            });
        }
    }
    super::emit_graph::report(ctx, &keys, &edges)
}
