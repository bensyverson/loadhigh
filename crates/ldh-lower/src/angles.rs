//! The byte-angle built-ins (04 ▸ 6 ▸ Byte angles; leaf DBSJsf): `aim`,
//! `rotated` and `angle_of`, built from the LIR's own rows so that the ROM
//! reads the numbers the interpreter does, ldh-tables' `SIN` and `ATAN`
//! (ldh-interp builtins.rs ▸ `angle_builtin`). An angle is a `u8`, 256 to a
//! turn. `rotated` is two `SIN` reads and four `fx` products; `angle_of` is
//! `atan2_byte` (ldh-tables trig.rs): the octant's ratio `(small << 8) /
//! big` through one 24-bit divide, clipped to 255, then the quadrant folded
//! in; `aim` is `angle_of` of the whole-pixel offset, snapped to `dirs`
//! directions (a constant), and `speed` times the angle's cosine and sine.

use ldh_ir::ast::{self, Arg, Builtin, Callee, ExprKind, Origin};
use ldh_ir::lir::{Arith, ArrayAt, Compare, Cond, Op, Operand, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::arrays::{ATAN_TABLE, SIN_TABLE};
use crate::code::Lower;

fn imm(value: i64, ty: Scalar) -> Operand {
    Operand::Imm { value, ty }
}

/// Whether `c` is `aim` or `rotated`, which give a `vel2`.
pub(crate) fn is_vector_call(c: &ast::Call) -> bool {
    matches!(c.callee, Callee::Builtin(Builtin::Aim | Builtin::Rotated))
}

impl Lower<'_> {
    fn arg<'a>(&self, c: &'a ast::Call, i: usize, o: &Origin) -> Result<&'a ast::Expr, LowerError> {
        match c.args.get(i) {
            Some(Arg::Value(e)) => Ok(e),
            _ => Err(self.unsupported("this call of a byte-angle built-in", o)),
        }
    }

    fn bin(&mut self, o: &Origin, op: Arith, dst: &Operand, a: Operand, b: Operand) {
        let dst = dst.clone();
        self.op(o, Op::Bin { op, dst, a, b });
    }

    fn table_read(
        &mut self,
        o: &Origin,
        table: usize,
        index: Operand,
        ty: Scalar,
    ) -> Result<Operand, LowerError> {
        let dst = self.temp_of(ty, o)?;
        self.op(
            o,
            Op::LoadAt {
                dst: dst.clone(),
                array: ArrayAt::Rom(table),
                index,
            },
        );
        Ok(dst)
    }

    /// `SIN[angle]` and `SIN[angle + 64]` (`COS`), each an `fx` temporary.
    fn sin_cos(&mut self, o: &Origin, angle: &Operand) -> Result<(Operand, Operand), LowerError> {
        let sin = self.table_read(o, SIN_TABLE, angle.clone(), Scalar::Fx)?;
        let quarter = self.temp_of(Scalar::U8, o)?;
        self.bin(o, Arith::Add, &quarter, angle.clone(), imm(64, Scalar::U8));
        let cos = self.table_read(o, SIN_TABLE, quarter, Scalar::Fx)?;
        Ok((sin, cos))
    }

    /// `a * b` of two `fx`, floored, in a fresh temporary.
    fn fx_product(&mut self, o: &Origin, a: Operand, b: Operand) -> Result<Operand, LowerError> {
        let dst = self.temp_of(Scalar::Fx, o)?;
        self.bin(o, Arith::Mul, &dst, a, b);
        Ok(dst)
    }

    /// The leaves of `aim(...)` or `rotated(...)`, a `vel2`.
    pub(crate) fn angle_vector_parts(
        &mut self,
        c: &ast::Call,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        match c.callee {
            Callee::Builtin(Builtin::Rotated) => self.rotated_parts(c, o),
            _ => self.aim_parts(c, o),
        }
    }

    /// `rotated(v, by)`: x·COS − y·SIN, x·SIN + y·COS (04 ▸ 6).
    fn rotated_parts(&mut self, c: &ast::Call, o: &Origin) -> Result<Vec<Operand>, LowerError> {
        let v = self.parts(self.arg(c, 0, o)?)?;
        let by = self.expr(self.arg(c, 1, o)?)?;
        let [x, y] = <[Operand; 2]>::try_from(v).map_err(|_| {
            LowerError::Internal("a `rotated` of a vector without two leaves".into())
        })?;
        let (sin, cos) = self.sin_cos(o, &by)?;
        let xc = self.fx_product(o, x.clone(), cos.clone())?;
        let ys = self.fx_product(o, y.clone(), sin.clone())?;
        let xs = self.fx_product(o, x, sin)?;
        let yc = self.fx_product(o, y, cos)?;
        let rx = self.temp_of(Scalar::Fx, o)?;
        self.bin(o, Arith::Sub, &rx, xc, ys);
        let ry = self.temp_of(Scalar::Fx, o)?;
        self.bin(o, Arith::Add, &ry, xs, yc);
        Ok(vec![rx, ry])
    }

    /// `aim(from, to, speed, dirs)` (04 ▸ 6): the offset `to - from` in
    /// whole pixels (the `px` difference `as i16`), its angle snapped to
    /// `dirs` directions, and `speed` times the angle's cosine and sine.
    fn aim_parts(&mut self, c: &ast::Call, o: &Origin) -> Result<Vec<Operand>, LowerError> {
        let dirs = match self.arg(c, 3, o)?.kind {
            ExprKind::Const(v) if (1..=256).contains(&v.raw()) && v.raw().count_ones() == 1 => {
                v.raw() as u16
            }
            ExprKind::Const(_) => {
                return Err(
                    self.unsupported("an `aim` whose `dirs` is not a power of two to 256", o)
                );
            }
            _ => return Err(self.unsupported("an `aim` whose `dirs` is computed", o)),
        };
        let from = self.parts(self.arg(c, 0, o)?)?;
        let to = self.parts(self.arg(c, 1, o)?)?;
        let speed = self.expr(self.arg(c, 2, o)?)?;
        let (Ok([fx, fy]), Ok([tx, ty])) =
            (<[Operand; 2]>::try_from(from), <[Operand; 2]>::try_from(to))
        else {
            return Err(LowerError::Internal(
                "an `aim` of a point without two leaves".into(),
            ));
        };
        let dx = self.whole_offset(o, tx, fx)?;
        let dy = self.whole_offset(o, ty, fy)?;
        let mut angle = self.atan2(o, &dx, &dy)?;
        if dirs < 256 {
            // (angle + step / 2) & !(step - 1), in 16 bits so the sum does
            // not wrap before the mask.
            let step = 256 / i64::from(dirs);
            let wide = self.temp_of(Scalar::U16, o)?;
            self.op(
                o,
                Op::Cast {
                    dst: wide.clone(),
                    src: angle,
                },
            );
            self.bin(
                o,
                Arith::Add,
                &wide,
                wide.clone(),
                imm(step / 2, Scalar::U16),
            );
            self.bin(
                o,
                Arith::And,
                &wide,
                wide.clone(),
                imm(!(step - 1) & 0xFFFF, Scalar::U16),
            );
            angle = self.temp_of(Scalar::U8, o)?;
            self.op(
                o,
                Op::Cast {
                    dst: angle.clone(),
                    src: wide,
                },
            );
        }
        let speed = if speed.ty() == Scalar::Fx {
            speed
        } else {
            let fx = self.temp_of(Scalar::Fx, o)?;
            self.op(
                o,
                Op::Cast {
                    dst: fx.clone(),
                    src: speed,
                },
            );
            fx
        };
        let (sin, cos) = self.sin_cos(o, &angle)?;
        let vx = self.fx_product(o, cos, speed.clone())?;
        let vy = self.fx_product(o, sin, speed)?;
        Ok(vec![vx, vy])
    }

    /// `(to - from) as i16`: the whole pixels between two `px` (a 24-bit
    /// wrapping difference, then its floor).
    fn whole_offset(
        &mut self,
        o: &Origin,
        to: Operand,
        from: Operand,
    ) -> Result<Operand, LowerError> {
        let diff = self.temp_of(Scalar::Px, o)?;
        self.bin(o, Arith::Sub, &diff, to, from);
        let whole = self.temp_of(Scalar::I16, o)?;
        self.op(
            o,
            Op::Cast {
                dst: whole.clone(),
                src: diff,
            },
        );
        Ok(whole)
    }

    /// `dst = angle_of(v)`, `v` a `vel2` whose raw `fx` bytes are the two
    /// offsets, as ldh-tables' `atan2_byte` takes them.
    pub(crate) fn angle_of_into(
        &mut self,
        v: &ast::Expr,
        dst: Operand,
        o: &Origin,
    ) -> Result<(), LowerError> {
        let parts = self.parts(v)?;
        let [x, y] = <[Operand; 2]>::try_from(parts).map_err(|_| {
            LowerError::Internal("an `angle_of` of a vector without two leaves".into())
        })?;
        let mut raw = Vec::new();
        for p in [x, y] {
            // The same two bytes read as an `i16`, not shifted out of the
            // fraction.
            let t = self.temp_of(Scalar::Fx, o)?;
            self.op(
                o,
                Op::Copy {
                    dst: t.clone(),
                    src: p,
                },
            );
            let Operand::Tmp { index, .. } = t else {
                return Err(LowerError::Internal("a temporary that is not one".into()));
            };
            raw.push(Operand::Tmp {
                index,
                ty: Scalar::I16,
            });
        }
        let angle = self.atan2(o, &raw[0], &raw[1])?;
        self.op(o, Op::Copy { dst, src: angle });
        Ok(())
    }

    /// `atan2_byte(dx, dy)` (ldh-tables trig.rs): `dx` and `dy` are `i16`.
    fn atan2(&mut self, o: &Origin, dx: &Operand, dy: &Operand) -> Result<Operand, LowerError> {
        let angle = self.temp_of(Scalar::U8, o)?;
        let (ax, ay) = (self.magnitude(o, dx)?, self.magnitude(o, dy)?);
        let (zero, some, done) = (self.new_block(o), self.new_block(o), self.new_block(o));
        // Both offsets zero: angle 0.
        let y_check = self.new_block(o);
        self.branch_on(o, Compare::Eq, &ax, 0, y_check, some);
        self.enter(y_check);
        self.branch_on(o, Compare::Eq, &ay, 0, zero, some);
        self.enter(zero);
        self.op(
            o,
            Op::Copy {
                dst: angle.clone(),
                src: imm(0, Scalar::U8),
            },
        );
        self.finish(o, Term::Goto(done));
        self.enter(some);
        // The octant: y at most x measures from the x axis, else from the
        // y axis.
        let (flat, steep, folded) = (self.new_block(o), self.new_block(o), self.new_block(o));
        let cond = Cond::Compare {
            op: Compare::Le,
            a: ay.clone(),
            b: ax.clone(),
        };
        self.finish(
            o,
            Term::If {
                cond,
                then: flat,
                otherwise: steep,
            },
        );
        self.enter(flat);
        let r = self.ratio_angle(o, &ay, &ax)?;
        self.op(
            o,
            Op::Copy {
                dst: angle.clone(),
                src: r,
            },
        );
        self.finish(o, Term::Goto(folded));
        self.enter(steep);
        let r = self.ratio_angle(o, &ax, &ay)?;
        self.bin(o, Arith::Sub, &angle, imm(64, Scalar::U8), r);
        self.finish(o, Term::Goto(folded));
        self.enter(folded);
        // The quadrant: x below zero reflects (128 - a), y below zero
        // negates, both modulo a turn.
        self.fold_if_negative(o, dx, &angle, true)?;
        self.fold_if_negative(o, dy, &angle, false)?;
        self.finish(o, Term::Goto(done));
        self.enter(done);
        Ok(angle)
    }

    /// `if v < 0 { angle = 128 - angle }` (`reflect`) or `{ angle = -angle }`.
    fn fold_if_negative(
        &mut self,
        o: &Origin,
        v: &Operand,
        angle: &Operand,
        reflect: bool,
    ) -> Result<(), LowerError> {
        let (neg, join) = (self.new_block(o), self.new_block(o));
        self.branch_on(o, Compare::Lt, v, 0, neg, join);
        self.enter(neg);
        let from = if reflect { 128 } else { 0 };
        self.bin(o, Arith::Sub, angle, imm(from, Scalar::U8), angle.clone());
        self.finish(o, Term::Goto(join));
        self.enter(join);
        Ok(())
    }

    /// Ends the block in a branch on `v op k`.
    fn branch_on(
        &mut self,
        o: &Origin,
        op: Compare,
        v: &Operand,
        k: i64,
        then: ldh_ir::lir::BlockId,
        otherwise: ldh_ir::lir::BlockId,
    ) {
        let cond = Cond::Compare {
            op,
            a: v.clone(),
            b: imm(k, v.ty()),
        };
        self.finish(
            o,
            Term::If {
                cond,
                then,
                otherwise,
            },
        );
    }

    /// `|v|` of an `i16` as a `u16` temporary (`-32768` stays 32768).
    fn magnitude(&mut self, o: &Origin, v: &Operand) -> Result<Operand, LowerError> {
        let m = self.temp_of(Scalar::U16, o)?;
        self.op(
            o,
            Op::Cast {
                dst: m.clone(),
                src: v.clone(),
            },
        );
        let (neg, join) = (self.new_block(o), self.new_block(o));
        self.branch_on(o, Compare::Lt, v, 0, neg, join);
        self.enter(neg);
        self.bin(o, Arith::Sub, &m, imm(0, Scalar::U16), m.clone());
        self.finish(o, Term::Goto(join));
        self.enter(join);
        Ok(m)
    }

    /// `ATAN[min((small << 8) / big, 255)]`, a `u8`; `small <= big`, `big`
    /// not zero.
    fn ratio_angle(
        &mut self,
        o: &Origin,
        small: &Operand,
        big: &Operand,
    ) -> Result<Operand, LowerError> {
        let num = self.temp_of(Scalar::U32, o)?;
        self.op(
            o,
            Op::Cast {
                dst: num.clone(),
                src: small.clone(),
            },
        );
        self.op(
            o,
            Op::Shift {
                dst: num.clone(),
                left: true,
                n: 8,
            },
        );
        let den = self.temp_of(Scalar::U32, o)?;
        self.op(
            o,
            Op::Cast {
                dst: den.clone(),
                src: big.clone(),
            },
        );
        let q = self.temp_of(Scalar::U32, o)?;
        self.bin(o, Arith::Div, &q, num, den);
        // small <= big keeps the quotient at most 256: only 256 clips.
        let q16 = self.temp_of(Scalar::U16, o)?;
        self.op(
            o,
            Op::Cast {
                dst: q16.clone(),
                src: q,
            },
        );
        let (clip, join) = (self.new_block(o), self.new_block(o));
        self.branch_on(o, Compare::Gt, &q16, 255, clip, join);
        self.enter(clip);
        self.op(
            o,
            Op::Copy {
                dst: q16.clone(),
                src: imm(255, Scalar::U16),
            },
        );
        self.finish(o, Term::Goto(join));
        self.enter(join);
        let index = self.temp_of(Scalar::U8, o)?;
        self.op(
            o,
            Op::Cast {
                dst: index.clone(),
                src: q16,
            },
        );
        self.table_read(o, ATAN_TABLE, index, Scalar::U8)
    }
}
