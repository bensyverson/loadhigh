//! A range `for` whose body only copies consecutive elements of a constant
//! array into consecutive elements of a `var`'s or a frame's array, as one
//! block copy (patterns.md Errata 466). Element by element, a banked game
//! read each through `FarRead`, switching the table's bank in and out
//! again every time, beside the loop's own indexing.
//!
//! The shape: bounds that fold to two or more passes, and a body of one
//! `dst[a + i] = SRC[b + i]`, `a` and `b` sums the loop cannot change
//! (`i` and each cast of it only widened; `for (i, x) in SRC { dst[i] = x }`
//! is the same loop once for_arrays.rs rewrites it). Any other loop is
//! lowered as it stands. The source is a constant, so the copy can never
//! read a byte it wrote. The ROM checks no index, which the interpreter
//! does: a program it stops partway through is one whose copy nothing
//! compares.

use std::collections::{HashMap, HashSet};

use ldh_ir::ast::{
    self, BinaryOp, Cast, Conversion, Expr, ExprKind, Mutability, Name, Origin, PlaceBase,
    PlaceSeg, StmtKind,
};
use ldh_ir::lir::{Arith, Op, Operand};
use ldh_tables::{BinOp, Scalar};

use crate::LowerError;
use crate::code::Lower;
use crate::composite::array_of;
use crate::values::imm;

/// The names the loop's body binds: the counter and each other name for
/// it, and each name for an element.
struct Names<'e> {
    counters: HashSet<u32>,
    items: HashMap<u32, &'e Expr>,
}

/// An index as the counter plus `fixed` plus the sum of `terms`.
struct Index<'e> {
    fixed: u32,
    terms: Vec<&'e Expr>,
}

/// An unsigned integer's width in bytes.
fn unsigned(t: &ast::Type) -> Option<u8> {
    crate::expr::scalar(t)
        .filter(|s| !s.signed() && !s.fixed() && *s != Scalar::Bool)
        .map(|s| s.bytes() as u8)
}

/// `e` below every conversion that keeps an unsigned value.
fn widened(mut e: &Expr) -> &Expr {
    while let ExprKind::Convert { conversion, value } = &e.kind {
        let keeps = matches!(
            conversion,
            Conversion::Widen
                | Conversion::IndexInt
                | Conversion::Cast {
                    cast: Cast::Number | Cast::TagInt,
                    ..
                }
        );
        match (unsigned(&value.ty), unsigned(&e.ty)) {
            (Some(from), Some(to)) if keeps && to >= from => e = value,
            _ => break,
        }
    }
    e
}

impl Names<'_> {
    fn is_counter(&self, e: &Expr) -> bool {
        matches!(widened(e).kind, ExprKind::Name(Name::Local(s)) if self.counters.contains(&s.0))
    }
}

impl Lower<'_> {
    /// Whether `e` reads the same on every pass of a loop that writes only
    /// an array's elements: constants, scalars and records' fields the code
    /// names where they lie, and arithmetic on them.
    fn unchanging(&self, e: &Expr, names: &Names<'_>) -> bool {
        match &e.kind {
            ExprKind::Const(_) => true,
            ExprKind::Name(Name::Local(s)) => {
                !names.counters.contains(&s.0) && !names.items.contains_key(&s.0)
            }
            // A parameter by address may name a byte the loop writes.
            ExprKind::Name(Name::Param(i)) => self.own_frame(&e.origin).is_ok_and(|f| {
                matches!(
                    f.params.get(i.index()),
                    Some(crate::frames::Param::Value(_))
                )
            }),
            ExprKind::Name(Name::Global(_) | Name::OwnerField(_) | Name::SceneField(..)) => true,
            ExprKind::Field { base, .. } => {
                matches!(base.ty, ast::Type::Record(_)) && self.unchanging(base, names)
            }
            ExprKind::Convert { value, .. } => self.unchanging(value, names),
            ExprKind::Binary {
                op:
                    BinaryOp::Arith(_)
                    | BinaryOp::Wrap(_)
                    | BinaryOp::Sat(_)
                    | BinaryOp::Shl
                    | BinaryOp::Shr,
                lhs,
                rhs,
                ..
            } => self.unchanging(lhs, names) && self.unchanging(rhs, names),
            _ => false,
        }
    }

    /// `e` as an [`Index`]: the counter, or a sum of it and values that do
    /// not change, all unsigned.
    fn affine<'e>(&self, e: &'e Expr, names: &Names<'_>) -> Option<Index<'e>> {
        if names.is_counter(e) {
            return Some(Index {
                fixed: 0,
                terms: Vec::new(),
            });
        }
        let ExprKind::Binary {
            op: BinaryOp::Arith(BinOp::Add),
            lhs,
            rhs,
            ..
        } = &widened(e).kind
        else {
            return None;
        };
        let (mut index, term) = match self.affine(lhs, names) {
            Some(index) => (index, rhs),
            None => (self.affine(rhs, names)?, lhs),
        };
        unsigned(&term.ty)?;
        if !self.unchanging(term, names) {
            return None;
        }
        match crate::fold::fold(self.m.p, term) {
            Some(v) => index.fixed = index.fixed.checked_add(u32::try_from(v.raw()).ok()?)?,
            None => index.terms.push(term),
        }
        Some(index)
    }

    /// `first + index's sum` as a `u16`: a constant, or computed.
    fn offset(&mut self, first: u32, index: &Index<'_>, o: &Origin) -> Result<Operand, LowerError> {
        let k = u16::try_from(first + index.fixed)
            .map_err(|_| LowerError::Internal("a block copy past its array".into()))?;
        let constant = imm(i64::from(k), Scalar::U16);
        if index.terms.is_empty() {
            return Ok(constant);
        }
        let sum = self.temp_of(Scalar::U16, o)?;
        let (dst, src) = (sum.clone(), constant);
        self.op(o, Op::Copy { dst, src });
        for term in &index.terms {
            let mut v = self.expr(term)?;
            if v.ty() != Scalar::U16 {
                let wide = self.temp_of(Scalar::U16, o)?;
                let (dst, src) = (wide.clone(), v);
                self.op(o, Op::Cast { dst, src });
                v = wide;
            }
            self.op(
                o,
                Op::Bin {
                    op: Arith::Add,
                    dst: sum.clone(),
                    a: sum.clone(),
                    b: v,
                },
            );
        }
        Ok(sum)
    }

    /// The range `for` over `from..to` with `body` as one block copy, where
    /// it is that shape; false, having done nothing, otherwise.
    pub(crate) fn block_copy(
        &mut self,
        o: &Origin,
        binder: &ast::Binder,
        (from, to): (&Expr, &Expr),
        inclusive: bool,
        body: &ast::Block,
    ) -> Result<bool, LowerError> {
        let bound =
            |e: &Expr| crate::fold::fold(self.m.p, e).and_then(|v| u32::try_from(v.raw()).ok());
        let (Some(start), Some(end), Some(_)) = (bound(from), bound(to), unsigned(&from.ty)) else {
            return Ok(false);
        };
        let count = (end + u32::from(inclusive)).saturating_sub(start);
        let Some((last, lets)) = body.split_last() else {
            return Ok(false);
        };
        let mut names = Names {
            counters: HashSet::from([binder.slot.0]),
            items: HashMap::new(),
        };
        for s in lets {
            let StmtKind::Let { binder, value } = &s.kind else {
                return Ok(false);
            };
            if names.is_counter(value) {
                names.counters.insert(binder.slot.0);
            } else if matches!(value.kind, ExprKind::Index { .. }) {
                names.items.insert(binder.slot.0, value);
            } else {
                return Ok(false);
            }
        }
        let StmtKind::Assign { place, value } = &last.kind else {
            return Ok(false);
        };
        // An element bound and not stored is a read the loop makes, whose
        // index may call or draw, so the one bound must be the one stored.
        let value = match &value.kind {
            ExprKind::Name(Name::Local(s)) => match names.items.get(&s.0) {
                Some(read) if names.items.len() == 1 => read,
                _ => return Ok(false),
            },
            _ if names.items.is_empty() => value,
            _ => return Ok(false),
        };
        // The source: a constant array of scalars.
        let ExprKind::Index {
            base,
            index: src_index,
        } = &value.kind
        else {
            return Ok(false);
        };
        let ExprKind::Name(Name::Global(source)) = base.kind else {
            return Ok(false);
        };
        let constant = self.m.p.globals[source.index()].mutability != Mutability::Var;
        let Some((element, source_len)) = array_of(&base.ty).filter(|_| constant) else {
            return Ok(false);
        };
        // The destination: a `var` array, or a frame's own.
        let (PlaceBase::Name(name), [PlaceSeg::Index { base_ty, index }]) =
            (&place.base, place.segs.as_slice())
        else {
            return Ok(false);
        };
        let held = match name {
            Name::Global(g) => self.statics.vars.contains_key(&g.0),
            Name::Local(_) => self.framed(),
            _ => false,
        };
        let Some((_, len)) = array_of(base_ty).filter(|(t, _)| held && *t == element) else {
            return Ok(false);
        };
        let (Some(dst), Some(src)) = (self.affine(index, &names), self.affine(src_index, &names))
        else {
            return Ok(false);
        };
        // Two passes or more, within both arrays whatever the sums add.
        let inside = |i: &Index<'_>, len: u32| {
            u64::from(start) + u64::from(i.fixed) + u64::from(count) <= u64::from(len)
        };
        let width = element.bytes() as u16;
        let Some(bytes) = u16::try_from(count)
            .ok()
            .filter(|&n| n >= 2 && inside(&dst, len) && inside(&src, source_len))
            .and_then(|n| n.checked_mul(width))
        else {
            return Ok(false);
        };
        let Some(&Operand::Abs { address, .. }) = self.name_parts(name, base_ty, o)?.first() else {
            return Ok(false);
        };
        let mark = self.next_temp;
        let at = self.offset(start, &dst, o)?;
        let to = match at {
            Operand::Imm { value, .. } => {
                let past = i64::from(address) + value * i64::from(width);
                imm(past, Scalar::U16)
            }
            at => {
                let scaled = self.scaled(at, width, o)?;
                let to = self.temp_of(Scalar::U16, o)?;
                self.op(
                    o,
                    Op::Bin {
                        op: Arith::Add,
                        dst: to.clone(),
                        a: imm(i64::from(address), Scalar::U16),
                        b: scaled,
                    },
                );
                to
            }
        };
        let from = match self.offset(start, &src, o)? {
            Operand::Imm { value, ty } => imm(value * i64::from(width), ty),
            at => self.scaled(at, width, o)?,
        };
        // The source's global until program.rs numbers the tables
        // (arrays.rs ▸ number_tables).
        self.op(
            o,
            Op::CopyTable {
                table: source.index(),
                from,
                to,
                bytes,
            },
        );
        self.next_temp = mark;
        Ok(true)
    }
}
