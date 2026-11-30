//! A whole array as an argument (03 ▸ Parameters; patterns.md Errata 46,
//! 133): passed read-only, to a `fn` or `proc` without copying, as a
//! record is (K2): the parameter's `rarg` holds the array's address, a
//! `var`'s or a field's, or a constant's bytes kept in ROM (`AddrData`);
//! an argument that is no one place (a literal with a computed element, a
//! `fn`'s value) is copied into the frame's scratch slot and passed by it,
//! and a task's argument always is, since a task takes a copy (calls.rs ▸
//! store_args). In the callee an element at a constant index is the leaf
//! through the pointer; at a computed one, the frame's `cursor` is set to
//! the pointer plus the index times the element's width, and the element
//! read through it.

use ldh_ir::ast::{self, ExprKind, Name, Origin};
use ldh_ir::lir::{Arith, ArrayAt, Op, Operand};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;
use crate::frames::Param;

/// Where a computed index into an array the code names finds it.
pub(crate) enum Indexed {
    /// A `var`'s or a frame local's place, or a constant's table.
    At(ArrayAt),
    /// A parameter's: through the pointer at `ptr`, the element's address
    /// set into `cursor`.
    Through { ptr: u16, cursor: u16 },
}

impl Lower<'_> {
    /// The leaves of `e`, an array-typed argument: a named array's (a
    /// constant's as constants), a field's or a nested array's element's, a
    /// literal's elements, or a `fn`'s value.
    pub(crate) fn array_arg_parts(&mut self, e: &ast::Expr) -> Result<Vec<Operand>, LowerError> {
        let o = &e.origin;
        match &e.kind {
            ExprKind::Name(n) => self.name_parts(n, &e.ty, o),
            ExprKind::Field { .. } | ExprKind::Index { .. } => self.parts(e),
            ExprKind::Array(items) => items.iter().map(|i| self.expr(i)).collect(),
            ExprKind::ArrayRule { .. } => self.rule_parts(e),
            ExprKind::If { .. } => self.parts(e),
            ExprKind::Default(d) => {
                let d = crate::composite::default_of(self.m.p, d)
                    .ok_or_else(|| self.unsupported("this left-out argument", o))?;
                self.array_arg_parts(d)
            }
            ExprKind::Call(c) if crate::calls::user_call(e).is_some() => self.call_parts(o, c),
            _ => {
                let what = format!("{} as an array argument", crate::naming::expr_kind(&e.kind));
                Err(self.unsupported(&what, o))
            }
        }
    }

    /// Where a computed index into the array `base` names reads, when
    /// `base` is a parameter or a local of the frame the code runs in.
    pub(crate) fn framed_array(
        &self,
        base: &ast::Expr,
        o: &Origin,
    ) -> Result<Option<Indexed>, LowerError> {
        let ExprKind::Name(n) = &base.kind else {
            return Ok(None);
        };
        if !self.in_frame(n) {
            return Ok(None);
        }
        match n {
            Name::Param(i) => match &self.own_frame(o)?.params[i.index()] {
                Param::Ptr {
                    at,
                    cursor: Some(cursor),
                    ..
                } => Ok(Some(Indexed::Through {
                    ptr: *at,
                    cursor: *cursor,
                })),
                _ => Err(self.unsupported("an index into this parameter", o)),
            },
            Name::Local(slot) => match self.frame_local(*slot, o)?.first() {
                Some(Operand::Abs { address, .. }) => Ok(Some(Indexed::At(ArrayAt::Ram(*address)))),
                _ => Err(self.unsupported("an index into this local", o)),
            },
            _ => Ok(None),
        }
    }

    /// `dst = element index of the array through the pointer at `ptr``:
    /// `cursor` = the pointer + index × the element's width, then the
    /// element read through `cursor`.
    pub(crate) fn load_through(
        &mut self,
        o: &Origin,
        (ptr, cursor): (u16, u16),
        index: Operand,
        dst: Operand,
    ) -> Result<(), LowerError> {
        let ty = dst.ty();
        let w = ty.bytes() as u16;
        let t = self.temp_of(Scalar::U16, o)?;
        self.op(
            o,
            Op::Cast {
                dst: t.clone(),
                src: index,
            },
        );
        match w {
            1 => {}
            2 | 4 => self.op(
                o,
                Op::Shift {
                    dst: t.clone(),
                    left: true,
                    n: w.trailing_zeros() as u8,
                },
            ),
            // A `px`'s three bytes: index + index × 2.
            3 => {
                let twice = self.temp_of(Scalar::U16, o)?;
                self.op(
                    o,
                    Op::Bin {
                        op: Arith::Add,
                        dst: twice.clone(),
                        a: t.clone(),
                        b: t.clone(),
                    },
                );
                self.op(
                    o,
                    Op::Bin {
                        op: Arith::Add,
                        dst: t.clone(),
                        a: t.clone(),
                        b: twice,
                    },
                );
            }
            _ => {
                let what = format!("an index into an array of `{}`s", ty.name());
                return Err(self.unsupported(&what, o));
            }
        }
        let at = |address| Operand::Abs {
            address,
            ty: Scalar::U16,
        };
        self.op(
            o,
            Op::Bin {
                op: Arith::Add,
                dst: at(cursor),
                a: at(ptr),
                b: t,
            },
        );
        self.op(
            o,
            Op::Copy {
                dst,
                src: Operand::Ind {
                    ptr: cursor,
                    offset: 0,
                    ty,
                },
            },
        );
        Ok(())
    }
}
