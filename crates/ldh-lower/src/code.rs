//! A script's statements to LIR blocks (06 ▸ LIR; patterns.md §6, §7):
//! every wait a terminator naming its resume block, conditions as
//! branches, `for` over a pool as F1. A construct with no row here is
//! refused by name (stage 4 plan ▸ What binds every leaf).

use std::collections::HashMap;

use ldh_ir::ast::{self, Origin, StmtKind};
use ldh_ir::lir::{Block, BlockId, EmitVia, EndAction, Op, Operand, ScriptOwner, Term};

use crate::LowerError;
use crate::model::Model;
use crate::statics::Statics;

/// An `emit` in a script: its event, and whether it runs inside the entry
/// of an event or `on hit` handler, before any wait (so at its enterer's
/// turn, or in phase 4), rather than at the trail's own turn.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EmitSite {
    pub event: usize,
    pub block: BlockId,
    pub nested: bool,
}

/// A lowered script and what the analysis needs to know of it.
pub(crate) struct ScriptCode {
    pub blocks: Vec<Block>,
    pub entry: BlockId,
    pub emits: Vec<EmitSite>,
    /// The suspend sites the script holds, as indexes of the program's.
    pub sites: Vec<usize>,
    pub kills: bool,
    pub until_blocks: Vec<BlockId>,
    /// Every `wait N`'s N, for the raise's bound (patterns.md §8).
    pub wait_ns: Vec<u32>,
}

/// One script being lowered.
pub(crate) struct Lower<'a> {
    pub m: &'a Model<'a>,
    pub statics: &'a Statics,
    pub owner: ScriptOwner,
    pub end: EndAction,
    /// Whether the code runs nested in an emit's or phase 4's entry.
    pub nested: bool,
    /// Whether a join ran nested on one path and at its turn on another,
    /// so no one place serves an `emit` until the next wait.
    mixed: bool,
    pub blocks: Vec<Block>,
    cur: Option<BlockId>,
    loops: Vec<(BlockId, BlockId)>,
    pub locals: HashMap<u32, Operand>,
    /// Locals whose temporary a wait ended.
    pub dead: Vec<u32>,
    pub next_temp: u8,
    /// The `for` item's slot and kind while lowering its body.
    pub item: Option<(u32, usize)>,
    pub binders: Vec<u32>,
    pub emits: Vec<EmitSite>,
    pub sites: Vec<usize>,
    pub kills: bool,
    pub until_blocks: Vec<BlockId>,
    pub wait_ns: Vec<u32>,
    /// The program's suspend sites, which this script's add to.
    pub site_count: &'a mut usize,
    pub site_pooled: &'a mut Vec<bool>,
}

/// The temporaries the backend has (patterns.md §1: `hT0`…`hT7`).
pub(crate) const TEMPS: u8 = 8;

impl<'a> Lower<'a> {
    pub fn new(
        m: &'a Model<'a>,
        statics: &'a Statics,
        owner: ScriptOwner,
        end: EndAction,
        site_count: &'a mut usize,
        site_pooled: &'a mut Vec<bool>,
    ) -> Self {
        Lower {
            m,
            statics,
            owner,
            end,
            nested: false,
            mixed: false,
            blocks: Vec::new(),
            cur: None,
            loops: Vec::new(),
            locals: HashMap::new(),
            dead: Vec::new(),
            next_temp: 0,
            item: None,
            binders: Vec::new(),
            emits: Vec::new(),
            sites: Vec::new(),
            kills: false,
            until_blocks: Vec::new(),
            wait_ns: Vec::new(),
            site_count,
            site_pooled,
        }
    }

    pub fn finish_script(self, entry: BlockId) -> ScriptCode {
        ScriptCode {
            blocks: self.blocks,
            entry,
            emits: self.emits,
            sites: self.sites,
            kills: self.kills,
            until_blocks: self.until_blocks,
            wait_ns: self.wait_ns,
        }
    }

    pub fn unsupported(&self, what: &str, o: &Origin) -> LowerError {
        LowerError::Unsupported {
            what: what.to_owned(),
            at: self.m.at(o),
        }
    }

    /// A new, open-ended block at `o`'s line.
    pub fn new_block(&mut self, o: &Origin) -> BlockId {
        let (file, line) = self.m.position(o);
        self.blocks.push(Block {
            file,
            line,
            ops: Vec::new(),
            term: Term::Return,
        });
        self.blocks.len() - 1
    }

    pub fn enter(&mut self, b: BlockId) {
        self.cur = Some(b);
    }

    pub fn is_open(&self) -> bool {
        self.cur.is_some()
    }

    /// The current block, made if the one before ended (code after a
    /// `kill` or a `goto` is never reached, but still lowers).
    fn here(&mut self, o: &Origin) -> BlockId {
        match self.cur {
            Some(b) => b,
            None => {
                let b = self.new_block(o);
                self.cur = Some(b);
                b
            }
        }
    }

    pub fn op(&mut self, o: &Origin, op: Op) {
        let b = self.here(o);
        self.blocks[b].ops.push(op);
    }

    pub fn finish(&mut self, o: &Origin, term: Term) {
        let b = self.here(o);
        self.blocks[b].term = term;
        self.cur = None;
    }

    /// A block that returns, for an untaken guard or edge.
    pub fn ret_block(&mut self, o: &Origin) -> BlockId {
        self.new_block(o)
    }

    pub fn block(&mut self, stmts: &ast::Block) -> Result<(), LowerError> {
        for s in stmts {
            let keep = self.next_temp;
            self.stmt(s)?;
            if self.next_temp > keep && !matches!(s.kind, StmtKind::Let { .. }) {
                self.next_temp = keep;
            }
        }
        Ok(())
    }

    /// After a wait: no temporary survives (patterns.md §1).
    pub(crate) fn waited(&mut self) {
        self.dead.extend(self.locals.drain().map(|(k, _)| k));
        self.next_temp = 0;
        self.nested = false;
        self.mixed = false;
    }

    fn stmt(&mut self, s: &ast::Stmt) -> Result<(), LowerError> {
        let o = &s.origin;
        match &s.kind {
            StmtKind::Let { binder, value } => {
                let t = self.temp(&value.ty, o)?;
                self.expr_into(value, t.clone())?;
                self.locals.insert(binder.slot.0, t);
            }
            StmtKind::Assign { place, value } => {
                let dst = self.place(place)?;
                self.expr_into(value, dst)?;
            }
            StmtKind::If {
                clauses,
                then,
                otherwise,
            } => self.if_stmt(o, clauses, then, otherwise.as_ref())?,
            StmtKind::While { cond, body, .. } => self.while_stmt(o, cond, body)?,
            StmtKind::For { source, body } => self.for_stmt(o, source, body)?,
            StmtKind::Break | StmtKind::Continue => {
                let Some(&(head, exit)) = self.loops.last() else {
                    return Err(self.unsupported("`break` outside a loop", o));
                };
                let to = if matches!(s.kind, StmtKind::Break) {
                    exit
                } else {
                    head
                };
                self.finish(o, Term::Goto(to));
            }
            StmtKind::Wait(w) => self.wait(o, w)?,
            StmtKind::Emit { event, args } => {
                if !args.is_empty() {
                    return Err(self.unsupported("an `emit` with a payload", o));
                }
                if self.mixed {
                    return Err(self.unsupported(
                        "an `emit` after a branch that waits on one path of an entry",
                        o,
                    ));
                }
                let event = self.m.event_ix(*event);
                let via = match self.owner {
                    ScriptOwner::Scene(sc) => EmitVia::Direct(sc),
                    ScriptOwner::Kind(_) => EmitVia::Vector,
                };
                let block = self.here(o);
                self.op(o, Op::Emit { event, via });
                self.emits.push(EmitSite {
                    event,
                    block,
                    nested: self.nested,
                });
            }
            StmtKind::Kill(ast::KillTarget::SelfActor) => {
                if matches!(self.owner, ScriptOwner::Scene(_)) || self.item.is_some() {
                    return Err(self.unsupported("this `kill`", o));
                }
                self.op(o, Op::Kill);
                self.kills = true;
                self.finish(o, Term::End(self.end));
            }
            StmtKind::Goto {
                scene,
                seamless: None,
            } => {
                let scene = self.m.scene_ix(*scene);
                self.finish(
                    o,
                    Term::GotoScene {
                        scene,
                        end: self.end,
                    },
                );
            }
            StmtKind::Suspend {
                which: ast::Suspended::Others,
                body,
            } => {
                if self.item.is_some() {
                    return Err(self.unsupported("a `suspend` in a `for` body", o));
                }
                let site = *self.site_count;
                *self.site_count += 1;
                let pooled = match self.owner {
                    ScriptOwner::Kind(k) => self.statics.pooled[k],
                    ScriptOwner::Scene(_) => false,
                };
                self.site_pooled.push(pooled);
                self.sites.push(site);
                self.op(o, Op::SuspendSet(site));
                self.block(body)?;
                if self.is_open() {
                    self.op(o, Op::SuspendClear(site));
                }
            }
            StmtKind::Spawn {
                spawn,
                otherwise: None,
            } => self.spawn(o, spawn)?,
            other => return Err(self.unsupported(stmt_name(other), o)),
        }
        Ok(())
    }

    fn if_stmt(
        &mut self,
        o: &Origin,
        clauses: &[ast::Clause],
        then: &ast::Block,
        otherwise: Option<&ast::Block>,
    ) -> Result<(), LowerError> {
        let t = self.new_block(o);
        let join = self.new_block(o);
        let f = if otherwise.is_some() {
            self.new_block(o)
        } else {
            join
        };
        for (i, c) in clauses.iter().enumerate() {
            let ast::Clause::Test(e) = c else {
                return Err(self.unsupported("an `if let` clause", o));
            };
            let next = if i + 1 == clauses.len() {
                t
            } else {
                self.new_block(o)
            };
            self.branch(e, next, f)?;
            self.enter(next);
        }
        let nested = self.nested;
        self.enter(t);
        self.block(then)?;
        let after_then = self.nested;
        if self.is_open() {
            self.finish(o, Term::Goto(join));
        }
        self.nested = nested;
        if let Some(other) = otherwise {
            self.enter(f);
            self.block(other)?;
            if self.is_open() {
                self.finish(o, Term::Goto(join));
            }
        }
        if after_then != self.nested {
            self.mixed = true;
        }
        self.nested = self.nested && after_then;
        self.enter(join);
        Ok(())
    }

    fn while_stmt(
        &mut self,
        o: &Origin,
        cond: &ast::Expr,
        body: &ast::Block,
    ) -> Result<(), LowerError> {
        let head = self.new_block(o);
        self.finish(o, Term::Goto(head));
        let b = self.new_block(o);
        let exit = self.new_block(o);
        self.enter(head);
        self.branch(cond, b, exit)?;
        self.loops.push((head, exit));
        self.enter(b);
        self.block(body)?;
        if self.is_open() {
            self.finish(o, Term::Goto(head));
        }
        self.loops.pop();
        self.enter(exit);
        Ok(())
    }

    fn for_stmt(
        &mut self,
        o: &Origin,
        source: &ast::ForSource,
        body: &ast::Block,
    ) -> Result<(), LowerError> {
        let ast::ForSource::Pool {
            index: None,
            item,
            pool,
        } = source
        else {
            return Err(self.unsupported("this `for` (only `for k in pool`)", o));
        };
        let ast::ExprKind::Name(ast::Name::Pool(pid)) = pool.kind else {
            return Err(self.unsupported("a `for` over a pool parameter", o));
        };
        if self.item.is_some() {
            return Err(self.unsupported("a nested `for` over a pool", o));
        }
        let kind = self.m.kind_ix(self.m.p.pools[pid.index()].kind);
        let group = self.statics.pool_group(pid);
        let b = self.new_block(o);
        let done = self.new_block(o);
        self.finish(
            o,
            Term::ForPool {
                group,
                body: b,
                done,
            },
        );
        self.item = Some((item.slot.0, kind));
        self.enter(b);
        self.block(body)?;
        if self.is_open() {
            self.finish(
                o,
                Term::ForNext {
                    group,
                    body: b,
                    done,
                },
            );
        }
        self.item = None;
        self.enter(done);
        Ok(())
    }
}

/// A constant integer expression's value.
pub(crate) fn const_of(e: &ast::Expr) -> Option<i64> {
    match &e.kind {
        ast::ExprKind::Const(v) => Some(v.raw()),
        ast::ExprKind::Convert { value, .. } => const_of(value),
        _ => None,
    }
}

fn stmt_name(s: &StmtKind) -> &'static str {
    match s {
        StmtKind::Race { .. } => "`race`",
        StmtKind::Par { .. } => "`par`",
        StmtKind::Await(_) => "`await`",
        StmtKind::Call(_) => "a call",
        StmtKind::Cut { .. } => "`cut`",
        StmtKind::Suspend { .. } => "a named `suspend`",
        StmtKind::Match { .. } => "`match`",
        StmtKind::Repeat { .. } => "`repeat`",
        StmtKind::Guard { .. } => "`guard`",
        StmtKind::Destructure { .. } => "a destructuring `let`",
        StmtKind::Spawn { .. } => "a spawn with `else`",
        StmtKind::Goto { .. } => "`goto … seamless`",
        StmtKind::Kill(_) => "a `kill` of another actor",
        StmtKind::Play(_) | StmtKind::Music(_) => "sound",
        StmtKind::Text(_) => "text",
        StmtKind::Anim(_) => "`anim`",
        StmtKind::AllowTear(_) => "`allow tear`",
        StmtKind::Test(_) => "a test statement",
        _ => "this statement",
    }
}
