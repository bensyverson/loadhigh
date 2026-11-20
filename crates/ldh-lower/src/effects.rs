//! The sound service on the ROM (04 §7a; patterns.md Errata 48): where
//! std.sound's image is, which the hardware layer's handoff and sound step
//! read, and the effect player for inline tones (04 §7a ▸ An inline
//! tone), lowered as a routine the hardware layer calls as each tick
//! publishes. It makes std.sound's own calls, as ldh-interp's effects.rs
//! does: `pulse(.two, Tone(), p)` at step 0, `tune(.pulse2, p)` at each
//! later step whose pitch moved, `stop(.pulse2)` at step N. Each tone's
//! pitch at each step is a table in ROM, computed here as the interpreter
//! computes it. A `play` stores the tone's number in `wSfxReq` (K11),
//! which the player takes as it runs, so the last `play` of a tick wins.
//! In a scene that owns pulse two (`wVoices`, voices.rs) each call is
//! dropped and the steps count on, as on the interpreter.

use ldh_ir::ast::{self, AssetData, Origin, Tone};
use ldh_ir::lir::{self, ArrayAt, Compare, Cond, EndAction, Op, Operand, ScriptOwner, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::{Lower, ScriptCode, Turn};
use crate::frames::Param;
use crate::model::Model;
use crate::statics::Statics;

/// The player's state, placed with the frames: the sounding tone's
/// number (0 for none), its next step, and its last step's pitch.
pub(crate) const WORDS: [(&str, u16); 3] = [("wEffTone", 1), ("wEffStep", 1), ("wEffPitch", 2)];

/// `Voice.pulse2` and `Pulse.two`, std.sound's index of each.
const PULSE2: i64 = 1;

/// Whether the program declares an inline tone.
pub(crate) fn any_tone(p: &ast::Program) -> bool {
    p.assets
        .iter()
        .any(|a| matches!(a.data, AssetData::Tone(_)))
}

/// Each inline tone with the number `play` requests it by (K11: its
/// index among the program's `sfx`, from 1) and its declaration.
fn tones(p: &ast::Program) -> Vec<(u8, Tone, &Origin)> {
    p.assets
        .iter()
        .filter(|a| a.kind == ast::AssetKind::Sfx)
        .zip(1u8..)
        .filter_map(|(a, n)| match a.data {
            AssetData::Tone(t) => Some((n, t, &a.origin)),
            _ => None,
        })
        .collect()
}

/// Whether `play` of the sfx asset `id` requests anything: an inline
/// tone does; any other sfx plays nothing until the `.sfx` form is built
/// (question 608's interim), so it requests nothing and cannot cancel a
/// tone requested earlier in the tick, as on the interpreter.
pub(crate) fn sounds(p: &ast::Program, id: ast::AssetId) -> bool {
    matches!(p.assets[id.index()].data, AssetData::Tone(_))
}

/// Each step's pitch, low byte first: the tone's table.
fn table(t: Tone) -> Vec<u8> {
    (0..t.ticks)
        .flat_map(|k| t.pitch_at(k).to_le_bytes())
        .collect()
}

/// std.sound's callable or global named `sound.<name>`: a user name has
/// no dot, so the prefix is std.sound's alone.
fn std_name(name: &str, of: &str) -> bool {
    name.strip_prefix("sound.") == Some(of)
}

/// The sound service, when the program reaches std.sound: its image's
/// addresses, the effect player not yet placed among the routines.
pub(crate) fn sound(p: &ast::Program, statics: &Statics) -> Result<Option<lir::Sound>, LowerError> {
    let var = |name: &str| {
        p.globals
            .iter()
            .position(|g| std_name(&g.name, name))
            .and_then(|g| statics.vars.get(&(g as u32)))
            .map(|s| s.offset)
    };
    let Some(image) = var("image") else {
        return Ok(None);
    };
    let need = |name: &str| {
        var(name).ok_or_else(|| LowerError::Internal(format!("std.sound without `{name}`")))
    };
    Ok(Some(lir::Sound {
        image,
        cells: need("cells")?,
        pending: need("pending")?,
        fresh: need("fresh")?,
        master: need("mix_master")?,
        pan: need("mix_pan")?,
        effects: None,
        voices: None,
        wave: false,
    }))
}

/// The effect player's code, and each tone's table of pitches.
pub(crate) type Player = (ScriptCode, Vec<Vec<u8>>);

/// The effect player's code and its tone tables (each indexed from 0 in
/// its `LoadAt`s, which program.rs moves past the constant arrays), or
/// None for a program with no inline tone.
pub(crate) fn player(
    m: &Model<'_>,
    statics: &Statics,
    site_count: &mut usize,
    site_pooled: &mut Vec<bool>,
    literals: &mut crate::text::Literals,
) -> Result<Option<Player>, LowerError> {
    let tones = tones(m.p);
    let Some(&(_, _, o)) = tones.first() else {
        return Ok(None);
    };
    let callable = |name: &str| {
        m.p.callables
            .iter()
            .position(|c| std_name(&c.name, name))
            .ok_or_else(|| LowerError::Internal(format!("std.sound without `{name}`")))
    };
    let (pulse, tune, stop) = (callable("pulse")?, callable("tune")?, callable("stop")?);
    let word = |name: &str| {
        statics
            .words
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.address)
            .ok_or_else(|| LowerError::Internal(format!("no word {name}")))
    };
    let u8_at = |address| Operand::Abs {
        address,
        ty: Scalar::U8,
    };
    let imm = |value, ty| Operand::Imm { value, ty };
    let req = u8_at(word("wSfxReq")?);
    let tone = u8_at(word("wEffTone")?);
    let step = u8_at(word("wEffStep")?);
    let last = Operand::Abs {
        address: word("wEffPitch")?,
        ty: Scalar::U16,
    };
    let pitch = Operand::Tmp {
        index: 0,
        ty: Scalar::U16,
    };
    let frame = |id: usize| {
        statics.frames[id]
            .clone()
            .map_err(|why| LowerError::Internal(format!("std.sound's frame: {why}")))
    };
    let (pulse_f, tune_f, stop_f) = (frame(pulse)?, frame(tune)?, frame(stop)?);
    let value = |f: &crate::frames::Frame, i: usize| match f.params.get(i) {
        Some(Param::Value(s)) => Ok(crate::calls::abs_leaves(s).remove(0)),
        _ => Err(LowerError::Internal("std.sound's parameters".into())),
    };
    let tone_at = match pulse_f.params.get(1) {
        Some(Param::Ptr { at, .. }) => *at,
        _ => return Err(LowerError::Internal("std.sound's pulse".into())),
    };
    let timbre = default_tone(m.p, pulse)?;

    // The scene owner is a stand-in: the player names no field, and its
    // scenes are every scene, since it runs in each.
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
    for id in [pulse, tune, stop] {
        l.called.push(id);
    }
    let copy = |l: &mut Lower<'_>, dst: Operand, src: Operand| l.op(o, Op::Copy { dst, src });
    let branch = |l: &mut Lower<'_>, cond: Cond, then, otherwise| {
        l.finish(
            o,
            Term::If {
                cond,
                then,
                otherwise,
            },
        );
    };
    let cmp = |op, a: &Operand, b: Operand| Cond::Compare {
        op,
        a: a.clone(),
        b,
    };
    // In a scene that owns pulse two each call is dropped, the steps
    // counting on (04 §7a rule 1; voices.rs): `skip` past it there.
    let owned = crate::voices::word(statics);
    let gate = |l: &mut Lower<'_>, skip| {
        let Some(owned) = owned.clone() else { return };
        let (bit, call) = (
            Operand::Tmp {
                index: 2,
                ty: Scalar::U8,
            },
            l.new_block(o),
        );
        l.op(
            o,
            Op::Bin {
                op: lir::Arith::And,
                dst: bit.clone(),
                a: owned,
                b: Operand::Imm {
                    value: 1 << PULSE2,
                    ty: Scalar::U8,
                },
            },
        );
        l.finish(
            o,
            Term::If {
                cond: Cond::Truthy(bit),
                then: skip,
                otherwise: call,
            },
        );
        l.enter(call);
    };
    let call = |l: &mut Lower<'_>, routine| {
        l.op(
            o,
            Op::Call {
                routine,
                live_temps: 0,
            },
        );
    };

    let entry = l.new_block(o);
    let (start, run, done) = (l.new_block(o), l.new_block(o), l.new_block(o));
    let (sound, strike, moved, retune, advance, end) = (
        l.new_block(o),
        l.new_block(o),
        l.new_block(o),
        l.new_block(o),
        l.new_block(o),
        l.new_block(o),
    );
    // A `play` this tick: its tone starts at step 0.
    l.enter(entry);
    branch(
        &mut l,
        cmp(Compare::Ne, &req, imm(0, Scalar::U8)),
        start,
        run,
    );
    l.enter(start);
    copy(&mut l, tone.clone(), req.clone());
    copy(&mut l, step.clone(), imm(0, Scalar::U8));
    copy(&mut l, req.clone(), imm(0, Scalar::U8));
    l.finish(o, Term::Goto(run));
    // The sounding tone's step: its pitch from its table, or past its
    // last step its stop.
    l.enter(run);
    let mut tables = Vec::new();
    for (k, &(n, t, _)) in tones.iter().enumerate() {
        let (this, load, next) = (l.new_block(o), l.new_block(o), l.new_block(o));
        branch(
            &mut l,
            cmp(Compare::Eq, &tone, imm(n.into(), Scalar::U8)),
            this,
            next,
        );
        l.enter(this);
        branch(
            &mut l,
            cmp(Compare::Lt, &step, imm(t.ticks.into(), Scalar::U8)),
            load,
            end,
        );
        l.enter(load);
        l.op(
            o,
            Op::LoadAt {
                dst: pitch.clone(),
                array: ArrayAt::Rom(k),
                index: step.clone(),
            },
        );
        l.finish(o, Term::Goto(sound));
        tables.push(table(t));
        l.enter(next);
    }
    l.finish(o, Term::Goto(done));
    l.enter(sound);
    branch(
        &mut l,
        cmp(Compare::Eq, &step, imm(0, Scalar::U8)),
        strike,
        moved,
    );
    // `sound.pulse(.two, sound.Tone(), p)`.
    l.enter(strike);
    copy(&mut l, last.clone(), pitch.clone());
    gate(&mut l, advance);
    copy(&mut l, value(&pulse_f, 0)?, imm(PULSE2, Scalar::U8));
    l.op(
        o,
        Op::AddrData {
            dst: tone_at,
            bytes: timbre,
        },
    );
    copy(&mut l, value(&pulse_f, 2)?, pitch.clone());
    call(&mut l, pulse);
    l.finish(o, Term::Goto(advance));
    // `sound.tune(.pulse2, p)` where the pitch moved.
    l.enter(moved);
    branch(
        &mut l,
        cmp(Compare::Ne, &pitch, last.clone()),
        retune,
        advance,
    );
    l.enter(retune);
    copy(&mut l, last.clone(), pitch.clone());
    gate(&mut l, advance);
    copy(&mut l, value(&tune_f, 0)?, imm(PULSE2, Scalar::U8));
    copy(&mut l, value(&tune_f, 1)?, pitch.clone());
    call(&mut l, tune);
    l.finish(o, Term::Goto(advance));
    l.enter(advance);
    l.op(
        o,
        Op::Bin {
            op: lir::Arith::Add,
            dst: step.clone(),
            a: step.clone(),
            b: imm(1, Scalar::U8),
        },
    );
    l.finish(o, Term::Goto(done));
    // `sound.stop(.pulse2)`, and the tone is over.
    l.enter(end);
    let over = l.new_block(o);
    gate(&mut l, over);
    copy(&mut l, value(&stop_f, 0)?, imm(PULSE2, Scalar::U8));
    call(&mut l, stop);
    l.finish(o, Term::Goto(over));
    l.enter(over);
    copy(&mut l, tone, imm(0, Scalar::U8));
    l.finish(o, Term::Goto(done));
    l.enter(done);
    l.finish(o, Term::Return);
    Ok(Some((l.finish_script(entry), tables)))
}

/// `sound.Tone()`'s bytes, every field its default: `pulse`'s timbre.
fn default_tone(p: &ast::Program, pulse: usize) -> Result<Vec<u8>, LowerError> {
    let refuse = || LowerError::Internal("std.sound's Tone()".into());
    let ast::Type::Record(r) = p.callables[pulse].params.get(1).ok_or_else(refuse)?.ty else {
        return Err(refuse());
    };
    let mut bytes = Vec::new();
    for f in &p.records[r.index()].fields {
        let d = f.default.as_ref().ok_or_else(refuse)?;
        for v in crate::composite::fold_leaves(p, d).ok_or_else(refuse)? {
            for i in 0..v.ty().bytes() {
                bytes.push(((v.raw() >> (8 * i)) & 0xFF) as u8);
            }
        }
    }
    Ok(bytes)
}
