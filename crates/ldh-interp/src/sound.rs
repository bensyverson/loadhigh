//! The sound service (04 §7a; 05-kernel-sequencer.md ▸ The module):
//! std.sound runs as the LoadHigh it is and fills its image; this module
//! adds what the runtime does around it. A call that acts on a voice the
//! scene does not own stops the run; a scene's start stops the voices it
//! changes hands on; and each tick, as it publishes, hands its marks to
//! the hardware layer, whose sound step (ldh_target::sound) makes the
//! register writes the record's `sound` carries.

use ldh_ir::ast::{CallableId, SceneSetting, Voice};
use ldh_tables::{Scalar, Value};
use ldh_target::sound::{Image, Latch, Mark};

use crate::error::{DebugCheck, R, Unsupported};
use crate::memory::World;
use crate::model::Model;
use crate::value::{MISTYPED, Val};

/// The voices in their `Voice` order, std.sound's index of each.
const VOICES: [Voice; 4] = [Voice::Pulse1, Voice::Pulse2, Voice::Wave, Voice::Noise];

/// Which voice a std.sound proc acts on (04 §7a ▸ A call on a voice the
/// scene does not own).
#[derive(Clone, Copy, Debug)]
enum Acts {
    On(Voice),
    /// `pulse(which, …)`: pulse one or two by its `Pulse` argument.
    OnPulse,
    /// `tune`, `stop`, `pan`: the voice its first argument names.
    OnNamed,
}

/// std.sound as the program reaches it: its procs that act on a voice, by
/// callable, and where its image's `var`s are.
pub struct SoundModel {
    /// For each typed callable, its name and voice when it is a std.sound
    /// proc that acts on one.
    acts: Vec<Option<(&'static str, Acts)>>,
    stop: CallableId,
    pulse: CallableId,
    tune: CallableId,
    image: usize,
    cells: usize,
    pending: usize,
    fresh: usize,
    master: usize,
    pan: usize,
}

/// The std.sound procs that act on a voice, by name.
fn acts_of(name: &str) -> Option<(&'static str, Acts)> {
    Some(match name {
        "pulse" => ("pulse", Acts::OnPulse),
        "sweep" => ("sweep", Acts::On(Voice::Pulse1)),
        "glide" => ("glide", Acts::On(Voice::Pulse1)),
        "wave" => ("wave", Acts::On(Voice::Wave)),
        "volume" => ("volume", Acts::On(Voice::Wave)),
        "shape" => ("shape", Acts::On(Voice::Wave)),
        "noise" => ("noise", Acts::On(Voice::Noise)),
        "tune" => ("tune", Acts::OnNamed),
        "stop" => ("stop", Acts::OnNamed),
        "pan" => ("pan", Acts::OnNamed),
        _ => return None,
    })
}

impl SoundModel {
    /// std.sound's procs and image, when the program reaches the module.
    pub fn new(model: &Model<'_>) -> Result<Option<Self>, Unsupported> {
        let typed = model.typed;
        let in_sound = |o: &ldh_ir::ast::Origin| {
            model
                .program
                .std_source(o.file)
                .is_some_and(|(m, _)| m == "sound")
        };
        let (mut stop, mut pulse, mut tune) = (None, None, None);
        let acts = typed
            .callables
            .iter()
            .enumerate()
            .map(|(i, c)| {
                if !in_sound(&c.origin) || c.kind != ldh_ir::ast::CallableKind::Proc {
                    return None;
                }
                let a = acts_of(c.name.strip_prefix("sound.").unwrap_or(&c.name))?;
                let id = Some(CallableId(i as u32));
                match a.0 {
                    "stop" => stop = id,
                    "pulse" => pulse = id,
                    "tune" => tune = id,
                    _ => {}
                }
                Some(a)
            })
            .collect();
        let (Some(stop), Some(pulse), Some(tune)) = (stop, pulse, tune) else {
            return Ok(None);
        };
        let var = |name: &str| {
            typed
                .globals
                .iter()
                .position(|g| g.name.strip_prefix("sound.") == Some(name) && in_sound(&g.origin))
                .and_then(|g| model.global_vars[g])
                .ok_or_else(|| Unsupported::new("a std.sound without its image", name.to_owned()))
        };
        Ok(Some(SoundModel {
            acts,
            stop,
            pulse,
            tune,
            image: var("image")?,
            cells: var("cells")?,
            pending: var("pending")?,
            fresh: var("fresh")?,
            master: var("mix_master")?,
            pan: var("mix_pan")?,
        }))
    }

    /// std.sound's `stop(v: Voice)`.
    pub(crate) fn stop(&self) -> CallableId {
        self.stop
    }

    /// std.sound's `pulse(which: Pulse, t: Tone, p: u16)`.
    pub(crate) fn pulse(&self) -> CallableId {
        self.pulse
    }

    /// std.sound's `tune(v: Voice, p: u16)`.
    pub(crate) fn tune(&self) -> CallableId {
        self.tune
    }

    /// `sound.Tone()`: the type of `pulse`'s timbre, every field its
    /// default, as a construction that names none builds it.
    pub(crate) fn default_tone<'a>(&self, model: &Model<'a>, world: &mut World<'a>) -> R<Val> {
        let at = "std.sound's Tone()";
        let param = model.typed.callables[self.pulse.index()]
            .params
            .get(1)
            .ok_or_else(|| Unsupported::new(MISTYPED, at))?;
        let storage = crate::value::Storage::of_type(&param.ty, model.typed, at)?;
        crate::exec::Exec {
            model,
            world,
            owner: crate::memory::OwnerId::Scene,
            label: None,
            running: crate::exec::Running::Trail,
            tear: crate::trail::Opted::default(),
        }
        .start_image(&storage)
    }

    /// The stop for a call of callable `id` whose first argument is
    /// `first`, made in scene `scene`, when it acts on a voice the scene
    /// does not own.
    pub(crate) fn check(
        &self,
        model: &Model<'_>,
        scene: usize,
        id: CallableId,
        first: Option<&Val>,
        at: &str,
    ) -> R<()> {
        let Some(&Some((call, acts))) = self.acts.get(id.index()) else {
            return Ok(());
        };
        let voice = match acts {
            Acts::On(v) => v,
            Acts::OnPulse | Acts::OnNamed => {
                let Some(Val::Num(n)) = first else {
                    return Err(Unsupported::new(MISTYPED, at).into());
                };
                // `Pulse`'s `one` and `two` are indices 0 and 1, as
                // `Voice`'s `pulse1` and `pulse2` are.
                *usize::try_from(n.raw())
                    .ok()
                    .and_then(|i| VOICES.get(i))
                    .ok_or_else(|| Unsupported::new(MISTYPED, at))?
            }
        };
        if owns(model, scene, voice) {
            return Ok(());
        }
        Err(DebugCheck::VoiceNotOwned {
            scene: model.scenes[scene].name.into(),
            voice,
            call,
        }
        .into())
    }
}

/// Whether scene `scene` declares `voice` in its `voices`.
pub(crate) fn owns(model: &Model<'_>, scene: usize, voice: Voice) -> bool {
    model.typed.scenes[scene].settings.iter().any(|s| match s {
        SceneSetting::Voices(None) => true,
        SceneSetting::Voices(Some(vs)) => vs.contains(&voice),
        _ => false,
    })
}

/// At a scene's start, every voice the new scene owns is stopped, and so
/// is every voice the old scene owned and the new one does not; a
/// `seamless` change leaves a voice both own sounding (04 §7a ▸ At a
/// scene's start). The stops are std.sound's own `stop`, made by the
/// runtime, so no ownership check applies, and they publish with the tick
/// that started the scene, under any strike that tick makes after them.
pub(crate) fn scene_start<'a>(
    model: &Model<'a>,
    world: &mut World<'a>,
    old: Option<usize>,
    seamless: bool,
) -> R<()> {
    let Some(s) = model.sound.as_ref() else {
        return Ok(());
    };
    let new = world.scene_index;
    for (i, &v) in VOICES.iter().enumerate() {
        let theirs = old.is_some_and(|o| owns(model, o, v));
        let ours = owns(model, new, v);
        if (ours && !(seamless && theirs)) || (theirs && !ours) {
            let arg = Val::Num(Value::new(i as i64, Scalar::U8));
            crate::call::run_proc(model, world, s.stop, vec![arg], model.scenes[new].name)?;
        }
    }
    Ok(())
}

/// Whether this tick strikes or stops a note: a voice's mark in `pending`
/// saying so (a new wave shape marks a stop). The part stream queues no unit
/// in such a tick (04 §7 ▸ Sprite parts). A tune, a volume or a pan is a
/// register write or two and does not count. The cartridge's `PartsStep`
/// reads the same marks, before the tick's `SoundPublish` moves them to the
/// latch and clears them.
pub fn strikes_or_stops(model: &Model<'_>, world: &World<'_>) -> bool {
    let Some(s) = model.sound.as_ref() else {
        return false;
    };
    let note = |v: &Val| {
        let Val::Num(n) = v else { return false };
        let mark = u8::try_from(n.raw()).ok().and_then(Mark::from_index);
        matches!(mark, Some(Mark::Strike | Mark::Stop))
    };
    match &world.vars[s.pending] {
        Val::Array(marks) => marks.iter().any(note),
        _ => false,
    }
}

/// The tick publishes: its marks and `fresh` move to the hardware layer's
/// latch and are cleared in the image, and the sound step's writes become
/// the record's `sound` (05 ▸ The module; 06 ▸ Trace format ▸ Sound in the
/// trace). Every tick the interpreter runs publishes, since it has no
/// timing model and so no lag frame (04 ▸ 11).
pub(crate) fn publish(model: &Model<'_>, world: &mut World<'_>) -> R<()> {
    world.sound.clear();
    let Some(s) = model.sound.as_ref() else {
        return Ok(());
    };
    let at = "std.sound's image";
    let mut marks = [Mark::Idle; 4];
    if let Val::Array(p) = &mut world.vars[s.pending] {
        for (m, v) in marks.iter_mut().zip(p.iter_mut()) {
            let Val::Num(n) = v else {
                return Err(Unsupported::new(MISTYPED, at).into());
            };
            *m = u8::try_from(n.raw())
                .ok()
                .and_then(Mark::from_index)
                .ok_or_else(|| Unsupported::new(MISTYPED, at))?;
            *n = Value::new(0, n.ty());
        }
    }
    let fresh = match &mut world.vars[s.fresh] {
        Val::Num(n) => {
            let f = n.raw() as u8;
            *n = Value::new(0, n.ty());
            f
        }
        _ => return Err(Unsupported::new(MISTYPED, at).into()),
    };
    let image = Image {
        regs: bytes(&world.vars[s.image], at)?,
        cells: bytes(&world.vars[s.cells], at)?,
        master: byte(&world.vars[s.master], at)?,
        pan: byte(&world.vars[s.pan], at)?,
    };
    let writes = world.sound_step.publish(Latch { marks, fresh }, &image);
    world.sound = writes;
    Ok(())
}

fn byte(v: &Val, at: &str) -> R<u8> {
    match v {
        Val::Num(n) => Ok(n.raw() as u8),
        _ => Err(Unsupported::new(MISTYPED, at).into()),
    }
}

fn bytes<const N: usize>(v: &Val, at: &str) -> R<[u8; N]> {
    let mut out = [0; N];
    let Val::Array(items) = v else {
        return Err(Unsupported::new(MISTYPED, at).into());
    };
    if items.len() != N {
        return Err(Unsupported::new(MISTYPED, at).into());
    }
    for (o, v) in out.iter_mut().zip(items) {
        *o = byte(v, at)?;
    }
    Ok(out)
}
