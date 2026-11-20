//! The sound service's hardware layer (04 §7a; 06 ▸ Interrupts step 5a;
//! patterns.md Errata 48), present when the program reaches std.sound.
//! `SoundPublish`, main code's handoff as each tick publishes, runs the
//! effect player, then moves std.sound's marks and `fresh` into the latch
//! and clears them; `SoundStep`, the VBlank handler's step 5a, writes the
//! marked voices' registers from the image and the mix if it changed,
//! as ldh_target::sound::SoundStep::publish makes them, then clears the
//! latch. The wave voice's samples (`shape`'s load and the heal) are not
//! built: no program reaching the ROM can mark the wave, since the
//! lowering refuses a scene's `voices` and only the effect player, which
//! plays pulse two, calls std.sound there.

use ldh_ir::lir::{Program, Sound};

use crate::asm::{Asm, hex};

/// Each voice's run of the image: its first byte, its length and its
/// first register's low byte (pulse one NR10, pulse two NR21, the wave
/// NR30, the noise NR41), ldh_target::sound's `VOICES`.
const VOICES: [(u16, u16, u8); 4] = [(0, 5, 0x10), (5, 4, 0x16), (9, 5, 0x1A), (14, 4, 0x20)];

/// std.sound's `Pending` members.
const TUNE: u8 = 1;
const STRIKE: u8 = 2;
const STOP: u8 = 3;
/// std.sound's `FRESH_MIX`.
const FRESH_MIX: u8 = 2;

/// The start bit a strike adds to its last byte, kept out of the image.
const START: u8 = 0x80;
/// The envelope a stop writes: level 0, way up, which keeps the DAC on.
const SILENT_ENV: u8 = 0x08;

/// The bytes of voice `v`'s run a tune writes: the sweep or the volume
/// first, then the period's two (none for the noise).
fn tuned(v: usize) -> &'static [u16] {
    match v {
        0 => &[0, 3, 4],
        1 => &[2, 3],
        2 => &[2, 3, 4],
        _ => &[],
    }
}

/// `DEF SOUND`, which the runtime's step 5a and handoff test.
pub(crate) fn constants(a: &mut Asm, p: &Program) {
    if p.sound.is_some() {
        a.op("DEF SOUND EQU 1");
    }
    if timed(p) {
        a.op("DEF TIMER EQU 1");
    }
}

/// Whether the timer paces the sound while the LCD is off (timer.asm): a
/// program with sound and a write queue, the only one whose LCD goes off
/// after start-up.
pub(crate) fn timed(p: &Program) -> bool {
    p.sound.is_some() && p.queue.is_some()
}

/// timer.asm, embedded where [`timed`].
pub(crate) const TIMER: &str = include_str!("timer.asm");

/// The handoff and the sound step, and the latch in HRAM.
pub(crate) fn code(a: &mut Asm, p: &Program, file: &str) {
    let Some(s) = &p.sound else { return };
    a.section(file, 1, "sound latch", "HRAM");
    a.label("hSndLatch:");
    a.op("ds 4");
    a.label("hSndFresh:");
    a.op("db");
    a.label("hSndSet:");
    a.op("db");
    a.section(file, 1, "sound", "ROM0");
    init(a, s);
    publish(a, p, s);
    step(a, s);
}

/// `SoundInit`, at start-up once the state has its start values: the
/// mix as std.sound's image starts it (the boot ROM leaves its own).
fn init(a: &mut Asm, s: &Sound) {
    a.label("SoundInit");
    a.op(format!("ld a, [{}]", hex(s.master)));
    a.op("ldh [$FF24], a");
    a.op(format!("ld a, [{}]", hex(s.pan)));
    a.op("ldh [$FF25], a");
    a.op("ret");
}

/// `SoundPublish`: the effect player, then each voice's mark into the
/// latch where it has one (a latch the step has not yet taken keeps the
/// marks this tick leaves idle), `fresh` ORed in, both cleared in the
/// image; interrupts off throughout, so the step never sees half of it.
fn publish(a: &mut Asm, p: &Program, s: &Sound) {
    a.label("SoundPublish");
    if let Some(r) = s.effects {
        // The main loop calls this, outside any scene's code, so a banked
        // effect player is reached through its trampoline (patterns.md
        // Errata 100).
        a.op(format!("call {}", crate::banks::routine_target(a, p, r)));
    }
    a.op("di");
    for v in 0..4u16 {
        let keep = a.fresh();
        a.op(format!("ld a, [{}]", hex(s.pending + v)));
        a.op("and a");
        a.op(format!("jr z, {keep}"));
        a.op(format!("ldh [hSndLatch + {v}], a"));
        a.op("xor a");
        a.op(format!("ld [{}], a", hex(s.pending + v)));
        a.label(&keep);
    }
    a.op(format!("ld a, [{}]", hex(s.fresh)));
    a.op("ld b, a");
    a.op("ldh a, [hSndFresh]");
    a.op("or b");
    a.op("ldh [hSndFresh], a");
    a.op("xor a");
    a.op(format!("ld [{}], a", hex(s.fresh)));
    a.op("inc a");
    a.op("ldh [hSndSet], a");
    if timed(p) {
        // With the LCD off, interrupts stay off until Publish's `ei`, past
        // the tick's boundary, so the timer's step never takes this latch
        // inside the tick that made it (timer.asm).
        a.op("ldh a, [hLcdOff]");
        a.op("and a");
        a.op("ret nz");
    }
    a.op("ei");
    a.op("ret");
}

/// `SoundStep`: with a latch set, each marked voice in voice order, then
/// the mix, then the latch cleared. It uses `A` alone, which the VBlank
/// handler saves. `SoundStepEnd` bounds its code, the writer the oracle
/// reads the audio log by (`$sound`).
fn step(a: &mut Asm, s: &Sound) {
    a.label("SoundStep");
    a.op("ldh a, [hSndSet]");
    a.op("and a");
    a.op("ret z");
    for (v, &(first, len, reg)) in VOICES.iter().enumerate() {
        let image = |i: u16| hex(s.image + first + i);
        let register = |i: u16| format!("$FF{:02X}", u16::from(reg) + i);
        let (not_strike, not_tune, next) = (a.fresh(), a.fresh(), a.fresh());
        a.op(format!("ldh a, [hSndLatch + {v}]"));
        a.op(format!("cp {STRIKE}"));
        a.op(format!("jr nz, {not_strike}"));
        for i in 0..len {
            a.op(format!("ld a, [{}]", image(i)));
            if i + 1 == len {
                a.op(format!("or ${START:02X}"));
            }
            a.op(format!("ldh [{}], a", register(i)));
        }
        a.op(format!("jr {next}"));
        a.label(&not_strike);
        a.op(format!("cp {TUNE}"));
        a.op(format!("jr nz, {not_tune}"));
        for &i in tuned(v) {
            a.op(format!("ld a, [{}]", image(i)));
            a.op(format!("ldh [{}], a", register(i)));
        }
        a.op(format!("jr {next}"));
        a.label(&not_tune);
        a.op(format!("cp {STOP}"));
        a.op(format!("jr nz, {next}"));
        if v == 2 {
            // The wave's volume to 0, then a length of 1/256 s, which idles
            // the voice within the tick; no start bit.
            a.op("xor a");
            a.op(format!("ldh [{}], a", register(2)));
            a.op("ld a, $FF");
            a.op("ldh [$FF1B], a");
            a.op(format!("ld a, [{}]", image(4)));
            a.op("or $40");
            a.op(format!("ldh [{}], a", register(4)));
        } else {
            // Restarted silent: the envelope, then the start bit alone.
            let env = if v == 0 { 2 } else { 1 };
            a.op(format!("ld a, ${SILENT_ENV:02X}"));
            a.op(format!("ldh [{}], a", register(env)));
            a.op(format!("ld a, ${START:02X}"));
            a.op(format!("ldh [{}], a", register(len - 1)));
        }
        a.label(&next);
    }
    let mixed = a.fresh();
    a.op("ldh a, [hSndFresh]");
    a.op(format!("and {FRESH_MIX}"));
    a.op(format!("jr z, {mixed}"));
    a.op(format!("ld a, [{}]", hex(s.master)));
    a.op("ldh [$FF24], a");
    a.op(format!("ld a, [{}]", hex(s.pan)));
    a.op("ldh [$FF25], a");
    a.label(&mixed);
    a.op("xor a");
    for i in 0..4 {
        a.op(format!("ldh [hSndLatch + {i}], a"));
    }
    a.op("ldh [hSndFresh], a");
    a.op("ldh [hSndSet], a");
    a.op("ret");
    a.label("SoundStepEnd");
    a.op("nop");
}
