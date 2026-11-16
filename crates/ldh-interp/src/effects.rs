//! The effect player for an `sfx` declared inline as one tone (04 §7a ▸
//! An inline tone; rulings ▸ Ninety-fourth round 5, question 608): runtime
//! work made of std.sound's own calls, so the tone goes through the image
//! the program's sound does. `play` of a tone starts it; as each tick
//! publishes, before its marks move to the latch, the player makes the
//! tick's call on pulse two: the strike at step 0, a tune at each later
//! step whose pitch moved, and the stop at step N. In a scene that owns
//! pulse two each call is dropped, the steps counting on. One voice, so a
//! tone started while another sounds takes it, and the older ends.

use ldh_ir::ast::{AssetData, AssetId, Tone, Voice};
use ldh_tables::{Scalar, Value};

use crate::error::{R, Unsupported};
use crate::memory::World;
use crate::model::Model;
use crate::value::Val;

/// The voice every inline tone plays (question 680 (1)), and its index in
/// std.sound's `Voice`.
const VOICE: Voice = Voice::Pulse2;
const VOICE_INDEX: i64 = 1;

/// The tone sounding: which, its next step, and the pitch of its last.
#[derive(Clone, Copy, Debug)]
pub struct Playing {
    asset: AssetId,
    step: u8,
    pitch: u16,
}

/// The tone of asset `id`, where it is one.
fn tone_of(model: &Model<'_>, id: AssetId) -> Option<Tone> {
    match model.typed.assets.get(id.index())?.data {
        AssetData::Tone(t) => Some(t),
        _ => None,
    }
}

/// `play` of asset `id`: a tone starts at its first step, the call made as
/// this tick publishes; anything else plays nothing yet.
pub(crate) fn start(model: &Model<'_>, world: &mut World<'_>, id: AssetId) {
    if tone_of(model, id).is_some() {
        world.effect = Some(Playing {
            asset: id,
            step: 0,
            pitch: 0,
        });
    }
}

/// Tone `t`'s pitch at step `k`, in std.sound's 256ths of a semitone above
/// C1: the start note's plus (end − start) × k ÷ (N − 1), truncated toward
/// the start, so the last sounding step is the end note.
fn pitch_at(t: Tone, k: u8) -> u16 {
    let from = i32::from(t.from) << 8;
    let span = (i32::from(t.to) - i32::from(t.from)) << 8;
    let steps = i32::from(t.ticks.max(2)) - 1;
    let p = from + span * i32::from(k) / steps;
    u16::try_from(p).unwrap_or(0)
}

fn num(v: i64) -> Val {
    Val::Num(Value::new(v, Scalar::U8))
}

/// As the tick publishes: the sounding tone's call for this tick.
pub(crate) fn step<'a>(model: &Model<'a>, world: &mut World<'a>) -> R<()> {
    let (Some(s), Some(mut p)) = (model.sound.as_ref(), world.effect.take()) else {
        return Ok(());
    };
    let at = "an inline tone";
    let tone = tone_of(model, p.asset).ok_or_else(|| Unsupported::new("a tone", at))?;
    let dropped = crate::sound::owns(model, world.scene_index, VOICE);
    let voice = num(VOICE_INDEX);
    if p.step >= tone.ticks {
        if !dropped {
            crate::call::run_proc(model, world, s.stop(), vec![voice], at)?;
        }
        return Ok(());
    }
    let pitch = pitch_at(tone, p.step);
    let pv = Val::Num(Value::new(i64::from(pitch), Scalar::U16));
    if !dropped {
        if p.step == 0 {
            // `sound.pulse(.two, sound.Tone(), pitch)`: `Pulse.two` is
            // index 1, as `Voice.pulse2` is.
            let timbre = s.default_tone(model, world)?;
            crate::call::run_proc(model, world, s.pulse(), vec![num(1), timbre, pv], at)?;
        } else if pitch != p.pitch {
            crate::call::run_proc(model, world, s.tune(), vec![voice, pv], at)?;
        }
    }
    p.step += 1;
    p.pitch = pitch;
    world.effect = Some(p);
    Ok(())
}
