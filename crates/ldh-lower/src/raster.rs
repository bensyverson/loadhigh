//! Raster bands (04 §7 ▸ Raster bands; 06 ▸ Interrupts ▸ STAT handler,
//! ▸ Band fill): each scene's schedule, cut at every range boundary of
//! every band it names into stretches of four kinds by what each axis
//! needs (the camera's scroll, one value, or a value per line), and the
//! routine phase 6 runs to fill the bands' pages (ldh-gb raster.asm).
//!
//! The fill writes the page that is not shown, and only on a tick when
//! something its bands read has changed since it last filled, or when its
//! scene has started since: each `var` of a number a band reads is kept
//! in a snapshot word and compared. A band that reads anything else (a
//! call, a record, a built-in other than `line`) refills every tick, which
//! gives the same values, the bands being `fn`-pure. A band that does not
//! read `line` is evaluated once, and its value stored at the first line
//! of each stretch it covers, which is all an LYC entry reads.

use ldh_ir::ast::{self, BuiltinValue, ExprKind, Name, RasterTarget, SceneSetting};
use ldh_ir::lir::{
    Arith, Axis, Compare, Cond, EndAction, Op, Operand, ScriptOwner, Source, Stretch, Symbol, Term,
};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::{Lower, ScriptCode, Turn};
use crate::model::Model;
use crate::statics::Statics;

/// The screen's lines (dmg); the checker holds every band within them.
const LINES: u8 = 144;

/// The fill's words, placed with the program's fixed words.
#[derive(Clone, Debug)]
pub(crate) struct Words {
    /// `line` while a band's value is computed.
    pub line: u16,
    /// The scene index + 1 of the last fill; a scene start zeroes it.
    pub filled: u16,
    /// Set by a fill, so the next published frame shows the filled pages.
    pub swap: u16,
    /// Each `var` a band reads that is snapshotted: the var's word, its
    /// snapshot's, and its type.
    pub snaps: Vec<(u16, u16, Scalar)>,
    /// Some band reads what no snapshot covers: refill every tick.
    pub always: bool,
}

/// The names of the words ldh-gb's raster.asm reads.
pub(crate) const FILLED: &str = "wBandFilled";
pub(crate) const SWAP: &str = "wBandSwap";

/// raster.asm's own words, placed here: the running stretch's next line
/// and end (two bytes, in that order, which the handlers read through
/// one pointer), the entry after it, the index a scene start stages for
/// the next frame taken, the shown frame's camera scroll, a scene's head
/// staged for the take and kept for lag frames (ldh-gb raster_stage.asm's
/// RS_SIZE bytes each), and the take's drain left for main code to settle
/// (its stop class and budget left).
const HANDLER_WORDS: [(&str, u16); 7] = [
    ("wRasterIdx", 2),
    ("wRasterAfter", 2),
    ("wRasterNext", 1),
    ("wRasterCam", 2),
    ("wRasterStage", 16),
    ("wRasterKept", 16),
    ("wTakeDrain", 2),
];

/// The bands scene `s` names, in its settings' order.
fn bands<'p>(m: &Model<'p>, s: usize) -> Vec<(&'p ast::RasterDecl, &'p ast::Band)> {
    let d = &m.p.scenes[m.scenes[s].index()];
    d.settings
        .iter()
        .filter_map(|x| match x {
            SceneSetting::Raster(id) => Some(&m.p.rasters[id.index()]),
            _ => None,
        })
        .flat_map(|r| r.bands.iter().map(move |b| (r, b)))
        .collect()
}

/// Every band some scene names, once each scene names it.
pub(crate) fn shown_bands<'p>(m: &Model<'p>) -> Vec<&'p ast::Band> {
    (0..m.scenes.len())
        .flat_map(|s| bands(m, s).into_iter().map(|(_, b)| b))
        .collect()
}

/// Whether any scene names a band.
pub(crate) fn any(m: &Model<'_>) -> bool {
    (0..m.scenes.len()).any(|s| !bands(m, s).is_empty())
}

/// Whether `e` reads `line`.
fn reads_line(e: &ast::Expr) -> bool {
    let mut stack = vec![e];
    while let Some(e) = stack.pop() {
        if matches!(e.kind, ExprKind::Name(Name::Builtin(BuiltinValue::Line))) {
            return true;
        }
        stack.extend(crate::reach::expr_children(e));
    }
    false
}

/// The fill's words, when some scene names a band: `word` places one
/// (name, bytes; the address); `vars` gives a `var`'s word and type.
pub(crate) fn place(
    m: &Model<'_>,
    vars: &dyn Fn(ast::GlobalId) -> Option<(u16, Option<Scalar>)>,
    word: &mut dyn FnMut(String, u16) -> u16,
) -> Option<Words> {
    if !any(m) {
        return None;
    }
    let line = word("wBandLine".into(), 1);
    let filled = word(FILLED.into(), 1);
    let swap = word(SWAP.into(), 1);
    // ldh-gb raster.asm's words its HBlank handlers can afford to read
    // from WRAM, since HRAM is full in a game the size of the scroller
    // (review rv187 F3).
    for (name, bytes) in HANDLER_WORDS {
        word(name.into(), bytes);
    }
    let mut snaps: Vec<(u16, u16, Scalar)> = Vec::new();
    let mut always = false;
    let mut seen: Vec<u32> = Vec::new();
    for s in 0..m.scenes.len() {
        for (_, b) in bands(m, s) {
            let mut stack = vec![&b.value];
            while let Some(e) = stack.pop() {
                match &e.kind {
                    ExprKind::Name(Name::Global(g)) => {
                        if seen.contains(&g.0) {
                            continue;
                        }
                        seen.push(g.0);
                        match vars(*g) {
                            // A `let`: a constant.
                            None => {}
                            Some((at, Some(ty))) => {
                                let snap = word(
                                    format!("wBandSnap_{}", m.p.globals[g.index()].name),
                                    ty.bytes() as u16,
                                );
                                snaps.push((at, snap, ty));
                            }
                            Some((_, None)) => always = true,
                        }
                    }
                    ExprKind::Name(Name::Builtin(BuiltinValue::Line)) | ExprKind::Const(_) => {}
                    ExprKind::Name(_) | ExprKind::Call(_) | ExprKind::ChainCall(_) => {
                        always = true;
                    }
                    _ => stack.extend(crate::reach::expr_children(e)),
                }
            }
        }
    }
    Some(Words {
        line,
        filled,
        swap,
        snaps,
        always,
    })
}

/// Scene `s`'s schedule: the screen cut at every band's range
/// boundaries, each stretch with each axis's source; neighbors that both
/// keep the camera's scroll on both axes are one stretch, since an entry
/// between them would write nothing new.
pub(crate) fn schedule(m: &Model<'_>, s: usize) -> Result<Vec<Stretch>, LowerError> {
    let bands = bands(m, s);
    if bands.is_empty() {
        return Ok(Vec::new());
    }
    let mut cuts: Vec<u8> = vec![0, LINES];
    for (r, b) in &bands {
        if r.target == RasterTarget::Show {
            return Err(LowerError::Unsupported {
                what: "a `show` band on the cartridge".into(),
                at: m.at(&b.origin),
            });
        }
        cuts.extend([b.from.min(LINES), b.to.min(LINES)]);
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut out: Vec<Stretch> = Vec::new();
    for w in cuts.windows(2) {
        let (first, end) = (w[0], w[1]);
        let source = |t: RasterTarget| {
            bands
                .iter()
                .find(|(r, b)| r.target == t && b.from <= first && end <= b.to)
                .map_or(Source::Camera, |(_, b)| {
                    if reads_line(&b.value) && end - first >= 2 {
                        Source::Lines
                    } else {
                        Source::Fixed
                    }
                })
        };
        let st = Stretch {
            first,
            end,
            x: source(RasterTarget::ScrollX),
            y: source(RasterTarget::ScrollY),
        };
        match out.last_mut() {
            Some(prev)
                if (prev.x, prev.y, st.x, st.y)
                    == (
                        Source::Camera,
                        Source::Camera,
                        Source::Camera,
                        Source::Camera,
                    ) =>
            {
                prev.end = end;
            }
            _ => out.push(st),
        }
    }
    Ok(out)
}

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
        for (r, b) in &bands {
            let axis = match r.target {
                RasterTarget::ScrollX => Axis::X,
                _ => Axis::Y,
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
                        src: t,
                    },
                );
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

/// The pages each moved axis keeps, two of 256 bytes on a 512-byte
/// boundary (so the shown one is the other's high byte with bit 0
/// flipped), from `end`; returns the new end.
pub(crate) fn place_pages(
    axes: [bool; 2],
    symbols: &mut Vec<Symbol>,
    end: u16,
    wram_end: u16,
    stack: u16,
) -> Result<u16, LowerError> {
    let mut at = u32::from(end);
    for (moved, name) in axes.iter().zip(["wRasterX", "wRasterY"]) {
        if !moved {
            continue;
        }
        at = at.div_ceil(512) * 512;
        symbols.push(Symbol {
            name: name.into(),
            address: at as u16,
            bytes: 512,
        });
        at += 512;
    }
    if at + u32::from(stack) > u32::from(wram_end) + 1 {
        return Err(LowerError::Unsupported {
            what: "a program whose state and raster pages overrun WRAM".into(),
            at: String::new(),
        });
    }
    Ok(at as u16)
}

/// The axes some scene's bands move, [x, y].
pub(crate) fn axes(scenes: &[Vec<Stretch>]) -> [bool; 2] {
    let moved =
        |f: fn(&Stretch) -> Source| scenes.iter().flatten().any(|st| f(st) != Source::Camera);
    [moved(|s| s.x), moved(|s| s.y)]
}
