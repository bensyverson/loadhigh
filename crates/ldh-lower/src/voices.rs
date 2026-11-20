//! A scene's `voices` on the ROM (04 §7a ▸ Who owns a voice; patterns.md
//! Errata 108). Which voices each scene owns is fixed, so it is a mask a
//! scene, and `wVoices` holds the current scene's: 0 before the first
//! scene starts, when no scene owns anything. At every scene start the
//! runtime stops each voice the new scene owns and each the old one
//! owned, which is ldh-interp sound.rs ▸ scene_start's rule, a seamless
//! start leaving the voices both own (seamless.rs), and the effect player drops
//! its calls while the current scene owns pulse two (effects.rs). The
//! ROM makes no check of a program's own call on a voice its scene does
//! not own, as 04 §7a has it: that stop is the interpreter's debug check.

use ldh_ir::ast::{self, SceneSetting, Voice};
use ldh_ir::lir::{self, Compare, Cond, EndAction, Op, Operand, ScriptOwner, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::{Lower, ScriptCode, Turn};
use crate::frames::Param;
use crate::model::Model;
use crate::statics::Statics;

/// The current scene's mask: bit v for std.sound's `Voice` index v.
pub(crate) const WORD: (&str, u16) = ("wVoices", 1);

/// The voices in std.sound's `Voice` order.
const VOICES: [Voice; 4] = [Voice::Pulse1, Voice::Pulse2, Voice::Wave, Voice::Noise];

/// The mask of the voices scene declaration `s` owns.
fn mask(s: &ast::SceneDecl) -> u8 {
    let mut m = 0;
    for setting in &s.settings {
        match setting {
            SceneSetting::Voices(None) => m = 0xF,
            SceneSetting::Voices(Some(vs)) => {
                for (bit, v) in VOICES.iter().enumerate() {
                    if vs.contains(v) {
                        m |= 1 << bit;
                    }
                }
            }
            _ => {}
        }
    }
    m
}

/// Each scene's mask, in the ROM's scene order (`wScene`).
fn masks(m: &Model<'_>) -> Vec<u8> {
    m.scenes
        .iter()
        .map(|s| mask(&m.p.scenes[s.index()]))
        .collect()
}

/// Whether some scene owns a voice, so `wVoices` and the stops exist.
pub(crate) fn any(m: &Model<'_>) -> bool {
    masks(m).iter().any(|&x| x != 0)
}

/// Whether some scene owns the wave voice.
pub(crate) fn wave(m: &Model<'_>) -> bool {
    masks(m).iter().any(|&x| x & 1 << 2 != 0)
}

/// `wVoices` as an operand, where some scene owns a voice.
pub(crate) fn word(statics: &Statics) -> Option<Operand> {
    statics
        .words
        .iter()
        .find(|s| s.name == WORD.0)
        .map(|s| Operand::Abs {
            address: s.address,
            ty: Scalar::U8,
        })
}

/// The scene-start stops, a routine called once `wScene` holds the new
/// scene: `new` from the scene's mask, then `stop(v)` for each voice in
/// `wVoices | new` in voice order, and `wVoices = new`. None where no
/// scene owns a voice or the program reaches no std.sound.
pub(crate) fn stops(
    m: &Model<'_>,
    statics: &Statics,
    site_count: &mut usize,
    site_pooled: &mut Vec<bool>,
    literals: &mut crate::text::Literals,
) -> Result<Option<ScriptCode>, LowerError> {
    let Some(owned) = word(statics) else {
        return Ok(None);
    };
    if crate::effects::sound(m.p, statics)?.is_none() {
        return Ok(None);
    }
    let stop =
        m.p.callables
            .iter()
            .position(|c| c.name == "sound.stop")
            .ok_or_else(|| LowerError::Internal("std.sound without `stop`".into()))?;
    let frame = statics.frames[stop]
        .clone()
        .map_err(|why| LowerError::Internal(format!("std.sound's frame: {why}")))?;
    let voice = match frame.params.first() {
        Some(Param::Value(s)) => crate::calls::abs_leaves(s).remove(0),
        _ => return Err(LowerError::Internal("std.sound's stop".into())),
    };
    let scene = statics
        .words
        .iter()
        .find(|s| s.name == "wScene")
        .map(|s| Operand::Abs {
            address: s.address,
            ty: Scalar::U8,
        })
        .ok_or_else(|| LowerError::Internal("no wScene".into()))?;
    let o = &m.p.scenes[m.scenes[0].index()].origin;
    let imm = |value| Operand::Imm {
        value,
        ty: Scalar::U8,
    };
    let tmp = |index| Operand::Tmp {
        index,
        ty: Scalar::U8,
    };
    let (both, new, bit) = (tmp(0), tmp(1), tmp(2));

    // The owner is a stand-in, as the effect player's is: the routine
    // names no field and runs at every scene's start.
    let mut l = Lower::new(
        m,
        statics,
        ScriptOwner::Scene(0),
        EndAction::Ret,
        site_count,
        site_pooled,
        literals,
    );
    l.turn = Turn::NESTED;
    l.run_scenes = Some((0..m.scenes.len()).collect());
    l.called.push(stop);
    let entry = l.new_block(o);
    l.enter(entry);
    l.op(
        o,
        Op::Copy {
            dst: new.clone(),
            src: imm(0),
        },
    );
    for (si, &x) in masks(m).iter().enumerate() {
        if x == 0 {
            continue;
        }
        let (this, next) = (l.new_block(o), l.new_block(o));
        l.finish(
            o,
            Term::If {
                cond: Cond::Compare {
                    op: Compare::Eq,
                    a: scene.clone(),
                    b: imm(si as i64),
                },
                then: this,
                otherwise: next,
            },
        );
        l.enter(this);
        l.op(
            o,
            Op::Copy {
                dst: new.clone(),
                src: imm(x.into()),
            },
        );
        l.finish(o, Term::Goto(next));
        l.enter(next);
    }
    l.op(
        o,
        Op::Bin {
            op: lir::Arith::Or,
            dst: both.clone(),
            a: owned.clone(),
            b: new.clone(),
        },
    );
    // A seamless start leaves a voice both scenes own sounding (ldh-interp
    // sound.rs ▸ scene_start): the stops are the voices that change hands,
    // `wVoices ^ new`. The runtime sets `loading` before a seamless start
    // calls this and clears it before any other (ldh-gb seamless.asm).
    if let Operand::Abs { .. } = crate::seamless::loading(statics) {
        let (xor, next) = (l.new_block(o), l.new_block(o));
        l.finish(
            o,
            Term::If {
                cond: Cond::Truthy(crate::seamless::loading(statics)),
                then: xor,
                otherwise: next,
            },
        );
        l.enter(xor);
        l.op(
            o,
            Op::Bin {
                op: lir::Arith::Xor,
                dst: both.clone(),
                a: owned.clone(),
                b: new.clone(),
            },
        );
        l.finish(o, Term::Goto(next));
        l.enter(next);
    }
    l.op(
        o,
        Op::Copy {
            dst: owned,
            src: new,
        },
    );
    for v in 0..VOICES.len() {
        let (call, next) = (l.new_block(o), l.new_block(o));
        l.op(
            o,
            Op::Bin {
                op: lir::Arith::And,
                dst: bit.clone(),
                a: both.clone(),
                b: imm(1 << v),
            },
        );
        l.finish(
            o,
            Term::If {
                cond: Cond::Truthy(bit.clone()),
                then: call,
                otherwise: next,
            },
        );
        l.enter(call);
        l.op(
            o,
            Op::Copy {
                dst: voice.clone(),
                src: imm(v as i64),
            },
        );
        // `both`, `Tmp` 0, lives across the call.
        l.op(
            o,
            Op::Call {
                routine: stop,
                live_temps: 1,
            },
        );
        l.finish(o, Term::Goto(next));
        l.enter(next);
    }
    l.finish(o, Term::Return);
    Ok(Some(l.finish_script(entry)))
}
