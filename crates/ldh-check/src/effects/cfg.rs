//! The CFG checks (04 ▸ 4. Waiting): in a fn or proc every `while` carries
//! `max N` and there is no `loop` (D-LOOP-UNBOUNDED); in a script, handler
//! or task an unbounded loop has a wait on every path back to its head
//! (D-LOOP-WITHOUT-WAIT). Also a statement after `goto`, `return`, `break`,
//! `continue` or the trail's own `kill` in the same block (W-UNREACHABLE).
//! `wait 0` is the checker's (wait_counts.rs), which folds its count.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Block, Clause, Expr, Node, Stmt, StmtKind};

use super::body::Body;
use super::callables::{Context, head};
use super::facts::Waits;
use super::local::Local;
use crate::kill_self::kills_self;

pub(crate) fn check(body: &Body<'_>, local: &Local<'_>, ctx: &Context<'_, '_>) -> Vec<Diagnostic> {
    let mut c = Cfg {
        body,
        local,
        ctx,
        out: Vec::new(),
        prior: Vec::new(),
    };
    c.stmts(&body.stmts);
    c.out
}

struct Cfg<'c, 'a> {
    body: &'c Body<'a>,
    local: &'c Local<'a>,
    ctx: &'c Context<'c, 'a>,
    out: Vec<Diagnostic>,
    /// The statements before the one being checked in its block, which a
    /// counted loop's local is declared among (loop_bound.rs).
    prior: Vec<Stmt<'a>>,
}

/// The wait-free paths through a statement or a sequence: to its normal
/// completion, to a `continue` of the enclosing loop, and to a `break` of
/// it. Each holds a witness for the message, the branch the path takes
/// (empty for a straight path), when such a path exists.
#[derive(Default, Clone)]
struct Paths {
    through: Option<String>,
    cont: Option<String>,
    brk: Option<String>,
}

const STRAIGHT: &str = "";

impl<'a> Cfg<'_, 'a> {
    fn stmts(&mut self, stmts: &[Stmt<'a>]) {
        let mut exit: Option<Stmt<'a>> = None;
        for (i, s) in stmts.iter().enumerate() {
            // One warning per diverging statement: the statement after it.
            if let Some(e) = exit.take() {
                self.unreachable(&stmts[i..], e);
            }
            self.prior = stmts[..i].to_vec();
            self.stmt(*s);
            if exits(*s) {
                exit = Some(*s);
            }
        }
    }

    /// W-UNREACHABLE at the first of `rest`, the statements after `exit`
    /// in its block, with the fix that deletes them all: none runs
    /// (rulings ▸ Hundred-twenty-first round 2).
    fn unreachable(&mut self, rest: &[Stmt<'a>], exit: Stmt<'a>) {
        let s = rest[0];
        let stmt = head(s.syntax().text());
        let exit_text = head(exit.syntax().text());
        let kw = exit_text.split_whitespace().next().unwrap_or("").to_owned();
        let line = self.body.line(s.syntax().range().0).to_string();
        let exit_line = self.body.line(exit.syntax().range().0).to_string();
        let d = self.body.at(
            Code::Unreachable,
            s.syntax(),
            &[
                ("stmt", &stmt),
                ("line", &line),
                ("exit", &exit_text),
                ("exit_line", &exit_line),
                ("exit_kw", &kw),
            ],
        );
        let src = self.body.parse.source();
        let deletions: Vec<(usize, usize)> = rest
            .iter()
            .map(|r| {
                let (start, end) = r.syntax().range();
                crate::deletion::range(src, start, end)
            })
            .collect();
        let d = crate::deletion::delete_all(d, self.body.parse, &deletions);
        self.out.push(d);
    }

    /// Checks the rules inside statement `s`.
    fn stmt(&mut self, s: Stmt<'a>) {
        if matches!(s.kind(), StmtKind::While | StmtKind::Loop) {
            self.loop_rules(s);
        }
        for b in s.blocks() {
            self.block(b);
        }
        if let Stmt::Match(m) = s {
            for arm in m.arms() {
                if let Some(b) = arm.block() {
                    self.block(b);
                }
            }
        }
    }

    fn block(&mut self, b: Block<'a>) {
        let stmts: Vec<Stmt<'a>> = b.stmts().collect();
        self.stmts(&stmts);
    }

    fn loop_rules(&mut self, s: Stmt<'a>) {
        let n = s.syntax();
        let bounded = s.kind() == StmtKind::While && has_text(n, "max");
        if bounded {
            return;
        }
        let kw = if s.kind() == StmtKind::Loop {
            "loop"
        } else {
            "while"
        };
        if !self.body.kind.may_wait() {
            let head = bounded_head(s);
            let d = self.body.at(
                Code::LoopUnbounded,
                n,
                &[
                    ("loop_kw", kw),
                    ("owner", &self.body.label),
                    ("head", &head),
                ],
            );
            let d = match super::loop_bound::counted(&self.prior, s) {
                Some((at, n)) => {
                    let span = self.body.parse.span(at, at);
                    d.clone()
                        .with_fix(span, "", format!(" max {n}"))
                        .unwrap_or(d)
                }
                None => d,
            };
            self.out.push(d);
            return;
        }
        let Some(body) = s.blocks().next() else {
            return;
        };
        let paths = self.seq(&body.stmts().collect::<Vec<_>>());
        let continues = paths.cont.is_some();
        if let Some(w) = paths.through.or(paths.cont) {
            let path = if w.is_empty() {
                "through the body".to_owned()
            } else {
                w
            };
            // The line of the body's closing brace, where a `yield` ends
            // every pass (diagnostics audit ▸ Part 1).
            let end = self.body.line(body.syntax().range().1).to_string();
            let d = self.body.at(
                Code::LoopWithoutWait,
                n,
                &[("owner", &self.body.label), ("path", &path), ("end", &end)],
            );
            // A `yield` ending the body waits on every path but one that
            // continues past it (diagnostics audit ▸ Part 1).
            let d = if !continues {
                let src = self.body.parse.source();
                let (open, close) = body.syntax().range();
                let (at, text) = crate::insertion::append(src, open, close - 1, "yield");
                let span = self.body.parse.span(at, at);
                d.clone().with_suggestion(span, "", text).unwrap_or(d)
            } else {
                d
            };
            self.out.push(d);
        }
    }

    fn seq(&self, stmts: &[Stmt<'a>]) -> Paths {
        let mut out = Paths::default();
        let mut reach: Option<String> = Some(STRAIGHT.to_owned());
        for s in stmts {
            let Some(w) = reach.clone() else { break };
            let p = self.paths(*s);
            let pick =
                |inner: Option<String>| inner.map(|i| if w.is_empty() { i } else { w.clone() });
            out.cont = out.cont.or(pick(p.cont));
            out.brk = out.brk.or(pick(p.brk));
            reach = pick(p.through);
        }
        out.through = reach;
        out
    }

    fn block_paths(&self, b: Option<Block<'a>>) -> Paths {
        b.map_or(
            Paths {
                through: Some(STRAIGHT.to_owned()),
                ..Paths::default()
            },
            |b| self.seq(&b.stmts().collect::<Vec<_>>()),
        )
    }

    /// The wait-free paths through statement `s`. Where the design leaves
    /// the shape open, the answer is the one that reports nothing.
    fn paths(&self, s: Stmt<'a>) -> Paths {
        let n = s.syntax();
        let straight = Some(STRAIGHT.to_owned());
        let through = Paths {
            through: straight.clone(),
            ..Paths::default()
        };
        match s.kind() {
            StmtKind::Wait | StmtKind::Yield | StmtKind::Cut => Paths::default(),
            // `text` in a variable font (04 §7 ▸ Fonts in text).
            StmtKind::Text if self.local.primitive_wait(n) => Paths::default(),
            StmtKind::Await => {
                if self.awaits_nothing(n) {
                    through
                } else {
                    Paths::default()
                }
            }
            StmtKind::Let | StmtKind::Var | StmtKind::Assign => {
                if n.children()
                    .any(|c| c.kind() == ldh_syntax::NodeKind::AwaitExpr && !self.awaits_nothing(c))
                {
                    Paths::default()
                } else if let Stmt::Let(l) = s
                    && let Some(b) = l.else_block()
                {
                    // It binds and goes on, or its `else` runs (review rv26 F1).
                    union(through, named(self.block_paths(Some(b)), n))
                } else {
                    through
                }
            }
            StmtKind::Break => Paths {
                brk: straight,
                ..Paths::default()
            },
            StmtKind::Continue => Paths {
                cont: straight,
                ..Paths::default()
            },
            // The trail's own `kill` ends it, as `return` does.
            StmtKind::Return | StmtKind::Goto => Paths::default(),
            StmtKind::Kill if kills_self(n) => Paths::default(),
            StmtKind::If => {
                let Stmt::If(i) = s else { return through };
                let branches: Vec<(Option<String>, Block<'a>)> = i
                    .if_branches()
                    .into_iter()
                    .map(|b| (cond_text(&b.clauses), b.block))
                    .collect();
                let mut out = Paths::default();
                for (cond, b) in &branches {
                    let p = self.seq(&b.stmts().collect::<Vec<_>>());
                    let name = match cond {
                        Some(c) => format!("if {c} {{ … }}"),
                        None => "else { … }".to_owned(),
                    };
                    let w =
                        |x: Option<String>| x.map(|x| if x.is_empty() { name.clone() } else { x });
                    out.through = out.through.or(w(p.through));
                    out.cont = out.cont.or(w(p.cont));
                    out.brk = out.brk.or(w(p.brk));
                }
                if branches.last().is_some_and(|(c, _)| c.is_some()) && out.through.is_none() {
                    let last = branches
                        .last()
                        .and_then(|(c, _)| c.clone())
                        .unwrap_or_default();
                    out.through = Some(format!("if {last} with no else"));
                }
                out
            }
            StmtKind::IfLet => {
                let Stmt::IfLet(i) = s else { return through };
                let a = self.block_paths(i.then_block());
                let b = self.block_paths(i.else_block());
                union(a, b)
            }
            // The clauses hold and it goes on, or its `else` runs.
            StmtKind::Guard => {
                let Stmt::Guard(g) = s else { return through };
                union(through, named(self.block_paths(g.else_block()), n))
            }
            StmtKind::Match => {
                let Stmt::Match(m) = s else { return through };
                m.arms()
                    .map(|arm| self.block_paths(arm.block()))
                    .reduce(union)
                    .unwrap_or(through)
            }
            StmtKind::Loop => {
                let inner = self.block_paths(s.blocks().next());
                Paths {
                    through: inner.brk,
                    ..Paths::default()
                }
            }
            // A nested `while` may not enter its body.
            StmtKind::While => through,
            // `repeat n` and `for` are read as running their body at least
            // once, so a wait in it counts, though a count of 0 or an empty
            // pool runs it never (rulings ▸ Twenty-fifth round 6).
            StmtKind::Repeat | StmtKind::For => {
                let inner = self.block_paths(s.blocks().next());
                Paths {
                    through: inner.through.or(inner.cont).or(inner.brk),
                    ..Paths::default()
                }
            }
            // A `continue` or `break` inside leaves it, as a race branch's
            // does (review rv26 F1).
            StmtKind::Suspend | StmtKind::Allow => {
                let b = self.block_paths(s.blocks().next());
                let exits = named(
                    Paths {
                        through: None,
                        ..b.clone()
                    },
                    n,
                );
                Paths {
                    through: b.through,
                    ..exits
                }
            }
            StmtKind::Race | StmtKind::Par => {
                // A race ends with its first branch, a par with its last;
                // `finally` (the third block of a race with one) does not
                // decide when it ends.
                let has_finally = has_text(n, "finally");
                let mut blocks: Vec<Block<'a>> = s.blocks().collect();
                if has_finally {
                    blocks.pop();
                }
                let each: Vec<Paths> = blocks.iter().map(|b| self.block_paths(Some(*b))).collect();
                // A branch's `continue` or `break` (a guard's exit, rulings
                // ▸ Forty-seventh round 10) leaves the race or par, after
                // its `finally`, which may not wait.
                let cont = each.iter().find_map(|p| p.cont.clone());
                let brk = each.iter().find_map(|p| p.brk.clone());
                let through = if s.kind() == StmtKind::Race {
                    each.into_iter().find_map(|p| p.through)
                } else if each.iter().all(|p| p.through.is_some()) {
                    straight
                } else {
                    None
                };
                Paths { through, cont, brk }
            }
            _ => through,
        }
    }

    /// Whether an await form (or a value holding one) adds no wait, by the
    /// same reading as the facts (calls.rs ▸ await_waits): a proc, a fn or
    /// a built-in (D-AWAIT-NOT-TASK), or a task that never waits.
    fn awaits_nothing(&self, n: Node<'a>) -> bool {
        let w = if n.kind() == ldh_syntax::NodeKind::WaitExpr {
            Some(n)
        } else {
            super::walk::descendants(n)
                .into_iter()
                .find(|d| d.kind() == ldh_syntax::NodeKind::WaitExpr)
        };
        w.is_some_and(|w| self.ctx.await_waits(self.local, w) == Waits::Never)
    }
}

/// Whether no statement after `s` in its block runs: `goto`, `return`,
/// `break`, `continue`, and the trail's own `kill` (kill_self.rs).
fn exits(s: Stmt<'_>) -> bool {
    match s.kind() {
        StmtKind::Goto | StmtKind::Return | StmtKind::Break | StmtKind::Continue => true,
        StmtKind::Kill => kills_self(s.syntax()),
        _ => false,
    }
}

fn union(a: Paths, b: Paths) -> Paths {
    Paths {
        through: a.through.or(b.through),
        cont: a.cont.or(b.cont),
        brk: a.brk.or(b.brk),
    }
}

/// `p` with each straight witness named by the statement `n` it runs in,
/// `guard flag else { … }`, so the message points at it.
fn named(p: Paths, n: Node<'_>) -> Paths {
    let name = format!("{} {{ … }}", head(n.text()));
    let w = |x: Option<String>| x.map(|x| if x.is_empty() { name.clone() } else { x });
    Paths {
        through: w(p.through),
        cont: w(p.cont),
        brk: w(p.brk),
    }
}

fn expr_text(e: Expr<'_>) -> String {
    e.syntax().text().to_owned()
}

/// A branch's condition as written, its clauses joined by `, `; None for
/// the final `else`.
fn cond_text(clauses: &[Clause<'_>]) -> Option<String> {
    match clauses {
        [] => None,
        [Clause::Test(e)] => Some(expr_text(*e)),
        _ => Some(
            clauses
                .iter()
                .map(|c| c.syntax().text().trim().to_owned())
                .collect::<Vec<_>>()
                .join(", "),
        ),
    }
}

/// Whether one of the node's own tokens reads `text`, keyword or word.
/// The head D-LOOP-UNBOUNDED's remedy bounds: a `while`'s own, up to its
/// block, on one line; `while true` for a `loop`, since `loop max` does
/// not parse (diagnostics audit ▸ Part 1).
fn bounded_head(s: Stmt<'_>) -> String {
    let n = s.syntax();
    let Some(block) = s.blocks().next().filter(|_| s.kind() == StmtKind::While) else {
        return "while true".to_owned();
    };
    let (start, _) = n.range();
    let (end, _) = block.syntax().range();
    // Tokens, not the raw text, so a comment inside the condition is left
    // out; any run of trivia reads as one space.
    let mut head = String::new();
    for t in n.node.tokens() {
        if t.start < start || t.end() > end {
            continue;
        }
        if t.kind.is_trivia() {
            if !head.ends_with(' ') {
                head.push(' ');
            }
        } else {
            head.push_str(t.text(n.source));
        }
    }
    let head = head.trim();
    if head.is_empty() {
        return "while c".to_owned();
    }
    head.to_owned()
}

fn has_text(n: Node<'_>, text: &str) -> bool {
    n.tokens().any(|t| t.text(n.source) == text)
}
