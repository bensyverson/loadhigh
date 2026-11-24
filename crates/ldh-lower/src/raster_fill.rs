//! The raster fill (04 §7 ▸ Raster bands; 06 ▸ Band fill): each scene's
//! LIR routine phase 6 runs to fill its bands' pages, written by
//! [`fills`] from the schedule raster.rs cuts. The fill writes the page
//! that is not shown, and only on a tick when something its bands read has
//! changed since it last filled, or when its scene has started since: each
//! `var` of a number a band reads is kept in a snapshot word and compared.
//! A band that reads anything else (a call, a record, a built-in other
//! than `line`) refills every tick, which gives the same values, the bands
//! being `fn`-pure. A band that does not read `line` is evaluated once, and
//! its value stored at the first line of each stretch it covers, which is
//! all an LYC entry reads.

use ldh_ir::ast::{self, RasterTarget};
use ldh_ir::lir::{
    Arith, Axis, Compare, Cond, EndAction, Op, Operand, SHOW_ALL_SHOWN_AT, ScriptOwner, Term,
};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::{Lower, ScriptCode, Turn};
use crate::model::Model;
use crate::raster::{LINES, bands, reads_line, schedule};
use crate::statics::Statics;

/// Each scene's fill code (None for a scene with no band), lowered with
/// the trails so the `fn`s its bands call are lowered as routines, as
/// power-on's code is (power_on.rs).
pub(crate) fn fills(
    m: &Model<'_>,
    statics: &Statics,
    site_count: &mut usize,
    site_pooled: &mut Vec<bool>,
    literals: &mut crate::text::Literals,
) -> Result<Vec<Option<ScriptCode>>, LowerError> {
    let Some(w) = statics.raster.as_ref() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for s in 0..m.scenes.len() {
        let bands = bands(m, s);
        if bands.is_empty() {
            out.push(None);
            continue;
        }
        let stretches = schedule(m, s)?;
        let o = &bands[0].1.origin;
        let mut l = Lower::new(
            m,
            statics,
            ScriptOwner::Scene(s),
            EndAction::Ret,
            site_count,
            site_pooled,
            literals,
        );
        l.turn = Turn::NESTED;
        l.run_scenes = Some(vec![s]);
        l.band_line = Some(byte(w.line));
        let entry = l.new_block(o);
        let fill = l.new_block(o);
        let done = l.ret_block(o);
        l.enter(entry);
        // A scene start zeroes the filled byte, so a new scene fills.
        let tag = Operand::Imm {
            value: s as i64 + 1,
            ty: Scalar::U8,
        };
        let mut next = l.new_block(o);
        l.finish(
            o,
            Term::If {
                cond: Cond::Compare {
                    op: Compare::Ne,
                    a: byte(w.filled),
                    b: tag.clone(),
                },
                then: fill,
                otherwise: next,
            },
        );
        for &(at, snap, ty) in &w.snaps {
            l.enter(next);
            next = l.new_block(o);
            l.finish(
                o,
                Term::If {
                    cond: Cond::Compare {
                        op: Compare::Ne,
                        a: Operand::Abs { address: at, ty },
                        b: Operand::Abs { address: snap, ty },
                    },
                    then: fill,
                    otherwise: next,
                },
            );
        }
        l.enter(next);
        l.finish(o, Term::Goto(if w.always { fill } else { done }));
        l.enter(fill);
        l.op(
            o,
            Op::Copy {
                dst: byte(w.filled),
                src: tag,
            },
        );
        for &(at, snap, ty) in &w.snaps {
            l.op(
                o,
                Op::Copy {
                    dst: Operand::Abs { address: snap, ty },
                    src: Operand::Abs { address: at, ty },
                },
            );
        }
        // A scene's `show` bands: the fill notes whether every line it
        // wrote came out shown, which the head reads to pick the idle
        // schedule (ldh-gb raster.rs ▸ head).
        let shows = bands.iter().any(|(r, _)| r.target == RasterTarget::Show);
        let all = w.all_shown.filter(|_| shows).map(byte);
        if let Some(all) = &all {
            l.op(
                o,
                Op::Copy {
                    dst: all.clone(),
                    src: imm(1),
                },
            );
        }
        for (r, b) in &bands {
            let axis = match r.target {
                RasterTarget::ScrollX => Axis::X,
                RasterTarget::ScrollY => Axis::Y,
                RasterTarget::Show => Axis::Show { scene: s as u16 },
            };
            let to = b.to.min(LINES);
            if b.from >= to {
                continue;
            }
            let o = &b.origin;
            let mark = l.next_temp;
            if reads_line(&b.value) {
                l.op(
                    o,
                    Op::Copy {
                        dst: byte(w.line),
                        src: imm(b.from),
                    },
                );
                let body = l.new_block(o);
                let after = l.new_block(o);
                l.finish(o, Term::Goto(body));
                l.enter(body);
                let t = l.temp_of(Scalar::U8, o)?;
                l.expr_into(&b.value, t.clone())?;
                l.op(
                    o,
                    Op::BandStore {
                        axis,
                        line: byte(w.line),
                        src: t.clone(),
                    },
                );
                if let (Some(all), Axis::Show { .. }) = (&all, axis) {
                    l.and_into(o, all, &t);
                }
                l.next_temp = mark;
                l.op(
                    o,
                    Op::Bin {
                        op: Arith::Add,
                        dst: byte(w.line),
                        a: byte(w.line),
                        b: imm(1),
                    },
                );
                l.finish(
                    o,
                    Term::If {
                        cond: Cond::Compare {
                            op: Compare::Lt,
                            a: byte(w.line),
                            b: imm(to),
                        },
                        then: body,
                        otherwise: after,
                    },
                );
                l.enter(after);
            } else {
                let t = l.temp_of(Scalar::U8, o)?;
                l.expr_into(&b.value, t.clone())?;
                if let (Some(all), Axis::Show { .. }) = (&all, axis) {
                    l.and_into(o, all, &t);
                }
                for st in stretches
                    .iter()
                    .filter(|st| b.from <= st.first && st.first < to)
                {
                    l.op(
                        o,
                        Op::BandStore {
                            axis,
                            line: imm(st.first),
                            src: t.clone(),
                        },
                    );
                }
                l.next_temp = mark;
            }
        }
        if let Some(all) = all {
            l.op(
                o,
                Op::BandStore {
                    axis: Axis::ShowAllShown,
                    line: imm(SHOW_ALL_SHOWN_AT),
                    src: all,
                },
            );
        }
        l.op(
            o,
            Op::Copy {
                dst: byte(w.swap),
                src: imm(1),
            },
        );
        l.finish(o, Term::Goto(done));
        out.push(Some(l.finish_script(entry)));
    }
    Ok(out)
}

impl Lower<'_> {
    /// `dst &= src`, which keeps a flag 1 only while every `src` is 1.
    fn and_into(&mut self, o: &ast::Origin, dst: &Operand, src: &Operand) {
        self.op(
            o,
            Op::Bin {
                op: Arith::And,
                dst: dst.clone(),
                a: dst.clone(),
                b: src.clone(),
            },
        );
    }
}

fn byte(address: u16) -> Operand {
    Operand::Abs {
        address,
        ty: Scalar::U8,
    }
}

fn imm(v: u8) -> Operand {
    Operand::Imm {
        value: i64::from(v),
        ty: Scalar::U8,
    }
}
