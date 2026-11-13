//! From a statement's CST expression to the typed AST's (design part 12 ▸
//! The typed AST): the statements still walk the CST (leaf YiU7Z2 moves
//! them), and every expression they evaluate is looked up here by its node
//! key and evaluated from the typed AST, which holds its type, its
//! conversions and its resolved names.
//!
//! An expression stands at the CST node its origin links, or, for a
//! conversion `fit` or `operands` inserted, at its operand's node: the
//! outermost typed node at a key is the value that position takes, so
//! `w = a` with a `u8` `a` and a `u16` `w` evaluates `widen<u16>(a)`.

use std::collections::HashMap;

use ldh_ir::ast::{
    self, Arg, Block, Call, Clause, CstKey, Expr, ExprKind, ForSource, Hidden, Link, Local, Menu,
    MenuOption, MenuSource, Owner, Param, Place, PlaceBase, PlaceSeg, Program, Speed, StmtKind,
    TemplatePart, TestStmt, Trigger, Wait, WaitFor,
};

/// What a typed expression's names are read against: its body's locals,
/// its callable's parameters and its owner.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scope<'a> {
    pub locals: &'a [Local],
    pub params: &'a [Param],
    pub owner: Option<Owner>,
}

/// Every expression of a typed program, by the CST node it stands at, and
/// every call statement, by its statement's node.
#[derive(Default)]
pub struct Index<'a> {
    exprs: HashMap<CstKey, (&'a Expr, Scope<'a>)>,
    calls: HashMap<CstKey, (&'a Call, Scope<'a>)>,
}

enum Item<'a> {
    Block(&'a Block),
    Expr(&'a Expr),
    Call(&'a Call),
    Place(&'a Place),
    Wait(&'a Wait),
}

/// The typed AST's key for the checker's node key `k`.
pub fn cst_key(k: ldh_check::NodeKey) -> CstKey {
    CstKey {
        file: k.file,
        start: k.start,
        end: k.end,
        kind: ast::CstKind(k.kind as u16),
    }
}

/// The CST node `e` stands at: its own, or through the conversions `fit`
/// and `operands` inserted, its operand's.
fn key_of(mut e: &Expr) -> Option<CstKey> {
    loop {
        match (&e.origin.link, &e.kind) {
            (Link::Cst(_), _) => return e.origin.cst_key(),
            (Link::Hidden(Hidden::Conversion), ExprKind::Convert { value, .. }) => e = value,
            _ => return None,
        }
    }
}

impl<'a> Index<'a> {
    /// The index of every expression in `p`.
    pub fn build(p: &'a Program) -> Self {
        let mut ix = Index::default();
        let top = Scope::default();
        for g in &p.globals {
            ix.walk(g.value.iter().map(Item::Expr).collect(), top);
        }
        for c in &p.callables {
            let params = Scope {
                params: &c.params,
                ..top
            };
            ix.walk(
                c.params
                    .iter()
                    .filter_map(|q| q.default.as_ref())
                    .map(Item::Expr)
                    .collect(),
                top,
            );
            ix.body(&c.body, params);
        }
        for (i, k) in p.kinds.iter().enumerate() {
            let owner = Scope {
                owner: Some(Owner::Kind(ast::KindId(i as u32))),
                ..top
            };
            let defaults = k.fields.iter().filter_map(|f| f.decl.default.as_ref());
            ix.walk(defaults.map(Item::Expr).collect(), owner);
            ix.handlers(&k.handlers, owner);
            ix.body(&k.script, owner);
        }
        for (i, s) in p.scenes.iter().enumerate() {
            let owner = Scope {
                owner: Some(Owner::Scene(ast::SceneId(i as u32))),
                ..top
            };
            let defaults = s.fields.iter().filter_map(|f| f.default.as_ref());
            ix.walk(defaults.map(Item::Expr).collect(), owner);
            ix.handlers(&s.handlers, owner);
            ix.body(&s.script, owner);
        }
        for t in &p.tests {
            ix.body(&t.body, top);
        }
        ix
    }

    /// The typed expression at `key`, and the scope its names are read in.
    pub fn get(&self, key: &CstKey) -> Option<(&'a Expr, Scope<'a>)> {
        self.exprs.get(key).copied()
    }

    /// The typed call of the call statement at `key`, positional and
    /// complete (part 12 ▸ The typed AST 5), and its scope.
    pub fn call(&self, key: &CstKey) -> Option<(&'a Call, Scope<'a>)> {
        self.calls.get(key).copied()
    }

    fn handlers(&mut self, hs: &'a [ast::Handler], owner: Scope<'a>) {
        for h in hs {
            let scope = Scope {
                locals: &h.body.locals,
                ..owner
            };
            let mut todo: Vec<Item<'a>> = h.when.iter().map(Item::Expr).collect();
            if let Trigger::When(c) = &h.trigger {
                todo.push(Item::Expr(c));
            }
            todo.push(Item::Block(&h.body.block));
            self.walk(todo, scope);
        }
    }

    fn body(&mut self, b: &'a ast::Body, outer: Scope<'a>) {
        let scope = Scope {
            locals: &b.locals,
            ..outer
        };
        self.walk(vec![Item::Block(&b.block)], scope);
    }

    /// Every expression under `todo`, each parent before its children, so
    /// the outermost node at a key is the one kept. A loop, not a
    /// recursion: expressions nest as deep as the source does.
    fn walk(&mut self, mut todo: Vec<Item<'a>>, scope: Scope<'a>) {
        while let Some(item) = todo.pop() {
            match item {
                Item::Block(b) => {
                    for s in b {
                        if let (StmtKind::Call(c), Some(k)) = (&s.kind, s.origin.cst_key()) {
                            self.calls.entry(k).or_insert((c, scope));
                        }
                        stmt_children(&s.kind, &mut todo);
                    }
                }
                Item::Expr(e) => {
                    if let Some(k) = key_of(e) {
                        self.exprs.entry(k).or_insert((e, scope));
                    }
                    expr_children(&e.kind, &mut todo);
                }
                Item::Call(c) => call_children(c, &mut todo),
                Item::Place(p) => place_children(p, &mut todo),
                Item::Wait(w) => wait_children(w, &mut todo),
            }
        }
    }
}

fn call_children<'a>(c: &'a Call, todo: &mut Vec<Item<'a>>) {
    for a in &c.args {
        match a {
            Arg::Value(e) => todo.push(Item::Expr(e)),
            Arg::Inout(p) => todo.push(Item::Place(p)),
        }
    }
}

fn place_children<'a>(p: &'a Place, todo: &mut Vec<Item<'a>>) {
    if let PlaceBase::ActorField { actor, .. } = &p.base {
        todo.push(Item::Expr(actor));
    }
    for s in &p.segs {
        if let PlaceSeg::Index { index, .. } = s {
            todo.push(Item::Expr(index));
        }
    }
}

fn speed<'a>(s: &'a Option<Speed>, todo: &mut Vec<Item<'a>>) {
    if let Some(Speed::Frames(e)) = s {
        todo.push(Item::Expr(e));
    }
}

fn wait_children<'a>(w: &'a Wait, todo: &mut Vec<Item<'a>>) {
    match w {
        Wait::Task(c) => todo.push(Item::Call(c)),
        Wait::Say { text, speed: s } => {
            todo.push(Item::Expr(text));
            speed(s, todo);
        }
        Wait::Fade { frames, .. } => todo.push(Item::Expr(frames)),
        Wait::Menu(Menu { source, options }) => {
            match source {
                MenuSource::Items(es) => todo.extend(es.iter().map(Item::Expr)),
                MenuSource::Targets(e) => todo.push(Item::Expr(e)),
            }
            for o in options {
                match o {
                    MenuOption::At { x, y } => todo.extend([Item::Expr(x), Item::Expr(y)]),
                    MenuOption::Disabled(es) => todo.extend(es.iter().map(Item::Expr)),
                    MenuOption::Start(e) => todo.push(Item::Expr(e)),
                    MenuOption::Wrap | MenuOption::Axis(_) | MenuOption::Cursor(_) => {}
                }
            }
        }
        Wait::Dialog { text, choice } => {
            todo.push(Item::Expr(text));
            todo.extend(choice.iter().map(Item::Expr));
        }
    }
}

fn expr_children<'a>(k: &'a ExprKind, todo: &mut Vec<Item<'a>>) {
    use ExprKind as K;
    match k {
        K::Const(_)
        | K::Text(_)
        | K::None
        | K::Name(_)
        | K::Member(_)
        | K::Row(..)
        | K::Frame { .. }
        | K::Frames(_)
        | K::Anim { .. }
        | K::TileKind { .. }
        | K::Button { .. }
        | K::SceneMap(_)
        | K::Default(_) => {}
        K::Template(parts) => {
            for p in parts {
                if let TemplatePart::Hole { value, .. } = p {
                    todo.push(Item::Expr(value));
                }
            }
        }
        K::Field { base, .. } | K::OptField { base, .. } | K::Alive(base) | K::OptAlive(base) => {
            todo.push(Item::Expr(base))
        }
        K::Unary { operand: e, .. } | K::Convert { value: e, .. } | K::Is { value: e, .. } => {
            todo.push(Item::Expr(e))
        }
        K::Index { base: a, index: b }
        | K::Coalesce {
            value: a,
            default: b,
        }
        | K::Binary { lhs: a, rhs: b, .. }
        | K::Vector { x: a, y: b } => todo.extend([Item::Expr(a), Item::Expr(b)]),
        K::If {
            cond,
            then,
            otherwise,
        } => todo.extend([Item::Expr(cond), Item::Expr(then), Item::Expr(otherwise)]),
        K::ArrayRule {
            from, to, element, ..
        } => todo.extend([Item::Expr(from), Item::Expr(to), Item::Expr(element)]),
        K::Call(c) | K::ChainCall(c) => todo.push(Item::Call(c)),
        K::Record { fields: es, .. } | K::Variant { payload: es, .. } | K::Array(es) => {
            todo.extend(es.iter().map(Item::Expr))
        }
        K::Spawn(s) => todo.extend(s.args.iter().map(|a| Item::Expr(&a.value))),
        K::Await(w) => todo.push(Item::Wait(w)),
    }
}

fn clauses<'a>(cs: &'a [Clause], todo: &mut Vec<Item<'a>>) {
    for c in cs {
        match c {
            Clause::Test(e) | Clause::Let { value: e, .. } => todo.push(Item::Expr(e)),
        }
    }
}

fn stmt_children<'a>(k: &'a StmtKind, todo: &mut Vec<Item<'a>>) {
    use StmtKind as S;
    match k {
        S::Let { value, .. } => todo.push(Item::Expr(value)),
        S::Destructure { bindings } => todo.extend(bindings.iter().map(|(_, e)| Item::Expr(e))),
        S::Assign { place, value } => todo.extend([Item::Place(place), Item::Expr(value)]),
        S::Call(c) => todo.push(Item::Call(c)),
        S::If {
            clauses: cs,
            then,
            otherwise,
        } => {
            clauses(cs, todo);
            todo.push(Item::Block(then));
            todo.extend(otherwise.iter().map(Item::Block));
        }
        S::Guard {
            clauses: cs,
            otherwise,
        } => {
            clauses(cs, todo);
            todo.push(Item::Block(otherwise));
        }
        S::Match { scrutinee, arms } => {
            todo.push(Item::Expr(scrutinee));
            for a in arms {
                todo.extend(a.guard.iter().map(Item::Expr));
                todo.push(Item::Block(&a.body));
            }
        }
        S::While { cond, max, body } => {
            todo.push(Item::Expr(cond));
            todo.extend(max.iter().map(Item::Expr));
            todo.push(Item::Block(body));
        }
        S::Repeat { count, body } => todo.extend([Item::Expr(count), Item::Block(body)]),
        S::For { source, body } => {
            match source {
                ForSource::Range { from, to, .. } => {
                    todo.extend([Item::Expr(from), Item::Expr(to)])
                }
                ForSource::Elements { source: e, .. } | ForSource::Pool { pool: e, .. } => {
                    todo.push(Item::Expr(e))
                }
                ForSource::Protocol { .. } | ForSource::Table { .. } => {}
            }
            todo.push(Item::Block(body));
        }
        S::Return(e) => todo.extend(e.iter().map(Item::Expr)),
        S::Wait(WaitFor::Frames(e) | WaitFor::Until(e)) => todo.push(Item::Expr(e)),
        S::Await(w) => todo.push(Item::Wait(w)),
        S::Race { branches, finally } | S::Par { branches, finally } => {
            todo.extend(branches.iter().map(Item::Block));
            todo.extend(finally.iter().map(Item::Block));
        }
        S::Spawn { spawn, otherwise } => {
            todo.extend(spawn.args.iter().map(|a| Item::Expr(&a.value)));
            todo.extend(otherwise.iter().map(Item::Block));
        }
        S::Emit { args, .. } => todo.extend(args.iter().map(Item::Expr)),
        S::Kill(ast::KillTarget::Actor(e)) => todo.push(Item::Expr(e)),
        S::Cut { body, .. } | S::Suspend { body, .. } | S::AllowTear(body) => {
            todo.push(Item::Block(body))
        }
        S::Text(t) => {
            todo.extend([Item::Expr(&t.text), Item::Expr(&t.x), Item::Expr(&t.y)]);
            speed(&t.speed, todo);
        }
        S::Test(t) => match t {
            TestStmt::Set { place, value } => todo.extend([Item::Place(place), Item::Expr(value)]),
            TestStmt::HoldFor { frames: e, .. } | TestStmt::Tick(e) | TestStmt::Expect(e) => {
                todo.push(Item::Expr(e))
            }
            TestStmt::HoldUntil { cond, within, .. } => {
                todo.extend([Item::Expr(cond), Item::Expr(within)])
            }
            TestStmt::ExpectWithin { frames, cond } => {
                todo.extend([Item::Expr(frames), Item::Expr(cond)])
            }
            TestStmt::Press(_)
            | TestStmt::Release(_)
            | TestStmt::Screen { .. }
            | TestStmt::Seed(_)
            | TestStmt::Sav(_)
            | TestStmt::PowerCycle => {}
        },
        S::Break
        | S::Continue
        | S::Wait(_)
        | S::Kill(_)
        | S::Goto { .. }
        | S::Play(_)
        | S::Music(_)
        | S::Anim(_) => {}
    }
}
