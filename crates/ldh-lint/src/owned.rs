//! What the handler lints share: an owner's fields by index, whether an
//! expression reads one, and the waits a body holds.

use ldh_ir::ast::{
    Block, Expr, ExprKind, FieldDecl, FieldIx, KillTarget, Name, Origin, Place, PlaceBase, Stmt,
    StmtKind,
};

use crate::Ctx;
use crate::units::Owner;
use crate::walk::{self, Visit};

/// The declaration of `owner`'s field `f`: an actor's or a scene's.
pub fn field<'a>(cx: &Ctx<'a>, owner: Owner, f: FieldIx) -> Option<&'a FieldDecl> {
    match owner {
        Owner::Kind(k) => cx
            .typed
            .kinds
            .get(k.0 as usize)?
            .fields
            .get(f.0 as usize)
            .map(|kf| &kf.decl),
        Owner::Scene(s) => cx.typed.scenes.get(s.0 as usize)?.fields.get(f.0 as usize),
        Owner::Callable(_) | Owner::Test => None,
    }
}

/// The owner field a place writes as a whole or in part (`hp`, `pos.x`).
pub fn written_field(p: &Place) -> Option<FieldIx> {
    match p.base {
        PlaceBase::Name(Name::OwnerField(f)) => Some(f),
        _ => None,
    }
}

/// An assignment to an owner field, whole or in part: the field, the
/// place and the value (a compound `hp -= 1` is `hp = hp - 1` here).
pub fn field_assign(s: &Stmt) -> Option<(FieldIx, &Place, &Expr)> {
    match &s.kind {
        StmtKind::Assign { place, value } => Some((written_field(place)?, place, value)),
        _ => None,
    }
}

/// `e` under any conversions.
pub fn bare(e: &Expr) -> &Expr {
    match &e.kind {
        ExprKind::Convert { value, .. } => bare(value),
        _ => e,
    }
}

/// Whether `e` counts the field `f` down: `f - n` or `f -| n`.
pub fn counts_down(e: &Expr, f: FieldIx) -> bool {
    use ldh_ir::ast::BinaryOp;
    use ldh_tables::{BinOp, SatOp};
    match &bare(e).kind {
        ExprKind::Binary {
            op: BinaryOp::Arith(BinOp::Sub) | BinaryOp::Sat(SatOp::Sub),
            lhs,
            ..
        } => matches!(bare(lhs).kind, ExprKind::Name(Name::OwnerField(g)) if g == f),
        _ => false,
    }
}

struct Reads {
    field: FieldIx,
    found: bool,
}

impl<'a> Visit<'a> for Reads {
    fn expr(&mut self, e: &'a Expr) {
        self.found |= matches!(e.kind, ExprKind::Name(Name::OwnerField(f)) if f == self.field);
    }
}

#[derive(Default)]
struct AllReads {
    found: Vec<FieldIx>,
}

impl<'a> Visit<'a> for AllReads {
    fn expr(&mut self, e: &'a Expr) {
        if let ExprKind::Name(Name::OwnerField(f)) = e.kind {
            self.found.push(f);
        }
    }
}

/// The owner fields `e` reads, in one walk.
pub fn fields_read(e: &Expr) -> Vec<FieldIx> {
    let mut r = AllReads::default();
    walk::expr(e, &mut r);
    r.found
}

/// Whether `e` reads the owner's field `f` anywhere in it.
pub fn reads_field(e: &Expr, f: FieldIx) -> bool {
    let mut r = Reads {
        field: f,
        found: false,
    };
    walk::expr(e, &mut r);
    r.found
}

/// A wait in a body: a `wait` statement, or an `await` statement or
/// expression.
#[derive(Clone, Copy)]
pub struct Waited {
    pub origin: Origin,
    /// Whether it is an `await`, not a `wait`.
    pub awaits: bool,
}

impl Waited {
    /// The wait as written, on its first line: `wait 30`, `await hop()`.
    pub fn text<'a>(&self, cx: &Ctx<'a>) -> &'a str {
        cx.text(self.origin).lines().next().unwrap_or("").trim()
    }
}

/// The wait that `s` is itself, if it is one; an `await` inside an
/// expression is found by [`first_wait`]'s walk.
pub fn wait_of(s: &Stmt) -> Option<Waited> {
    match s.kind {
        StmtKind::Wait(_) => Some(Waited {
            origin: s.origin,
            awaits: false,
        }),
        StmtKind::Await(_) => Some(Waited {
            origin: s.origin,
            awaits: true,
        }),
        _ => None,
    }
}

#[derive(Default)]
struct FirstWait {
    found: Option<Waited>,
}

impl<'a> Visit<'a> for FirstWait {
    fn enter(&mut self, s: &'a Stmt) {
        if self.found.is_none() {
            self.found = wait_of(s);
        }
    }

    fn expr(&mut self, e: &'a Expr) {
        if self.found.is_none() && matches!(e.kind, ExprKind::Await(_)) {
            self.found = Some(Waited {
                origin: e.origin,
                awaits: true,
            });
        }
    }
}

/// The first wait in `b` at any depth, in source order.
pub fn first_wait(b: &Block) -> Option<Waited> {
    let mut v = FirstWait::default();
    walk::block(b, &mut v);
    v.found
}

/// The first wait in `s` at any depth.
pub fn first_wait_in(s: &Stmt) -> Option<Waited> {
    let mut v = FirstWait::default();
    walk::stmt(s, &mut v);
    v.found
}

/// Whether `b` ends by leaving the code after it: `return`, `break`,
/// `continue`, `goto` or `kill self`.
pub fn leaves(b: &Block) -> bool {
    matches!(
        b.last().map(|s| &s.kind),
        Some(
            StmtKind::Return(_)
                | StmtKind::Break
                | StmtKind::Continue
                | StmtKind::Goto { .. }
                | StmtKind::Kill(KillTarget::SelfActor)
        )
    )
}

/// Whether `b` ends the handler's run or the slot: it leaves, or kills
/// self anywhere at its top level.
pub fn leaves_or_kills(b: &Block) -> bool {
    leaves(b)
        || b.iter()
            .any(|s| matches!(s.kind, StmtKind::Kill(KillTarget::SelfActor)))
}
