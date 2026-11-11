//! Statements: what each one does when its trail reaches it (04 ▸ 3, 04 ▸
//! 4, 04 ▸ 6 for compound assignment).

use ldh_syntax::ast::{self, Expr, Node, Stmt, StmtKind};
use ldh_tables::{BinOp, SatOp};

use crate::arith::{arith, shift};
use crate::error::{DebugCheck, Fault, Limit, R, Unsupported};
use crate::exec::{Exec, Flow};
use crate::memory::OwnerId;
use crate::model::button;
use crate::trail::{Branch, Env, Frame, Wait};
use crate::value::{Val, store_like};

/// The statement tag the trace's `at` names a resume point by: the S2
/// prototype's statement kinds (`spikes/s2/interp.py` ▸ `stmt`), which the
/// frozen traces hold.
pub fn stmt_label(s: &Stmt<'_>) -> &'static str {
    match s.kind() {
        StmtKind::Let | StmtKind::Var => "let",
        StmtKind::Assign => "set",
        StmtKind::Call => "pcall",
        StmtKind::If | StmtKind::IfLet => "if",
        StmtKind::Guard => "guard",
        StmtKind::Match => "match",
        StmtKind::While => "while",
        StmtKind::Loop => "loop",
        StmtKind::Repeat => "repeat",
        StmtKind::For => "for",
        StmtKind::Break => "break",
        StmtKind::Continue => "continue",
        StmtKind::Return => "return",
        StmtKind::Spawn => "spawn",
        StmtKind::Kill => "kill",
        StmtKind::Goto => "goto",
        StmtKind::Emit => "emit",
        StmtKind::Wait => {
            let n = s.syntax();
            if n.has_word("until") {
                "until"
            } else if n.has_word("press") {
                "press"
            } else if n.has_word("release") {
                "release"
            } else {
                "wait"
            }
        }
        StmtKind::Yield => "yield",
        StmtKind::Race => "race",
        StmtKind::Par => "par",
        StmtKind::Suspend => "suspend",
        StmtKind::Cut => "cut",
        StmtKind::Play => "play",
        StmtKind::Music => "music",
        StmtKind::Anim => "anim",
        StmtKind::Text => "text",
        StmtKind::Await => "await",
        StmtKind::Allow => "allow",
        StmtKind::Test => "test",
    }
}

impl<'a> Exec<'_, 'a> {
    pub(crate) fn stmt(&mut self, st: Stmt<'a>, env: &mut Env<'a>, base: usize) -> R<Flow<'a>> {
        let n = st.syntax();
        let at = n.text();
        let exprs: Vec<Expr<'a>> = st.exprs().collect();
        let block = |i: usize| st.blocks().nth(i);
        Ok(match st {
            Stmt::Assign(a) => {
                let place = self.place(self.need(a.place(), at)?, env, base)?;
                let v = self.eval(self.need(a.value(), at)?, env, base)?;
                let v = match a.op() {
                    None => v,
                    // Compound: in the target's type, its right operand
                    // checked like `as` (04 ▸ 6).
                    Some(op) => {
                        let cur = self.read(&place, env, at)?;
                        self.compound(op, &cur, v, at)?
                    }
                };
                self.write(&place, v, env, at)?;
                Flow::Next
            }
            Stmt::Let(l) => {
                let v = self.eval(self.need(l.value(), at)?, env, base)?;
                if let (Val::Actor(r), Some(b)) = (&v, l.else_block())
                    && self.world.present(*r)?.is_none()
                {
                    return Ok(Flow::Push(Frame::block(b, env.slots.len())));
                }
                let name = l
                    .pattern()
                    .and_then(|p| crate::arith::binder(&p))
                    .ok_or_else(|| Unsupported::new("a `let` pattern other than a name", at))?;
                env.push(name, self.local_value(v, l.ty(), at)?);
                Flow::Next
            }
            Stmt::Var(v) => {
                let name = self.need(v.name(), at)?.text;
                let value = match v.value() {
                    Some(e) => self.eval(e, env, base)?,
                    None => return Err(Unsupported::new("a `var` without a value", at).into()),
                };
                env.push(name, self.local_value(value, v.ty(), at)?);
                Flow::Next
            }
            Stmt::Call(c) => {
                let callee = self.need(c.callee(), at)?;
                let name = callee.base().map(|n| n.text).unwrap_or("");
                let args: Vec<_> = c.args().collect();
                match self.user_call(name, &args, env, base, at)? {
                    crate::call::Called::Value(_) => Flow::Next,
                    crate::call::Called::Stopped => Flow::Stop,
                }
            }
            Stmt::If(i) => {
                // Conditions as clauses (rulings ▸ Forty-seventh round 8, 9
                // and 13) are leaf VFAGKn's interpreter half.
                if !i.is_plain() {
                    return Err(
                        Unsupported::new("a chained condition or a `let` clause", at).into(),
                    );
                }
                for b in i.if_branches() {
                    let taken = match b.clauses.first() {
                        Some(ast::Clause::Test(c)) => self.eval(*c, env, base)?.truth(at)?,
                        _ => true,
                    };
                    if taken {
                        return Ok(Flow::Push(Frame::block(b.block, env.slots.len())));
                    }
                }
                Flow::Next
            }
            Stmt::For(f) => self.for_loop(f, env, base)?,
            Stmt::Spawn(s) => {
                let kind = s.kind_name().map(|n| n.text).unwrap_or("");
                let pool = spawn_pool(n);
                let r = self.spawn(kind, pool, s.args().collect(), env, base, at)?;
                match (r, s.else_block()) {
                    (None, Some(b)) => Flow::Push(Frame::block(b, env.slots.len())),
                    _ => Flow::Next,
                }
            }
            Stmt::Other(kind, _) => match kind {
                StmtKind::Loop => Flow::Push(Frame::Loop {
                    body: self.need(block(0), at)?,
                }),
                StmtKind::While => Flow::Push(Frame::While {
                    cond: self.need(exprs.first().copied(), at)?,
                    max: match exprs.get(1) {
                        Some(e) => Some(self.eval(*e, env, base)?.int(at)? as u32),
                        None => None,
                    },
                    count: 0,
                    body: self.need(block(0), at)?,
                }),
                StmtKind::Repeat => Flow::Push(Frame::Repeat {
                    left: self
                        .eval(self.need(exprs.first().copied(), at)?, env, base)?
                        .int(at)?,
                    body: self.need(block(0), at)?,
                }),
                StmtKind::Break => Flow::Break,
                StmtKind::Continue => Flow::Continue,
                StmtKind::Return => match exprs.first() {
                    Some(e) => Flow::Return(self.eval(*e, env, base)?),
                    None => Flow::Return(Val::Unit),
                },
                StmtKind::Yield => Flow::Wait(Wait::Tick {
                    until: self.world.ticks + 1,
                    since: self.world.ticks,
                }),
                StmtKind::Wait => self.wait(n, &exprs, env, base)?,
                StmtKind::Kill => match exprs.first() {
                    None => {
                        self.kill(self.owner);
                        Flow::Stop
                    }
                    Some(e) => match self.eval(*e, env, base)? {
                        Val::Actor(Some(r)) => {
                            if self.world.resolve(r)?.is_none() {
                                return Err(DebugCheck::DeadActor.into());
                            }
                            self.kill(r.into());
                            if OwnerId::from(r) == self.owner {
                                Flow::Stop
                            } else {
                                Flow::Next
                            }
                        }
                        _ => return Err(DebugCheck::DeadActor.into()),
                    },
                },
                StmtKind::Goto => {
                    let target = n.words().nth(1).map(|w| w.text).unwrap_or("");
                    let s = self
                        .model
                        .scene(target)
                        .ok_or_else(|| Unsupported::new("a scene", at))?;
                    // The first `goto` of a tick wins; the change is phase
                    // 5's, and the issuing trail stops (04 ▸ 3).
                    self.world.goto.get_or_insert(s);
                    Flow::Stop
                }
                StmtKind::Emit => {
                    let name = n.words().nth(1).map(|w| w.text).unwrap_or("");
                    let mut vals = Vec::new();
                    for a in ast::Node::child(n, ldh_syntax::NodeKind::Args)
                        .into_iter()
                        .flat_map(|a| a.children())
                    {
                        let arg = ast::Arg::cast(a).and_then(|a| a.value());
                        vals.push(self.eval(self.need(arg, at)?, env, base)?);
                    }
                    self.emit(name, vals)?;
                    Flow::Next
                }
                StmtKind::Race | StmtKind::Par => {
                    let mut blocks: Vec<_> = st.blocks().collect();
                    let finally = if n.has_word("finally") {
                        blocks.pop()
                    } else {
                        None
                    };
                    let prefix = env.slots.len();
                    let branches = blocks
                        .into_iter()
                        .map(|b| Branch {
                            frames: vec![Frame::block(b, prefix)],
                            locals: Vec::new(),
                            wait: None,
                            done: false,
                        })
                        .collect();
                    Flow::Push(Frame::Race {
                        branches,
                        all: kind == StmtKind::Par,
                        finally,
                        started: false,
                        prefix,
                    })
                }
                StmtKind::Suspend => {
                    if !n.has_word("others") {
                        return Err(
                            Unsupported::new("`suspend` of named kinds (stage C)", at).into()
                        );
                    }
                    // It issues, or waits to, on the run loop's next step.
                    Flow::Push(Frame::Issue {
                        body: self.need(block(0), at)?,
                    })
                }
                _ => {
                    return Err(Unsupported::new(
                        "a statement the interpreter does not run yet",
                        at,
                    )
                    .into());
                }
            },
            _ => {
                return Err(
                    Unsupported::new("a statement the interpreter does not run yet", at).into(),
                );
            }
        })
    }

    /// A local's value: a written scalar type converts it; otherwise it
    /// keeps the value's own type (a literal stays a literal: the checker
    /// does not record a literal-only local's type at its declaration).
    fn local_value(&self, v: Val<'a>, ty: Option<ast::TypeRef<'a>>, at: &str) -> R<Val<'a>> {
        let Some(t) = ty else { return Ok(v) };
        match self.ty(t.0).cloned() {
            Some(ty) => crate::value::store_as(v, &crate::value::Storage::of(&ty, at)?, at),
            None => match t.0.text().parse::<ldh_tables::Scalar>() {
                Ok(s) => crate::value::store_as(v, &crate::value::Storage::Scalar(s), at),
                Err(_) => Ok(v),
            },
        }
    }

    fn compound(&self, op: ast::BinOp, cur: &Val<'a>, v: Val<'a>, at: &str) -> R<Val<'a>> {
        use ast::BinOp as S;
        let Val::Num(x) = cur else {
            // An untyped local: the operation as written.
            return arith(table(op, at)?, cur, &v, at);
        };
        let e = match &v {
            Val::Num(e) => *e,
            lit => crate::value::to_scalar(lit, x.ty(), at)?,
        };
        let r = match op {
            S::SatAdd => ldh_tables::compound_saturating(SatOp::Add, *x, e),
            S::SatSub => ldh_tables::compound_saturating(SatOp::Sub, *x, e),
            S::Shl | S::Shr => {
                let shifted = shift(op == S::Shl, cur, v.int(at)?, at)?;
                return store_like(shifted, cur, at);
            }
            _ => ldh_tables::compound(table(op, at)?, *x, e),
        };
        r.map(Val::Num).map_err(|err| Fault::arith(err, at))
    }

    fn wait(
        &mut self,
        n: Node<'a>,
        exprs: &[Expr<'a>],
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Flow<'a>> {
        let at = n.text();
        let since = self.world.ticks;
        if n.has_word("until") {
            let c = self.need(exprs.first().copied(), at)?;
            // Already true costs nothing (04 ▸ 3).
            return Ok(if self.eval(c, env, base)?.truth(at)? {
                Flow::Next
            } else {
                Flow::Wait(Wait::Until(c))
            });
        }
        let words: Vec<&str> = n.words().map(|w| w.text).collect();
        if let ["wait", edge @ ("press" | "release"), b] = words.as_slice() {
            let button = button(b).ok_or_else(|| Unsupported::new("a button", at))?;
            return Ok(Flow::Wait(if *edge == "press" {
                Wait::Press { button, since }
            } else {
                Wait::Release { button, since }
            }));
        }
        let count = self
            .eval(self.need(exprs.first().copied(), at)?, env, base)?
            .int(at)?;
        let count = u32::try_from(count).map_err(|_| Fault::limit(Limit::NegativeWait, at))?;
        // A wait past the last tick a run can reach never ends; saturating
        // keeps it so.
        Ok(Flow::Wait(Wait::Tick {
            until: since.saturating_add(count),
            since,
        }))
    }
}

/// The pool of `spawn K(…) in pool`.
fn spawn_pool<'a>(n: Node<'a>) -> Option<&'a str> {
    let mut words = n.words().skip(2);
    words.next().filter(|w| w.text == "in")?;
    words.next().map(|w| w.text)
}

fn table(op: ast::BinOp, at: &str) -> R<BinOp> {
    use ast::BinOp as S;
    Ok(match op {
        S::Add => BinOp::Add,
        S::Sub => BinOp::Sub,
        S::Mul => BinOp::Mul,
        S::Div => BinOp::Div,
        S::Rem => BinOp::Rem,
        S::BitAnd => BinOp::BitAnd,
        S::BitOr => BinOp::BitOr,
        S::BitXor => BinOp::BitXor,
        _ => return Err(Unsupported::new("a compound operator", at).into()),
    })
}
