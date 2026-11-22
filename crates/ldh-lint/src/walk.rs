//! A walk over the typed AST's statements, expressions and written
//! places (units.rs lists the bodies). The matches are exhaustive on
//! purpose: a new statement or expression form fails to compile here
//! until each lint's reach over it is decided.

use ldh_ir::ast::{
    Arg, Block, Call, Clause, Expr, ExprKind, ForSource, KillTarget, Menu, MenuOption, MenuSource,
    Music, Place, PlaceBase, PlaceSeg, Spawn, Speed, Stmt, StmtKind, TemplatePart, TestStmt,
    Trigger, Wait, WaitFor,
};

pub use crate::units::{Owner, Unit, declarations, handler_name, units};

/// What a walk reports. Each method's default does nothing.
pub trait Visit<'a> {
    /// A statement, before its parts.
    fn enter(&mut self, _s: &'a Stmt) {}
    /// A statement, after its parts.
    fn leave(&mut self, _s: &'a Stmt) {}
    /// A block, before its statements and after them.
    fn open(&mut self) {}
    fn close(&mut self) {}
    /// An expression, before its parts.
    fn expr(&mut self, _e: &'a Expr) {}
    /// A place written: assigned, passed `inout`, or set by a test.
    fn write(&mut self, _p: &'a Place) {}
    /// Before each expression [`declarations`] walks: the actor or scene
    /// whose own names it may use, if it is one's field default or a
    /// scene's `map`.
    fn declaring(&mut self, _owner: Option<Owner>) {}
}

/// Walks a unit: its handler's trigger and guard, then its body.
pub fn unit<'a>(u: &Unit<'a>, v: &mut impl Visit<'a>) {
    if let Some(h) = u.handler {
        if let Trigger::When(e) = &h.trigger {
            expr(e, v);
        }
        if let Some(e) = &h.when {
            expr(e, v);
        }
    }
    block(&u.body.block, v);
}

pub fn block<'a>(b: &'a Block, v: &mut impl Visit<'a>) {
    v.open();
    for s in b {
        stmt(s, v);
    }
    v.close();
}

fn opt_block<'a>(b: &'a Option<Block>, v: &mut impl Visit<'a>) {
    if let Some(b) = b {
        block(b, v);
    }
}

pub fn stmt<'a>(s: &'a Stmt, v: &mut impl Visit<'a>) {
    v.enter(s);
    match &s.kind {
        StmtKind::Error
        | StmtKind::Break
        | StmtKind::Continue
        | StmtKind::Goto { .. }
        | StmtKind::Anim(_)
        | StmtKind::Music(Music::Stop | Music::Pause | Music::Rewind) => {}
        StmtKind::Let { value, .. } => expr(value, v),
        StmtKind::Destructure { bindings } => {
            for (_, e) in bindings {
                expr(e, v);
            }
        }
        StmtKind::Assign { place: p, value } => {
            place(p, v);
            expr(value, v);
        }
        StmtKind::Call(c) => call(c, v),
        StmtKind::If {
            clauses,
            then,
            otherwise,
        } => {
            self::clauses(clauses, v);
            block(then, v);
            opt_block(otherwise, v);
        }
        StmtKind::Guard { clauses, otherwise } => {
            self::clauses(clauses, v);
            block(otherwise, v);
        }
        StmtKind::Match { scrutinee, arms } => {
            expr(scrutinee, v);
            for a in arms {
                if let Some(g) = &a.guard {
                    expr(g, v);
                }
                block(&a.body, v);
            }
        }
        StmtKind::While { cond, max, body } => {
            expr(cond, v);
            if let Some(m) = max {
                expr(m, v);
            }
            block(body, v);
        }
        StmtKind::Repeat { count, body } => {
            expr(count, v);
            block(body, v);
        }
        StmtKind::For { source, body } => {
            match source {
                ForSource::Range { from, to, .. } => {
                    expr(from, v);
                    expr(to, v);
                }
                ForSource::Elements { source, .. } => expr(source, v),
                ForSource::Pool { pool, .. } => expr(pool, v),
                ForSource::Protocol { .. } | ForSource::Table { .. } => {}
            }
            block(body, v);
        }
        StmtKind::Return(e) => {
            if let Some(e) = e {
                expr(e, v);
            }
        }
        StmtKind::Wait(w) => match w {
            WaitFor::Frames(e) | WaitFor::Until(e) => expr(e, v),
            WaitFor::Press(_) | WaitFor::Release(_) | WaitFor::Yield => {}
        },
        StmtKind::Await(w) => wait(w, v),
        StmtKind::Race { branches, finally } | StmtKind::Par { branches, finally } => {
            for b in branches {
                block(b, v);
            }
            opt_block(finally, v);
        }
        StmtKind::Spawn {
            spawn: sp,
            otherwise,
        } => {
            spawn(sp, v);
            opt_block(otherwise, v);
        }
        StmtKind::Emit { args, .. } => {
            for e in args {
                expr(e, v);
            }
        }
        StmtKind::Kill(k) => match k {
            KillTarget::SelfActor => {}
            KillTarget::Actor(e) => expr(e, v),
        },
        StmtKind::Cut { body, .. } | StmtKind::Suspend { body, .. } | StmtKind::AllowTear(body) => {
            block(body, v)
        }
        StmtKind::Play(e) | StmtKind::Music(Music::Play(e)) => expr(e, v),
        StmtKind::Text(t) => {
            expr(&t.text, v);
            expr(&t.x, v);
            expr(&t.y, v);
            if let Some(Speed::Frames(e)) = &t.speed {
                expr(e, v);
            }
        }
        StmtKind::Test(t) => match t {
            TestStmt::Set { place: p, value } => {
                place(p, v);
                expr(value, v);
            }
            TestStmt::HoldFor { frames: e, .. } | TestStmt::Tick(e) | TestStmt::Expect(e) => {
                expr(e, v)
            }
            TestStmt::HoldUntil { cond, within, .. } => {
                expr(cond, v);
                expr(within, v);
            }
            TestStmt::ExpectWithin { frames, cond } => {
                expr(frames, v);
                expr(cond, v);
            }
            TestStmt::Press(_)
            | TestStmt::Release(_)
            | TestStmt::Screen { .. }
            | TestStmt::Seed(_)
            | TestStmt::Sav(_)
            | TestStmt::PowerCycle => {}
        },
    }
    v.leave(s);
}

fn clauses<'a>(cs: &'a [Clause], v: &mut impl Visit<'a>) {
    for c in cs {
        match c {
            Clause::Test(e) | Clause::Let { value: e, .. } => expr(e, v),
        }
    }
}

/// A written place: reported, then the expressions inside it.
pub fn place<'a>(p: &'a Place, v: &mut impl Visit<'a>) {
    v.write(p);
    if let PlaceBase::ActorField { actor, .. } = &p.base {
        expr(actor, v);
    }
    for s in &p.segs {
        if let PlaceSeg::Index { index, .. } = s {
            expr(index, v);
        }
    }
}

pub fn call<'a>(c: &'a Call, v: &mut impl Visit<'a>) {
    for a in &c.args {
        match a {
            Arg::Value(e) => expr(e, v),
            Arg::Inout(p) => place(p, v),
        }
    }
}

fn spawn<'a>(s: &'a Spawn, v: &mut impl Visit<'a>) {
    for a in &s.args {
        expr(&a.value, v);
    }
}

fn wait<'a>(w: &'a Wait, v: &mut impl Visit<'a>) {
    match w {
        Wait::Task(c) => call(c, v),
        Wait::Say { text, speed } => {
            expr(text, v);
            if let Some(Speed::Frames(e)) = speed {
                expr(e, v);
            }
        }
        Wait::Fade { frames, .. } => expr(frames, v),
        Wait::Menu(Menu { source, options }) => {
            match source {
                MenuSource::Items(items) => {
                    for e in items {
                        expr(e, v);
                    }
                }
                MenuSource::Targets(e) => expr(e, v),
            }
            for o in options {
                match o {
                    MenuOption::At { x, y } => {
                        expr(x, v);
                        expr(y, v);
                    }
                    MenuOption::Disabled(es) => {
                        for e in es {
                            expr(e, v);
                        }
                    }
                    MenuOption::Start(e) => expr(e, v),
                    MenuOption::Wrap | MenuOption::Axis(_) | MenuOption::Cursor(_) => {}
                }
            }
        }
        Wait::Dialog { text, choice } => {
            expr(text, v);
            if let Some(c) = choice {
                expr(c, v);
            }
        }
    }
}

pub fn expr<'a>(e: &'a Expr, v: &mut impl Visit<'a>) {
    v.expr(e);
    match &e.kind {
        ExprKind::Error
        | ExprKind::Const(_)
        | ExprKind::Text(_)
        | ExprKind::None
        | ExprKind::Name(_)
        | ExprKind::Member(_)
        | ExprKind::Row(..)
        | ExprKind::Frame { .. }
        | ExprKind::Frames(_)
        | ExprKind::Anim { .. }
        | ExprKind::TileKind { .. }
        | ExprKind::Button { .. }
        | ExprKind::SceneMap(_)
        | ExprKind::Default(_) => {}
        ExprKind::Template(parts) => {
            for p in parts {
                if let TemplatePart::Hole { value, .. } = p {
                    expr(value, v);
                }
            }
        }
        ExprKind::Field { base, .. }
        | ExprKind::OptField { base, .. }
        | ExprKind::Alive(base)
        | ExprKind::OptAlive(base)
        | ExprKind::Unary { operand: base, .. }
        | ExprKind::Convert { value: base, .. }
        | ExprKind::Is { value: base, .. } => expr(base, v),
        ExprKind::Index { base, index } => {
            expr(base, v);
            expr(index, v);
        }
        ExprKind::Coalesce { value, default } => {
            expr(value, v);
            expr(default, v);
        }
        ExprKind::Binary { lhs, rhs, .. } => {
            expr(lhs, v);
            expr(rhs, v);
        }
        ExprKind::If {
            cond,
            then,
            otherwise,
        } => {
            expr(cond, v);
            expr(then, v);
            expr(otherwise, v);
        }
        ExprKind::Call(c) | ExprKind::ChainCall(c) => call(c, v),
        ExprKind::Record { fields: es, .. }
        | ExprKind::Variant { payload: es, .. }
        | ExprKind::Array(es) => {
            for e in es {
                expr(e, v);
            }
        }
        ExprKind::Vector { x, y } => {
            expr(x, v);
            expr(y, v);
        }
        ExprKind::ArrayRule {
            from, to, element, ..
        } => {
            expr(from, v);
            expr(to, v);
            expr(element, v);
        }
        ExprKind::Spawn(s) => spawn(s, v),
        ExprKind::Await(w) => wait(w, v),
    }
}

/// The blocks directly inside a statement.
pub fn sub_blocks(s: &Stmt) -> Vec<&Block> {
    match &s.kind {
        StmtKind::If {
            then, otherwise, ..
        } => std::iter::once(then).chain(otherwise.as_ref()).collect(),
        StmtKind::Guard { otherwise, .. } => vec![otherwise],
        StmtKind::Match { arms, .. } => arms.iter().map(|a| &a.body).collect(),
        StmtKind::While { body, .. }
        | StmtKind::Repeat { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::Cut { body, .. }
        | StmtKind::Suspend { body, .. }
        | StmtKind::AllowTear(body) => vec![body],
        StmtKind::Race { branches, finally } | StmtKind::Par { branches, finally } => {
            branches.iter().chain(finally.as_ref()).collect()
        }
        StmtKind::Spawn { otherwise, .. } => otherwise.iter().collect(),
        _ => Vec::new(),
    }
}
