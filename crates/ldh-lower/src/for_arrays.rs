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
//! through the table cursor, table_rows.rs). The interpreter walks the
//! array as it was when the loop began, so the rewrite reads it in place
//! only where nothing can change it while the walk runs, and refuses by
//! name where something can: a ROM table, a top-level `let` and a local
//! `let` never change; any other array must not be written by the body
//! (nor by a call it makes, nor by a `restore`), and its body must not
//! wait, since another trail may write it meanwhile. A ring, which the
//! interpreter walks oldest to newest, and a source that is not a place
//! are refused by name.
//!
//! A walk the rewrite refuses stays as it is, and its reason is kept by
//! the walk's origin for the lowering to give where it lowers the `for`
//! (code_flow.rs ▸ for_stmt): a body no scene reaches is never lowered, so
//! it must never refuse the program.

use ldh_ir::ast::{
    self, Arg, Builtin, Call, Callee, Expr, ExprKind, ForSource, Hidden, Local, LocalSlot,
    Mutability, Name, Origin, Place, PlaceBase, Program, Stmt, StmtKind, Type,
};
use ldh_ir::reach::{expr_children, reached_callables, visit};
use ldh_tables::{Scalar, Value};

use std::cell::RefCell;
use std::collections::HashMap;

/// The reason each refused walk gives, by the `for`'s origin.
pub(crate) type Refusals = HashMap<Origin, &'static str>;

/// What the walked place is, for deciding whether it can change.
#[derive(Clone, Copy, PartialEq)]
enum Root {
    /// A table, a top-level `let` or a local `let`: nothing writes it.
    Stable,
    /// A local `var`: only this body writes it.
    Local(LocalSlot),
    /// A parameter, which may be an `inout` place of the caller's.
    Param,
    /// A top-level `var`.
    Global(ast::GlobalId),
    /// A field of a scene or an actor, which another trail may write.
    Field,
}

impl Root {
    /// Whether another trail can write it while this one waits.
    fn shared(self) -> bool {
        matches!(self, Root::Param | Root::Global(_) | Root::Field)
    }
}

/// The program with every `for` over an array or a table that can be
/// rewritten rewritten, and the reasons for the rest; None when it has no
/// such `for` (and so is lowered as it stands).
pub(crate) fn rewrite(p: &Program) -> Option<(Program, Refusals)> {
    if !has_walk(p) {
        return None;
    }
    let mut out = p.clone();
    let refused = RefCell::new(Refusals::new());
    let owner = Cx {
        p,
        refused: &refused,
        params: &[],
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
    for (c, original) in out.callables.iter_mut().zip(&p.callables) {
        let cx = Cx {
            params: &original.params,
            callable: true,
            ..owner
        };
        cx.body(&mut c.body);
    }
    Some((out, refused.into_inner()))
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
    refused: &'a RefCell<Refusals>,
    /// The enclosing callable's parameters, none in a script or handler.
    params: &'a [ast::Param],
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

    /// What walk `elements` (the array, its length and its element's type)
    /// over `body` needs to be rewritten, else why not.
    fn plan(
        &self,
        locals: &[Local],
        source: &ForSource,
        body: &ast::Block,
    ) -> Result<(Expr, u32, Type), &'static str> {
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
        self.check(locals, &src, body)?;
        Ok((src, len, elem))
    }

    /// The statement `s` stands for: itself, or its range walk; None for
    /// a walk over no elements.
    fn stmt(&self, locals: &mut Vec<Local>, s: Stmt) -> Option<Stmt> {
        let StmtKind::For { source, body } = &s.kind else {
            return Some(s);
        };
        if !is_walk(&s) {
            return Some(s);
        }
        let (src, len, elem) = match self.plan(locals, source, body) {
            Ok(plan) => plan,
            Err(why) => {
                self.refused.borrow_mut().insert(s.origin, why);
                return Some(s);
            }
        };
        let Stmt {
            origin,
            kind: StmtKind::For { source, body },
        } = s
        else {
            return None;
        };
        let (index, item) = match source {
            ForSource::Elements { index, item, .. } => (index, item),
            ForSource::Table { row, item, .. } => (row, item),
            _ => return None,
        };
        if len == 0 {
            return None;
        }
        let width = Scalar::U8;
        let hidden = |why| Origin::hidden(origin.file, origin.span, why);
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
        Some(Stmt {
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
        })
    }

    /// Whether the walk of `src` over `body` reads what the interpreter's
    /// snapshot holds, else its refusal.
    fn check(&self, locals: &[Local], src: &Expr, body: &ast::Block) -> Result<(), &'static str> {
        let root = self.root(locals, src)?;
        if root == Root::Stable {
            return Ok(());
        }
        let waits = crate::waits::body_waits(self.p, body) != Some(ldh_check::Waits::Never);
        if waits && root.shared() {
            return Err("a `for` over a `var` array whose body waits");
        }
        let walked = Walked {
            p: self.p,
            root,
            ty: &src.ty,
        };
        let mut written = false;
        let mut scan = |s: &Stmt| written |= walked.writes(s);
        visit(body, &mut scan);
        for id in reached_callables(self.p, body) {
            visit(&self.p.callables[id.index()].body.block, &mut scan);
        }
        if written {
            return Err("a `for` over an array its body can write");
        }
        Ok(())
    }

    /// What `e`, the walked array, names.
    fn root(&self, locals: &[Local], e: &Expr) -> Result<Root, &'static str> {
        let local = |s: &LocalSlot| {
            if !self.callable {
                return Err("a `for` over a local array in a script");
            }
            Ok(
                if locals.get(s.index()).map(|l| l.mutability) == Some(Mutability::Let) {
                    Root::Stable
                } else {
                    Root::Local(*s)
                },
            )
        };
        match &e.kind {
            ExprKind::Name(Name::Table(_)) => Ok(Root::Stable),
            ExprKind::Name(Name::Global(g)) => {
                Ok(if self.p.globals[g.index()].mutability == Mutability::Let {
                    Root::Stable
                } else {
                    Root::Global(*g)
                })
            }
            ExprKind::Name(Name::Local(s)) => local(s),
            // A by-value parameter is the callee's own copy.
            ExprKind::Name(Name::Param(i)) => Ok(match self.params.get(i.index()) {
                Some(p) if p.pass == ast::Pass::Value => Root::Stable,
                _ => Root::Param,
            }),
            ExprKind::Name(
                Name::OwnerField(_) | Name::SceneField(..) | Name::SelfActor | Name::Single(_),
            ) => Ok(Root::Field),
            ExprKind::Field { base, .. } => match base.ty {
                // A field of the actor a reference names.
                Type::Kind(_) | Type::Protocol(_) | Type::Optional(_) => Ok(Root::Field),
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
                if !stable {
                    return Err("a `for` over an element of an array at a computed index");
                }
                self.root(locals, base)
            }
            _ => Err("a `for` over an array computed by an expression"),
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

/// The array a walk reads in place, for finding what writes it.
struct Walked<'a> {
    p: &'a Program,
    root: Root,
    /// Its type, which a write through another name must pass through.
    ty: &'a Type,
}

impl Walked<'_> {
    /// Whether statement `s` can write the array: an assignment to it, an
    /// `&` argument that reaches it, or a `restore`.
    fn writes(&self, s: &Stmt) -> bool {
        match &s.kind {
            StmtKind::Assign { place, .. } if self.reaches(place) => return true,
            StmtKind::Call(c) if self.call(c) => return true,
            StmtKind::Call(Call {
                callee: Callee::Builtin(Builtin::Restore),
                ..
            }) => return true,
            StmtKind::Await(ast::Wait::Task(c)) if self.call(c) => return true,
            _ => {}
        }
        ldh_ir::reach::stmt_roots(s)
            .into_iter()
            .any(|e| self.expr(e))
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
    /// by name, or, through what another name may alias (an `inout`
    /// parameter, a field reached through a reference), any place whose
    /// path holds a value of the array's type.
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
