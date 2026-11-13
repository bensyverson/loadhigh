//! Places and assignments: the rows `x op= e` (pure `e`), `x op= e` and
//! `x = e` with an effectful `e`, and the write through a chain (part 12 ▸
//! The sugar table; rulings ▸ Fifty-fourth round 9, Fifty-fifth round 1).
//!
//! An index is evaluated once: in `x op= e`, and after the first `?.` of
//! a chain write, an index that is neither a name nor a literal goes into a
//! hidden local first; a name or literal index is copied, which cannot be
//! observed. An effectful right side runs first, into a hidden local.

use ldh_ir::ast::{Hidden, Origin, Span, Sugar};
use ldh_syntax::TokenKind;
use ldh_syntax::ast::{
    AssignStmt, BinOp, CallExpr, Element, Expr as SExpr, Name, Node, Place as SPlace, PlaceSeg,
};

use super::Desugarer;
use crate::core_lang::stmt::{Pattern, PatternKind, Stmt, StmtKind};
use crate::core_lang::tree::{Expr, ExprKind, Ident, Place, PlaceBase, Seg, Temp};
use crate::expr::MAX_EXPR_DEPTH;
use crate::symbols::Def;

/// An index of a place being rewritten.
pub(super) enum Ix<'a> {
    /// Evaluated once already, into a hidden local; the read's origin.
    Temp(Temp, Origin),
    /// As written: a name or literal (copied freely), or an index that is
    /// evaluated once anyway.
    Written(SExpr<'a>),
}

pub(super) enum PSeg<'a> {
    Field(Name<'a>),
    Opt(Name<'a>),
    Ix(Ix<'a>),
}

/// Whether `e` is a name or a literal, inside any parentheses.
fn trivial(e: SExpr<'_>) -> bool {
    match e {
        SExpr::Name(_) | SExpr::Literal(_) => true,
        SExpr::Paren(p) => p.inner().is_some_and(trivial),
        _ => false,
    }
}

/// Each segment's last byte: a field's name, an index's `]`.
pub(super) fn seg_ends(p: SPlace<'_>) -> Vec<usize> {
    let mut out = Vec::new();
    let mut after_dot = false;
    let mut seen_base = false;
    for el in p.0.elements() {
        if let Element::Token(t) = el {
            match t.kind {
                TokenKind::Dot | TokenKind::QuestionDot => after_dot = true,
                TokenKind::Ident if after_dot => {
                    out.push(t.end());
                    after_dot = false;
                }
                TokenKind::Ident => seen_base = true,
                TokenKind::RBrack if seen_base => out.push(t.end()),
                _ => {}
            }
        }
    }
    out
}

impl<'a> Desugarer<'a, '_> {
    /// A place as written.
    pub fn place(&mut self, p: SPlace<'a>) -> Place<'a> {
        let base = p
            .base()
            .map_or(PlaceBase::Missing, |b| PlaceBase::Name(Ident::of(b)));
        let segs = p
            .segments()
            .into_iter()
            .map(|s| match s {
                PlaceSeg::Field(n) => Seg::Field(Ident::of(n)),
                PlaceSeg::OptField(n) => Seg::OptField(Ident::of(n)),
                PlaceSeg::Index(e) => Seg::Index(self.expr(e)),
            })
            .collect();
        Place {
            base,
            segs,
            origin: self.at(p.0),
        }
    }

    /// Whether `e`, the whole of a right side, is an `await`, a spawn, a
    /// `proc` call, `rand` or a ring's `pop` (rulings ▸ Fifty-fifth round
    /// 1, Fifty-sixth round 1); `q.pop() ?? d` too, since its `pop` always
    /// runs.
    fn effectful(&self, e: SExpr<'a>) -> bool {
        match e {
            SExpr::Await(_) | SExpr::Spawn(_) => true,
            SExpr::Paren(p) => p.inner().is_some_and(|e| self.effectful(e)),
            SExpr::Call(c) => self.effectful_call(c),
            SExpr::Coalesce(c) => match c.lhs() {
                Some(SExpr::Call(l)) => self.ring_pop(l),
                _ => false,
            },
            _ => false,
        }
    }

    fn effectful_call(&self, c: CallExpr<'a>) -> bool {
        let def = match c.callee() {
            Some(SExpr::Name(n)) => match n.name() {
                Some(n) if self.builtin_rand(n) => return true,
                Some(n) => self.callee_def(n, None),
                None => None,
            },
            Some(SExpr::Field(f)) => match (f.base(), f.name()) {
                // A stream's `bag.rand` is `rand` on another stream (04 ▸
                // 6, `rand` streams).
                (Some(SExpr::Name(b)), Some(m))
                    if m.text == "rand" && b.name().is_some_and(|b| self.stream(b.text)) =>
                {
                    return true;
                }
                (Some(SExpr::Name(b)), Some(m)) => {
                    b.name().and_then(|b| self.callee_def(b, Some(m)))
                }
                _ => None,
            },
            _ => None,
        };
        def == Some(Def::Proc) || self.ring_pop(c)
    }

    /// Whether `n` names the built-in `rand`: no local, field or
    /// declaration of that name hides it.
    fn builtin_rand(&self, n: Name<'a>) -> bool {
        n.text == "rand" && !self.hidden_by_local("rand") && self.syms.def("rand").is_none()
    }

    /// Whether `n` names an `rng` stream: no local hides it.
    fn stream(&self, n: &str) -> bool {
        !self.hidden_by_local(n) && self.syms.def(n) == Some(Def::Rng)
    }

    /// Whether `c` is `e.pop()` on something other than a std module: a
    /// ring's, the only value with a `pop` method (03:40). The type is
    /// the elaborator's to check; a `pop` of anything else is its error.
    fn ring_pop(&self, c: CallExpr<'a>) -> bool {
        let Some(SExpr::Field(f)) = c.callee() else {
            return false;
        };
        if f.name().is_none_or(|m| m.text != "pop") {
            return false;
        }
        match f.base() {
            Some(SExpr::Name(b)) => b.name().is_some_and(|b| {
                self.hidden_by_local(b.text) || self.syms.def(b.text) != Some(Def::Module)
            }),
            Some(_) => true,
            None => false,
        }
    }

    /// What a callee names: bare `base`, or std member `base.member`.
    fn callee_def(&self, base: Name<'a>, member: Option<Name<'a>>) -> Option<Def> {
        if self.hidden_by_local(base.text) {
            return None;
        }
        let def = self.syms.def(base.text)?;
        match (def, member) {
            (Def::Module, Some(m)) => self.syms.std_member(base.text, m.text).map(|(_, d)| d),
            (Def::Imported, None) => {
                let (_, module) = *self.syms.imports.get(base.text)?.first()?;
                self.syms.std_member(module, base.text).map(|(_, d)| d)
            }
            (d, None) => Some(d),
            _ => None,
        }
    }

    /// An assignment, into one or more statements.
    pub fn assign(&mut self, a: AssignStmt<'a>, out: &mut Vec<Stmt<'a>>) {
        let origin = self.at(a.0);
        let Some(p) = a.place() else {
            let value = self.opt_expr(a.value(), a.0);
            out.push(Stmt {
                kind: StmtKind::Form {
                    node: a.0,
                    operands: vec![value],
                    blocks: Vec::new(),
                },
                origin,
            });
            return;
        };
        let op = a.op();
        let effectful = a.value().is_some_and(|v| self.effectful(v));
        let chained = p.is_chained();
        let indexed = p.segments().iter().any(|s| matches!(s, PlaceSeg::Index(_)));
        if !chained && op.is_none() && !(effectful && indexed) {
            let place = self.place(p);
            let value = self.opt_expr(a.value(), a.0);
            out.push(Stmt {
                kind: StmtKind::Assign { place, value },
                origin,
            });
            return;
        }
        let sugar = if chained {
            Sugar::ChainWrite
        } else if effectful {
            Sugar::EffectfulRight
        } else {
            Sugar::CompoundAssign
        };
        let rhs = match a.value() {
            Some(v) if effectful => {
                let o = self.hidden(v.syntax(), Hidden::Temporary).with_sugar(sugar);
                let t = self.hidden_let(v, o, out);
                Expr::new(ExprKind::Temp(t), o)
            }
            v => self.opt_expr(v, a.0),
        };
        let (base, segs) = self.rewritten_segs(p, sugar, op.is_some(), out);
        let write = Write {
            node: a.0,
            place: p,
            op,
            sugar,
        };
        if chained {
            let stmt = self.chain_write(&write, base, &segs, rhs);
            out.push(stmt);
        } else {
            let place_origin = self.at(p.0);
            let place = self.made_place(base, &segs, place_origin, None);
            let value = self.stored(&write, base, &segs, place_origin.span, rhs);
            out.push(Stmt {
                kind: StmtKind::Assign { place, value },
                origin: origin.with_sugar(sugar),
            });
        }
    }

    /// The base and segments of a place being rewritten, each index after
    /// the first `?.` (or every index, when `hoist_all`, for `x op= e`)
    /// that is neither a name nor a literal evaluated once into a hidden
    /// local, its `let` pushed to `out`.
    pub(super) fn rewritten_segs(
        &mut self,
        p: SPlace<'a>,
        sugar: Sugar,
        hoist_all: bool,
        out: &mut Vec<Stmt<'a>>,
    ) -> (PlaceBase<'a>, Vec<PSeg<'a>>) {
        let first_opt = p
            .segments()
            .iter()
            .position(|s| matches!(s, PlaceSeg::OptField(_)));
        let hoist_from = first_opt.unwrap_or(if hoist_all { 0 } else { usize::MAX });
        let mut segs = Vec::new();
        for (i, s) in p.segments().into_iter().enumerate() {
            segs.push(match s {
                PlaceSeg::Field(n) => PSeg::Field(n),
                PlaceSeg::OptField(n) => PSeg::Opt(n),
                PlaceSeg::Index(e) if i >= hoist_from && !trivial(e) => {
                    let o = self.hidden(e.syntax(), Hidden::Temporary).with_sugar(sugar);
                    let t = self.hidden_let(e, o, out);
                    PSeg::Ix(Ix::Temp(t, o))
                }
                PlaceSeg::Index(e) => PSeg::Ix(Ix::Written(e)),
            });
        }
        let base = p
            .base()
            .map_or(PlaceBase::Missing, |b| PlaceBase::Name(Ident::of(b)));
        (base, segs)
    }

    /// `let %t = e`, the statement pushed to `out`, `origin` on each node.
    fn hidden_let(&mut self, e: SExpr<'a>, origin: Origin, out: &mut Vec<Stmt<'a>>) -> Temp {
        let t = self.temp();
        let value = self.expr(e);
        out.push(Stmt {
            kind: StmtKind::Let {
                mutable: false,
                pattern: Pattern {
                    kind: PatternKind::Temp(t),
                    origin,
                },
                ty: None,
                value: Some(value),
            },
            origin,
        });
        t
    }

    /// The value a rewritten write stores: `place op rhs`, the place read
    /// as a copy (origin: a hidden copy of the place) and the operator a
    /// hidden compound operator, or `rhs` alone for `=`.
    pub(super) fn stored(
        &mut self,
        w: &Write<'a>,
        base: PlaceBase<'a>,
        segs: &[PSeg<'a>],
        place_span: Span,
        rhs: Expr<'a>,
    ) -> Expr<'a> {
        let Some(op) = w.op else {
            return rhs;
        };
        let whole = self
            .hidden(w.node, Hidden::CompoundOperator)
            .with_sugar(w.sugar);
        let copy = Origin {
            span: place_span,
            ..self.hidden(w.node, Hidden::Copy).with_sugar(w.sugar)
        };
        let read = self.place_read(base, segs, copy, true);
        Expr::new(ExprKind::Binary(op, Box::new(read), Box::new(rhs)), whole)
    }

    /// A place the rewrite made from `base` and `segs`, with `origin`; a
    /// written index is desugared again, under `copy` when it is a copy.
    pub(super) fn made_place(
        &mut self,
        base: PlaceBase<'a>,
        segs: &[PSeg<'a>],
        origin: Origin,
        copy: Option<Origin>,
    ) -> Place<'a> {
        let segs = segs
            .iter()
            .map(|s| match s {
                PSeg::Field(n) | PSeg::Opt(n) => Seg::Field(Ident::of(*n)),
                PSeg::Ix(ix) => Seg::Index(self.index(ix, copy)),
            })
            .collect();
        Place { base, segs, origin }
    }

    fn index(&mut self, ix: &Ix<'a>, copy: Option<Origin>) -> Expr<'a> {
        match ix {
            Ix::Temp(t, o) => Expr::new(ExprKind::Temp(*t), *o),
            Ix::Written(e) => {
                let mut e = self.expr(*e);
                if let Some(c) = copy {
                    relabel(&mut e, c);
                }
                e
            }
        }
    }

    /// `base` and `segs` read as a value, every node but a hidden local's
    /// read under `origin`; a written index too when `copy_ix`, since it is
    /// then a second node from its CST node.
    pub(super) fn place_read(
        &mut self,
        base: PlaceBase<'a>,
        segs: &[PSeg<'a>],
        origin: Origin,
        copy_ix: bool,
    ) -> Expr<'a> {
        // The read nests one node per segment, so its segments count
        // against the depth limit as a written read's would (review rv42
        // B2): past it the read is not desugared.
        if segs.len() >= MAX_EXPR_DEPTH.saturating_sub(self.depth) {
            return Expr::new(ExprKind::TooDeep, origin);
        }
        let mut acc = match base {
            PlaceBase::Name(n) => Expr::new(ExprKind::Name(n.text), origin),
            PlaceBase::Temp(t) => Expr::new(ExprKind::Temp(t), origin),
            PlaceBase::Missing => Expr::new(ExprKind::Missing, origin),
        };
        for s in segs {
            let kind = match s {
                PSeg::Field(n) | PSeg::Opt(n) => ExprKind::Field(Box::new(acc), Ident::of(*n)),
                PSeg::Ix(ix) => {
                    let i = self.index(ix, copy_ix.then_some(origin));
                    ExprKind::Index(Box::new(acc), Box::new(i))
                }
            };
            acc = Expr::new(kind, origin);
        }
        acc
    }
}

/// Gives a copied name or literal index, and a constant's negation, the
/// copy's origin: a second node from one CST node writes no side table.
/// The index keeps its own span, so it is not keyed as the copied place's
/// base name is (the resolver records a name by its origin): `xs[i] += 1`
/// read `xs` as `i` when both had the place's span.
fn relabel(e: &mut Expr<'_>, origin: Origin) {
    e.origin = Origin {
        span: e.origin.span,
        ..origin
    };
    if let ExprKind::Unary(_, x) = &mut e.kind {
        relabel(x, origin);
    }
}

/// An assignment being rewritten.
pub(super) struct Write<'a> {
    pub node: Node<'a>,
    pub place: SPlace<'a>,
    pub op: Option<BinOp>,
    pub sugar: Sugar,
}
