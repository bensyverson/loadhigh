//! `for x in arr`, `for (i, x) in arr`, `for r in table` and `for (k, r)
//! in table` (04 ▸ 3; ldh-interp lifecycle.rs ▸ for_loop), rewritten
//! before lowering into the range walk the code lowering already builds
//! (ranges.rs), so waits, `break`, `continue`, frames and trail locals are
//! that walk's:
//!
//! ```text
//! for (i, x) in src { body }  =>  for c in 0..=N-1 { let i = c; let x = src[c]; body }
//! ```
//!
//! `c` is a hidden `u8` (the ROM indexes no further, so a walk over more than 256
//! elements is refused), `i` a `let` of the pair binder's own type (an `arr.Index` or a
//! table's `Row`) holding `c`, and `x` a copy of the element, which a
//! computed index reads as any other element (indexed.rs; a table's
//! through the table cursor, table_rows.rs).
//!
//! The interpreter walks the array as it was when the loop began (rulings
//! ▸ Hundred-twentieth round: arrays are fixed length, so only element
//! values the body writes are at stake). The rewrite reads it in place
//! only where it can show nothing changes it while the walk runs: a ROM
//! table, a top-level `let` and a callable's local `let` never change, and
//! any other place it can name is unchanged by a body that never waits,
//! whose every statement, and every statement of what it calls, is one
//! whose effects the rewrite sees ([`plain`]) and none of which writes it.
//! That in-place read also leans on the checker's D-EXCLUSIVITY, which
//! refuses a walked array written through an `inout` alias of it: the
//! rewrite sees no write through a parameter's name.
//! Every other walk first copies the array, once, into a hidden `let`
//! (its binder's origin [`Hidden::Snapshot`]), and walks the copy, which
//! is the ruled snapshot whatever the body does:
//!
//! ```text
//! for x in src { body }  =>  let s = src; for c in 0..=N-1 { let x = s[c]; body }
//! ```
//!
//! The copy is a frame local in a `proc`, `fn` or task (frames.rs), and a
//! static buffer of its own in a script or handler (snapshots.rs), which a
//! pooled kind's slots would share across a wait, so that case is refused
//! where it is lowered. A ring, which the interpreter walks oldest to
//! newest, and a walk over more than 256 elements are refused by name.
//!
//! A walk the rewrite refuses stays as it is, and its reason is kept by
//! the walk's origin for the lowering to give where it lowers the `for`
//! (code_flow.rs ▸ for_stmt): a body no scene reaches is never lowered, so
//! it must never refuse the program.

use ldh_ir::ast::{
    self, Arg, Builtin, Call, Callee, Expr, ExprKind, ForSource, Hidden, Local, LocalSlot,
    Mutability, Name, Origin, Place, PlaceBase, Program, Stmt, StmtKind, Type,
};
use ldh_ir::reach::{expr_children, reached_callables, stmt_roots, visit};
use ldh_tables::{Scalar, Value};

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// The reason each refused walk gives, by the `for`'s origin.
pub(crate) type Refusals = HashMap<Origin, &'static str>;

/// What the rewrite decided about the program's walks.
#[derive(Clone, Default)]
pub(crate) struct Walks {
    /// The refused walks' reasons.
    pub refused: Refusals,
    /// The snapshot binders (by origin) of the copying walks whose body
    /// can wait: a static buffer holds across the wait only for an owner
    /// with one instance (snapshots.rs).
    pub waiting: HashSet<Origin>,
}

/// How a walk reads its array.
#[derive(Clone, Copy, PartialEq)]
enum Read {
    /// The array itself, which nothing changes while the walk runs.
    InPlace,
    /// A copy taken at the walk's entry.
    Copy,
}

/// What the walked place is, for deciding whether it can change.
#[derive(Clone, Copy, PartialEq)]
enum Root {
    /// A table, a top-level `let` or a callable's local `let`: nothing
    /// writes it.
    Stable,
    /// A callable's local `var`: only this body writes it.
    Local(LocalSlot),
    /// A parameter, which arrives by address (an `inout` place of the
    /// caller's, or a by-value array: array_args.rs), so it may be any
    /// place of its type.
    Param,
    /// A top-level `var`.
    Global(ast::GlobalId),
    /// A field of a scene or an actor, which another trail may write.
    Field,
}

/// Whether `binder` is a walk's copy (its origin [`Hidden::Snapshot`]).
pub(crate) fn is_snapshot(binder: &ast::Binder) -> bool {
    binder.origin.link == ast::Link::Hidden(Hidden::Snapshot)
}

/// The program with every `for` over an array or a table that can be
/// rewritten rewritten, and what was decided about the walks; None when
/// it has no such `for` (and so is lowered as it stands).
pub(crate) fn rewrite(p: &Program) -> Option<(Program, Walks)> {
    if !has_walk(p) {
        return None;
    }
    let mut out = p.clone();
    let walks = RefCell::new(Walks::default());
    let owner = Cx {
        p,
        walks: &walks,
        callable: false,
    };
    for k in &mut out.kinds {
        for h in &mut k.handlers {
            owner.body(&mut h.body);
        }
        owner.body(&mut k.script);
    }
    for s in &mut out.scenes {
        for h in &mut s.handlers {
            owner.body(&mut h.body);
        }
        owner.body(&mut s.script);
    }
    let callable = Cx {
        callable: true,
        ..owner
    };
    for c in &mut out.callables {
        callable.body(&mut c.body);
    }
    Some((out, walks.into_inner()))
}

fn is_walk(s: &Stmt) -> bool {
    matches!(
        s.kind,
        StmtKind::For {
            source: ForSource::Elements { .. } | ForSource::Table { .. },
            ..
        }
    )
}

fn has_walk(p: &Program) -> bool {
    let mut found = false;
    let mut look = |b: &ast::Block| visit(b, &mut |s| found |= is_walk(s));
    for k in &p.kinds {
        k.handlers.iter().for_each(|h| look(&h.body.block));
        look(&k.script.block);
    }
    for s in &p.scenes {
        s.handlers.iter().for_each(|h| look(&h.body.block));
        look(&s.script.block);
    }
    p.callables.iter().for_each(|c| look(&c.body.block));
    found
}

#[derive(Clone, Copy)]
struct Cx<'a> {
    p: &'a Program,
    walks: &'a RefCell<Walks>,
    /// Whether the body is a callable's: a script's local array has no
    /// computed index (arrays.rs), a frame's has (array_args.rs).
    callable: bool,
}

impl Cx<'_> {
    /// Rewrites `body`'s block, adding the walks' hidden locals to it.
    fn body(&self, body: &mut ast::Body) {
        let mut block = std::mem::take(&mut body.block);
        self.block(&mut body.locals, &mut block);
        body.block = block;
    }

    fn block(&self, locals: &mut Vec<Local>, block: &mut ast::Block) {
        let old = std::mem::take(block);
        for mut s in old {
            for child in children(&mut s.kind) {
                self.block(locals, child);
            }
            block.extend(self.stmt(locals, s));
        }
    }

    /// What walk `source` over `body` reads (the array, its length, its
    /// element's type and how it reads it), else why it is refused.
    fn plan(
        &self,
        locals: &[Local],
        source: &ForSource,
        body: &ast::Block,
    ) -> Result<(Expr, u32, Type, Read), &'static str> {
        let (src, len, elem) = match source {
            ForSource::Elements { source, .. } => match &source.ty {
                Type::Array(elem, n) => (source.clone(), *n, (**elem).clone()),
                _ => return Err("a `for` over a ring"),
            },
            ForSource::Table { table, .. } => {
                let d = &self.p.tables[table.index()];
                let src = Expr {
                    ty: crate::table_rows::table_type(self.p, *table),
                    origin: d.origin,
                    kind: ExprKind::Name(Name::Table(*table)),
                };
                (src, d.rows.len() as u32, Type::Record(d.record))
            }
            _ => return Err("a `for` of this form"),
        };
        if len > 256 {
            return Err("a `for` over more than 256 elements");
        }
        let read = self.read(locals, &src, body);
        Ok((src, len, elem, read))
    }

    /// The statements `s` stands for: itself, or its range walk after the
    /// copy it reads; none for a walk over no elements.
    fn stmt(&self, locals: &mut Vec<Local>, s: Stmt) -> Vec<Stmt> {
        let StmtKind::For { source, body } = &s.kind else {
            return vec![s];
        };
        if !is_walk(&s) {
            return vec![s];
        }
        let (src, len, elem, read) = match self.plan(locals, source, body) {
            Ok(plan) => plan,
            Err(why) => {
                self.walks.borrow_mut().refused.insert(s.origin, why);
                return vec![s];
            }
        };
        let waits = crate::waits::body_waits(self.p, body) != Some(ldh_check::Waits::Never);
        let Stmt {
            origin,
            kind: StmtKind::For { source, body },
        } = s
        else {
            return Vec::new();
        };
        let (index, item) = match source {
            ForSource::Elements { index, item, .. } => (index, item),
            ForSource::Table { row, item, .. } => (row, item),
            _ => return Vec::new(),
        };
        if len == 0 {
            return Vec::new();
        }
        let hidden = |why| Origin::hidden(origin.file, origin.span, why);
        let mut out = Vec::new();
        let src = match read {
            Read::InPlace => src,
            Read::Copy => {
                let slot = LocalSlot(locals.len() as u32);
                locals.push(Local {
                    name: None,
                    ty: src.ty.clone(),
                    mutability: Mutability::Let,
                });
                let at = hidden(Hidden::Snapshot);
                if waits {
                    self.walks.borrow_mut().waiting.insert(at);
                }
                let copy = Expr {
                    ty: src.ty.clone(),
                    origin: at,
                    kind: ExprKind::Name(Name::Local(slot)),
                };
                out.push(Stmt {
                    origin: at,
                    kind: StmtKind::Let {
                        binder: ast::Binder { slot, origin: at },
                        value: src,
                    },
                });
                copy
            }
        };
        let width = Scalar::U8;
        let counter = LocalSlot(locals.len() as u32);
        locals.push(Local {
            name: None,
            ty: Type::Scalar(width),
            mutability: Mutability::Let,
        });
        let name_of_counter = |ty: Type| Expr {
            ty,
            origin: hidden(Hidden::Copy),
            kind: ExprKind::Name(Name::Local(counter)),
        };
        let mut head = Vec::new();
        if let Some(b) = index {
            let ty = locals[b.slot.index()].ty.clone();
            head.push(Stmt {
                origin: hidden(Hidden::Copy),
                kind: StmtKind::Let {
                    binder: b,
                    value: name_of_counter(ty),
                },
            });
        }
        head.push(Stmt {
            origin: hidden(Hidden::Copy),
            kind: StmtKind::Let {
                binder: item,
                value: Expr {
                    ty: elem,
                    origin: hidden(Hidden::Copy),
                    kind: ExprKind::Index {
                        base: Box::new(src),
                        index: Box::new(name_of_counter(Type::Scalar(width))),
                    },
                },
            },
        });
        head.extend(body);
        let constant = |n: i64| Expr {
            ty: Type::Scalar(width),
            origin: hidden(Hidden::Temporary),
            kind: ExprKind::Const(Value::new(n, width)),
        };
        out.push(Stmt {
            origin,
            kind: StmtKind::For {
                source: ForSource::Range {
                    binder: ast::Binder {
                        slot: counter,
                        origin: hidden(Hidden::Temporary),
                    },
                    from: constant(0),
                    to: constant(i64::from(len) - 1),
                    inclusive: true,
                },
                body: head,
            },
        });
        out
    }

    /// Whether the walk of `src` over `body` can read `src` in place,
    /// seeing what the interpreter's snapshot holds, or must copy it.
    fn read(&self, locals: &[Local], src: &Expr, body: &ast::Block) -> Read {
        let Some(root) = self.root(locals, src) else {
            return Read::Copy;
        };
        if root == Root::Stable {
            return Read::InPlace;
        }
        // Another trail may write it while this one waits.
        if crate::waits::body_waits(self.p, body) != Some(ldh_check::Waits::Never) {
            return Read::Copy;
        }
        let walked = Walked {
            p: self.p,
            root,
            ty: &src.ty,
        };
        let mut seen = true;
        let mut scan = |s: &Stmt| seen &= plain(self.p, s) && !walked.writes(s);
        visit(body, &mut scan);
        for id in reached_callables(self.p, body) {
            visit(&self.p.callables[id.index()].body.block, &mut scan);
        }
        if seen { Read::InPlace } else { Read::Copy }
    }

    /// What `e`, the walked array, names; None for an array no place
    /// holds whole for the walk to read in place (a script's local, an
    /// element at a computed index, a value an expression computes).
    fn root(&self, locals: &[Local], e: &Expr) -> Option<Root> {
        match &e.kind {
            ExprKind::Name(Name::Table(_)) => Some(Root::Stable),
            ExprKind::Name(Name::Global(g)) => {
                Some(if self.p.globals[g.index()].mutability == Mutability::Let {
                    Root::Stable
                } else {
                    Root::Global(*g)
                })
            }
            ExprKind::Name(Name::Local(s)) if self.callable => Some(
                if locals.get(s.index()).map(|l| l.mutability) == Some(Mutability::Let) {
                    Root::Stable
                } else {
                    Root::Local(*s)
                },
            ),
            ExprKind::Name(Name::Param(_)) => Some(Root::Param),
            ExprKind::Name(
                Name::OwnerField(_) | Name::SceneField(..) | Name::SelfActor | Name::Single(_),
            ) => Some(Root::Field),
            ExprKind::Field { base, .. } => match base.ty {
                // A field of the actor a reference names.
                Type::Kind(_) | Type::Protocol(_) | Type::Optional(_) => Some(Root::Field),
                _ => self.root(locals, base),
            },
            ExprKind::Index { base, index } => {
                let stable = match &index.kind {
                    ExprKind::Const(_) => true,
                    ExprKind::Name(Name::Local(s)) => {
                        locals.get(s.index()).map(|l| l.mutability) == Some(Mutability::Let)
                    }
                    _ => false,
                };
                stable.then(|| self.root(locals, base)).flatten()
            }
            _ => None,
        }
    }
}

/// `s`'s nested blocks.
fn children(k: &mut StmtKind) -> Vec<&mut ast::Block> {
    match k {
        StmtKind::If {
            then, otherwise, ..
        } => std::iter::once(then).chain(otherwise.as_mut()).collect(),
        StmtKind::Guard { otherwise, .. } => vec![otherwise],
        StmtKind::Match { arms, .. } => arms.iter_mut().map(|a| &mut a.body).collect(),
        StmtKind::While { body, .. }
        | StmtKind::Repeat { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::Suspend { body, .. }
        | StmtKind::Cut { body, .. }
        | StmtKind::AllowTear(body) => vec![body],
        StmtKind::Race { branches, finally } | StmtKind::Par { branches, finally } => {
            branches.iter_mut().chain(finally.as_mut()).collect()
        }
        StmtKind::Spawn {
            otherwise: Some(b), ..
        } => vec![b],
        _ => Vec::new(),
    }
}

/// Whether every write statement `s` makes, apart from its nested blocks
/// (which the walk visits as statements) and its calls of `proc`s and
/// `fn`s (whose bodies it visits too), is one the rewrite sees: an
/// assignment, or an `&` argument. An `emit` runs handlers at once (ldh-
/// interp scheduler.rs ▸ emit), a spawn runs every default of its kind
/// (lifecycle.rs ▸ start_fields), and `restore` writes every saved `var`,
/// so none is plain. Another actor's `kill` only marks it (its `finally`
/// bodies run in phase 5; lifecycle.rs ▸ kill). Every form is named, so
/// a new one must be judged here.
fn plain(p: &Program, s: &Stmt) -> bool {
    let mut spawns = false;
    ldh_ir::spawns::spawns_of(s, &mut |_| spawns = true);
    if spawns {
        return false;
    }
    let own = match &s.kind {
        StmtKind::Call(c) => !restores(c),
        StmtKind::Emit { .. } | StmtKind::Spawn { .. } | StmtKind::Test(_) | StmtKind::Error => {
            false
        }
        // An own `kill` and a `goto` stop the trail: it reads nothing more
        // of the walk.
        StmtKind::Kill(_) | StmtKind::Goto { .. } => true,
        StmtKind::Let { .. }
        | StmtKind::Destructure { .. }
        | StmtKind::Assign { .. }
        | StmtKind::If { .. }
        | StmtKind::Guard { .. }
        | StmtKind::Match { .. }
        | StmtKind::While { .. }
        | StmtKind::Repeat { .. }
        | StmtKind::For { .. }
        | StmtKind::Break
        | StmtKind::Continue
        | StmtKind::Return(_)
        | StmtKind::Wait(_)
        | StmtKind::Await(_)
        | StmtKind::Race { .. }
        | StmtKind::Par { .. }
        | StmtKind::Cut { .. }
        | StmtKind::Suspend { .. }
        | StmtKind::AllowTear(_)
        | StmtKind::Play(_)
        | StmtKind::Music(_)
        | StmtKind::Anim(_)
        | StmtKind::Text(_) => true,
    };
    let mut seen = Vec::new();
    own && stmt_roots(s)
        .into_iter()
        .all(|e| !restores_in(p, e, &mut seen))
}

fn restores(c: &Call) -> bool {
    matches!(c.callee, Callee::Builtin(Builtin::Restore))
}

/// Whether evaluating `e` can run a `restore`: in it, or in a default it
/// leaves out (each followed once).
fn restores_in(p: &Program, e: &Expr, seen: &mut Vec<ast::DefaultOf>) -> bool {
    match &e.kind {
        ExprKind::Call(c) | ExprKind::ChainCall(c) if restores(c) => return true,
        ExprKind::Default(d) => {
            if seen.contains(d) {
                return false;
            }
            seen.push(*d);
            return ldh_ir::reach::default_of(p, d).is_some_and(|x| restores_in(p, x, seen));
        }
        _ => {}
    }
    expr_children(e)
        .into_iter()
        .any(|x| restores_in(p, x, seen))
}

/// The array a walk reads in place, for finding what writes it.
struct Walked<'a> {
    p: &'a Program,
    root: Root,
    /// Its type, which a write through another name must pass through.
    ty: &'a Type,
}

impl Walked<'_> {
    /// Whether statement `s` can write the array: an assignment to it, or
    /// an `&` argument that reaches it.
    fn writes(&self, s: &Stmt) -> bool {
        match &s.kind {
            StmtKind::Assign { place, .. } if self.reaches(place) => return true,
            StmtKind::Call(c) if self.call(c) => return true,
            StmtKind::Await(ast::Wait::Task(c)) if self.call(c) => return true,
            _ => {}
        }
        stmt_roots(s).into_iter().any(|e| self.expr(e))
    }

    fn expr(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Call(c) | ExprKind::ChainCall(c) if self.call(c) => return true,
            ExprKind::Await(w) => {
                if let ast::Wait::Task(c) = &**w
                    && self.call(c)
                {
                    return true;
                }
            }
            _ => {}
        }
        expr_children(e).into_iter().any(|x| self.expr(x))
    }

    fn call(&self, c: &Call) -> bool {
        c.args.iter().any(|a| match a {
            Arg::Inout(p) => self.reaches(p),
            Arg::Value(_) => false,
        })
    }

    /// Whether a write to `place` can change the array: the same variable
    /// by name, or, through what another name may alias (a parameter, a
    /// field reached through a reference), any place whose path holds a
    /// value of the array's type.
    fn reaches(&self, place: &Place) -> bool {
        let by_type = || {
            let mut tys = vec![&place.ty];
            tys.extend(place.segs.iter().map(|s| match s {
                ast::PlaceSeg::Field { base_ty, .. } | ast::PlaceSeg::Index { base_ty, .. } => {
                    base_ty
                }
            }));
            tys.into_iter().any(|t| holds(self.p, t, self.ty, 0))
        };
        match (self.root, &place.base) {
            (Root::Stable, _) => false,
            (Root::Local(a), PlaceBase::Name(Name::Local(b))) => a == *b,
            (Root::Local(_), _) => false,
            (Root::Global(a), PlaceBase::Name(Name::Global(b))) => a == *b,
            (Root::Global(_), _) => false,
            (Root::Param | Root::Field, PlaceBase::Name(Name::Local(_))) => false,
            (Root::Param | Root::Field, _) => by_type(),
        }
    }
}

/// Whether a value of type `t` is, or holds, one of type `target`: a
/// record's or an array's parts, an optional's value, any union.
fn holds(p: &Program, t: &Type, target: &Type, depth: u32) -> bool {
    if t == target {
        return true;
    }
    if depth > 16 {
        return true;
    }
    match t {
        Type::Array(e, _) | Type::Ring(e, _) | Type::Optional(e) => holds(p, e, target, depth + 1),
        Type::Record(r) => p.records[r.index()]
            .fields
            .iter()
            .any(|f| holds(p, &f.ty, target, depth + 1)),
        Type::Union(_) => true,
        _ => false,
    }
}
