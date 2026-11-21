//! L-SPAWN-ORDER-DEPENDENCE (08 ▸ Lint catalog; 04 §3 ▸ phase 3 runs the
//! owners in kind order): two kinds that each read the other's `pos` in
//! their `every frame` handlers, and each move, see one the other's new
//! position and the other its old one, by kind order alone.
//!
//! Reach: each pair of actor kinds in the program's own files whose
//! `every frame` handlers (their trigger, guard and body, and every
//! callable they call, through any chain of calls) read the other's
//! `pos` (through a reference of its kind, `K.pos` of a single kind, or
//! `r?.pos`), where each kind writes its own `pos` in some body of its
//! own (assigned, passed `&pos`, or written through a parameter of a
//! callee the body passes `self` to, `control(self)`) in a body that is
//! not an `on hit` handler. Once per pair, at the first-declared
//! kind's first read of the other's `pos`, naming the two in declaration
//! order. A script's loop, an `on hit` handler's reads (phase 4: its
//! moves do not count either), a read through a protocol, and a write a
//! callee makes through a parameter it was not passed `self` for are not
//! judged. Each body and callable is read once; a callable's reads are
//! memoized over the call graph, which D-RECURSION keeps acyclic.

use std::collections::{BTreeSet, HashMap};

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    Arg, Call, CallableId, Callee, Expr, ExprKind, KindId, Name, Place, PlaceBase, RootField,
    StmtKind, Trigger, Type,
};

use crate::Ctx;
use crate::owned;
use crate::units::Owner;
use crate::walk::{self, Visit};

/// A body's direct reads of another kind's `pos`, its callees, and its
/// writes of its own `pos`.
struct Facts<'a, 'c> {
    pos: &'c [Option<u32>],
    own_pos: Option<u32>,
    /// Per callable, the parameters whose `pos` it writes.
    moves_param: &'c [Vec<u32>],
    reads: Vec<(KindId, &'a Expr)>,
    callees: Vec<CallableId>,
    moves: bool,
}

impl<'a, 'c> Facts<'a, 'c> {
    fn new(pos: &'c [Option<u32>], own_pos: Option<u32>, moves_param: &'c [Vec<u32>]) -> Self {
        Facts {
            pos,
            own_pos,
            moves_param,
            reads: Vec::new(),
            callees: Vec::new(),
            moves: false,
        }
    }

    fn call(&mut self, c: &Call) {
        if let Callee::Fn(t) | Callee::Proc(t) | Callee::Task(t) = c.callee {
            self.callees.push(t);
            // `control(self)` where `control` writes that parameter's `pos`
            // moves the kind through its own reference.
            for &i in &self.moves_param[t.0 as usize] {
                if let Some(Arg::Value(e)) = c.args.get(i as usize)
                    && matches!(owned::bare(e).kind, ExprKind::Name(Name::SelfActor))
                {
                    self.moves = true;
                }
            }
        }
    }
}

/// The parameters whose `pos` a body writes (`h.pos.y -= 1`).
struct ParamPos<'c> {
    pos: &'c [Option<u32>],
    found: Vec<u32>,
}

impl<'a> Visit<'a> for ParamPos<'_> {
    fn write(&mut self, p: &'a Place) {
        if let PlaceBase::ActorField { actor, field } = &p.base
            && let ExprKind::Name(Name::Param(i)) = owned::bare(actor).kind
            && let Type::Kind(k) = &actor.ty
            && self.pos.get(k.0 as usize).copied().flatten() == Some(field.0)
        {
            self.found.push(i.0);
        }
    }
}

impl<'a> Visit<'a> for Facts<'a, '_> {
    fn enter(&mut self, s: &'a ldh_ir::ast::Stmt) {
        match &s.kind {
            StmtKind::Call(c) | StmtKind::Await(ldh_ir::ast::Wait::Task(c)) => self.call(c),
            _ => {}
        }
    }

    fn expr(&mut self, e: &'a Expr) {
        match &e.kind {
            ExprKind::Field { base, field } | ExprKind::OptField { base, field } => {
                let ty = match &base.ty {
                    Type::Optional(t) => t.as_ref(),
                    t => t,
                };
                if let Type::Kind(k) = ty
                    && self.pos.get(k.0 as usize).copied().flatten() == Some(field.0)
                {
                    self.reads.push((*k, e));
                }
            }
            ExprKind::Call(c) => self.call(c),
            ExprKind::Await(w) => {
                if let ldh_ir::ast::Wait::Task(c) = w.as_ref() {
                    self.call(c);
                }
            }
            _ => {}
        }
    }

    fn write(&mut self, p: &'a Place) {
        if let PlaceBase::Name(Name::OwnerField(f)) = p.base {
            self.moves |= self.own_pos == Some(f.0);
        }
    }
}

/// The kinds whose `pos` each callable reads, through its callees too.
struct Closure {
    direct: Vec<(Vec<KindId>, Vec<CallableId>)>,
    memo: HashMap<u32, BTreeSet<KindId>>,
}

impl Closure {
    fn of(&mut self, f: CallableId) -> BTreeSet<KindId> {
        if let Some(s) = self.memo.get(&f.0) {
            return s.clone();
        }
        // Marked first, so a cycle (refused by the checker) ends here.
        self.memo.insert(f.0, BTreeSet::new());
        let (reads, callees) = self.direct[f.0 as usize].clone();
        let mut out: BTreeSet<KindId> = reads.into_iter().collect();
        for c in callees {
            out.extend(self.of(c));
        }
        self.memo.insert(f.0, out.clone());
        out
    }
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let t = cx.typed;
    let pos: Vec<Option<u32>> = t
        .kinds
        .iter()
        .map(|k| {
            k.fields
                .iter()
                .position(|f| f.root == Some(RootField::Pos))
                .map(|i| i as u32)
        })
        .collect();
    let moves_param: Vec<Vec<u32>> = t
        .callables
        .iter()
        .map(|c| {
            let mut v = ParamPos {
                pos: &pos,
                found: Vec::new(),
            };
            walk::block(&c.body.block, &mut v);
            v.found
        })
        .collect();
    let mut closure = Closure {
        direct: t
            .callables
            .iter()
            .map(|c| {
                let mut f = Facts::new(&pos, None, &moves_param);
                walk::block(&c.body.block, &mut f);
                (f.reads.into_iter().map(|(k, _)| k).collect(), f.callees)
            })
            .collect(),
        memo: HashMap::new(),
    };
    let n = t.kinds.len();
    let mut moves = vec![false; n];
    // Per kind: the kinds its `every frame` handlers read the pos of, with
    // the first direct read of each, if any.
    let mut reads: Vec<BTreeSet<KindId>> = vec![BTreeSet::new(); n];
    let mut first: Vec<HashMap<KindId, &Expr>> = vec![HashMap::new(); n];
    for u in walk::units(cx) {
        let Owner::Kind(k) = u.owner else { continue };
        let ki = k.0 as usize;
        let mut f = Facts::new(&pos, pos[ki], &moves_param);
        walk::unit(&u, &mut f);
        // An `on hit` body runs in phase 4, after every read.
        let hit = u
            .handler
            .is_some_and(|h| matches!(h.trigger, Trigger::Hit { .. }));
        moves[ki] |= f.moves && !hit;
        if !u
            .handler
            .is_some_and(|h| matches!(h.trigger, Trigger::EveryFrame))
        {
            continue;
        }
        for (j, e) in f.reads {
            reads[ki].insert(j);
            first[ki].entry(j).or_insert(e);
        }
        for c in f.callees {
            reads[ki].extend(closure.of(c));
        }
    }
    let at = |k: KindId| {
        let o = t.kinds[k.0 as usize].origin;
        (o.file.0, o.span.start)
    };
    let mut out = Vec::new();
    for a in 0..n {
        let ka = KindId(a as u32);
        if !moves[a] || !cx.own(t.kinds[a].origin) {
            continue;
        }
        for &kb in &reads[a] {
            let b = kb.0 as usize;
            if kb == ka || at(kb) < at(ka) || !moves[b] || !cx.own(t.kinds[b].origin) {
                continue;
            }
            if !reads[b].contains(&ka) {
                continue;
            }
            // At the first direct read, else at the kind.
            let origin = first[a]
                .get(&kb)
                .map(|e| e.origin)
                .filter(|o| cx.own(*o))
                .unwrap_or(t.kinds[a].origin);
            out.push(
                cx.diag(
                    Code::SpawnOrderDependence,
                    origin,
                    &[
                        ("a", &t.kinds[a].name),
                        ("b", &t.kinds[b].name),
                        ("phase", "every frame"),
                    ],
                )
                .with_item(format!("actor {}", t.kinds[a].name)),
            );
        }
    }
    out
}
