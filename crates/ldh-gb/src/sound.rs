//! The sound service's hardware layer (04 §7a; 06 ▸ Interrupts step 5a;
//! patterns.md Errata 48), present when the program reaches std.sound.
//! `SoundPublish`, main code's handoff as each tick publishes, runs the
//! effect player, then moves std.sound's marks and `fresh` into the latch
//! and clears them; `SoundStep`, the VBlank handler's step 5a, writes the
//! marked voices' registers from the image and the mix if it changed,
//! as ldh_target::sound::SoundStep::publish makes them, then clears the
//! latch. Where a scene owns the wave (`Sound::wave`, the only way a
//! program reaches it), the step also keeps the wave's account as the
//! model does (patterns.md Errata 109): a shape waiting for the wave's
//! next strike, loaded then; the samples suspect after a strike over a
//! sounding note, healed once the voice idles; and the idle account, in
//! published ticks. `scene_start` calls the scene-start stops
//! (patterns.md Errata 108) at every scene start.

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

/// std.sound's `FRESH_SHAPE`.
const FRESH_SHAPE: u8 = 1;
/// `hSndWaveFlags`' bits: a shape waits for the wave's next strike, the
/// samples may be damaged, a shape has been loaded since power-on.
const WAITING: u8 = 1;
const DAMAGED: u8 = 2;
const LOADED: u8 = 4;
/// `hSndWave`, the wave's account: 0 idle, `RINGS` sounding with no
/// length, else idle after that many more publications (at most 61).
const RINGS: u8 = 0xFF;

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
/// program with sound or a song and a write queue, the only one whose LCD
/// goes off after start-up.
pub(crate) fn timed(p: &Program) -> bool {
    (p.sound.is_some() || crate::music::any(p)) && p.queue.is_some()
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
    if s.wave {
        a.label("hSndWave:");
        a.op("db");
        a.label("hSndWaveFlags:");
        a.op("db");
    }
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
/// image, then `hSndSet`, one store, which hands the latch to the step.
/// A tick's latch must not be stepped before its wTicks write, where the
/// oracle files each tick's sound, nor before its frame on hardware (04
/// §7a). With a write queue that store is here, before that write, and
/// the VBlank steps a latch only beside a published frame; without one
/// MainLoop's tick end makes it, after the write (06 ▸ VBlank handler,
/// Revision 1029).
///
/// The step never sees half of it. With `hSndSet` clear the step takes
/// nothing, and the copy runs before it is set, so with interrupts on: an interrupts-off window here held a raster band's
/// HBlank handler past its line (review rv196 F4, 55 to 85 M against a
/// 22 M HBlank). Only a latch the step has not yet taken, or a copy with
/// the display off, where the timer steps (timer.asm), runs with
/// interrupts off, as before: a step between the test and the merge has
/// emptied the latch, and merging into an empty latch is a fresh copy.
/// With the display on a latch is always taken by then, since the VBlank
/// that lets the next tick start runs the step before main code resumes
/// (runtime.asm ▸ MainLoop).
fn publish(a: &mut Asm, p: &Program, s: &Sound) {
    a.label("SoundPublish");
    if let Some(r) = s.effects {
        // The main loop calls this, outside any scene's code, so a banked
        // effect player is reached through its trampoline (patterns.md
        // Errata 100).
        a.op(format!("call {}", crate::banks::routine_target(a, p, r)));
    }
    let (copy, shut) = (a.fresh(), a.fresh());
    a.op("ldh a, [hSndSet]");
    if timed(p) {
        a.op("ld b, a");
        a.op("ldh a, [hLcdOff]");
        a.op("or b");
    } else {
        a.op("and a");
    }
    a.op(format!("jr nz, {shut}"));
    a.label(&copy);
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
    if p.queue.is_some() {
        // Before the tick's wTicks write, but the VBlank steps a latch
        // only beside a published frame (runtime.asm ▸ VBlank).
        a.op("inc a");
        a.op("ldh [hSndSet], a");
    }
    // A display turned off during an open copy (a cut's VBlank step 1,
    // after the test above) returns with interrupts on: the timer that
    // step started first overflows 68 counts later, about 16.6 ms, long
    // past the tick's boundary.
    a.op("ret");
    a.label(&shut);
    a.op("di");
    a.op(format!("call {copy}"));
    if timed(p) {
        // With the LCD off, interrupts stay off until Publish turns them
        // on, past the tick's boundary, so the timer's step never takes
        // this latch inside the tick that made it (timer.asm).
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
    if s.wave {
        wave_publish(a);
    }
    for (v, &(first, len, reg)) in VOICES.iter().enumerate() {
        let wave = s.wave && v == 2;
        if wave {
            heal(a);
        }
        let image = |i: u16| hex(s.image + first + i);
        let register = |i: u16| format!("$FF{:02X}", u16::from(reg) + i);
        let (not_strike, not_tune, next) = (a.fresh(), a.fresh(), a.fresh());
        a.op(format!("ldh a, [hSndLatch + {v}]"));
        a.op(format!("cp {STRIKE}"));
        a.op(format!("jr nz, {not_strike}"));
        if wave {
            wave_strike(a);
        }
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
            if s.wave {
                // A sounding wave idles by the next publication.
                a.op("ldh a, [hSndWave]");
                a.op("and a");
                a.op(format!("jr z, {next}"));
                a.op("ld a, 1");
                a.op("ldh [hSndWave], a");
            }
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
    if s.wave {
        samples(a, s);
        struck(a, s);
    }
    a.label("SoundStepEnd");
    a.op("nop");
}

/// At a scene start, once `wScene` holds the new scene: the scene-start
/// stops, where a scene owns a voice. The new scene's bank is mapped by
/// then, so a banked stops routine is reached through its trampoline, as
/// SoundPublish reaches the effect player (patterns.md Errata 151).
pub(crate) fn scene_start(a: &mut Asm, p: &Program) {
    if let Some(r) = p.sound.as_ref().and_then(|s| s.voices) {
        a.op(format!("call {}", crate::banks::routine_target(a, p, r)));
    }
}

/// A publication's start: a fresh shape waits for the wave's next
/// strike, and the account counts one more publication.
fn wave_publish(a: &mut Asm) {
    let (fresh, counted) = (a.fresh(), a.fresh());
    a.op("ldh a, [hSndFresh]");
    a.op(format!("and {FRESH_SHAPE}"));
    a.op(format!("jr z, {fresh}"));
    a.op("ldh a, [hSndWaveFlags]");
    a.op(format!("or {WAITING}"));
    a.op("ldh [hSndWaveFlags], a");
    a.label(&fresh);
    a.op("ldh a, [hSndWave]");
    a.op("and a");
    a.op(format!("jr z, {counted}"));
    a.op("inc a");
    a.op(format!("jr z, {counted}"));
    a.op("sub 2");
    a.op("ldh [hSndWave], a");
    a.label(&counted);
}

/// In the wave's place, before its mark: idle, with damaged samples, a
/// shape loaded once and none waiting, the samples are written again.
fn heal(a: &mut Asm) {
    let whole = a.fresh();
    a.op("ldh a, [hSndWave]");
    a.op("and a");
    a.op(format!("jr nz, {whole}"));
    a.op("ldh a, [hSndWaveFlags]");
    a.op(format!("and {}", WAITING | DAMAGED | LOADED));
    a.op(format!("cp {}", DAMAGED | LOADED));
    a.op(format!("jr nz, {whole}"));
    a.op("call SoundSamples");
    a.op("ldh a, [hSndWaveFlags]");
    a.op(format!("and ${:02X}", !DAMAGED));
    a.op("ldh [hSndWaveFlags], a");
    a.label(&whole);
}

/// A wave strike, before its run's bytes: a waiting shape is loaded (a
/// sounding voice's DAC off around it, which idles it); else a strike
/// over a sounding note leaves the samples suspect. Then the account
/// starts from the struck note's length.
fn wave_strike(a: &mut Asm) {
    let (unwaited, idle, account) = (a.fresh(), a.fresh(), a.fresh());
    a.op("ldh a, [hSndWaveFlags]");
    a.op(format!("and {WAITING}"));
    a.op(format!("jr z, {unwaited}"));
    a.op("ldh a, [hSndWaveFlags]");
    a.op(format!("and ${:02X}", !(WAITING | DAMAGED)));
    a.op(format!("or {LOADED}"));
    a.op("ldh [hSndWaveFlags], a");
    a.op("ldh a, [hSndWave]");
    a.op("and a");
    a.op(format!("jr z, {idle}"));
    a.op("xor a");
    a.op("ldh [$FF1A], a");
    a.op("call SoundSamples");
    a.op(format!("ld a, ${START:02X}"));
    a.op("ldh [$FF1A], a");
    a.op(format!("jr {account}"));
    a.label(&idle);
    a.op("call SoundSamples");
    a.op(format!("jr {account}"));
    a.label(&unwaited);
    a.op("ldh a, [hSndWave]");
    a.op("and a");
    a.op(format!("jr z, {account}"));
    a.op("ldh a, [hSndWaveFlags]");
    a.op(format!("or {DAMAGED}"));
    a.op("ldh [hSndWaveFlags], a");
    a.label(&account);
    a.op("call SoundStruck");
}

/// `SoundSamples`: `cells`' 16 bytes into the wave's RAM; `A` alone.
fn samples(a: &mut Asm, s: &Sound) {
    a.label("SoundSamples");
    for i in 0..16u16 {
        a.op(format!("ld a, [{}]", hex(s.cells + i)));
        a.op(format!("ldh [$FF{:02X}], a", 0x30 + i));
    }
    a.op("ret");
}

/// `SoundStruck`: the account for a note struck with the image's wave
/// bytes, as ldh_target::sound's `Wave::struck`: with its length bit off
/// it rings; else a length L = 256 − NR31 (L = 1 counting as 256) is idle
/// ceil((L + 1) × 15 / 64) publications on. Keeps every register but `A`.
fn struck(a: &mut Asm, s: &Sound) {
    let (timed, nonzero, set) = (a.fresh(), a.fresh(), a.fresh());
    a.label("SoundStruck");
    a.op(format!("ld a, [{}]", hex(s.image + 13)));
    a.op("and $40");
    a.op(format!("jr nz, {timed}"));
    a.op(format!("ld a, ${RINGS:02X}"));
    a.op(format!("jr {set}"));
    a.label(&timed);
    a.op("push hl");
    a.op("push bc");
    // L − 1 = 255 − NR31; L = 1 (NR31 = 255) counts as 256.
    a.op(format!("ld a, [{}]", hex(s.image + 10)));
    a.op("cpl");
    a.op("and a");
    a.op(format!("jr nz, {nonzero}"));
    a.op("dec a");
    a.label(&nonzero);
    // HL = L + 1, then 15 × it + 63, then shifted right 6 by taking the
    // high byte of it shifted left 2 (at most 3,918, so nothing is lost).
    a.op("ld l, a");
    a.op("ld h, 0");
    a.op("inc hl");
    a.op("inc hl");
    a.op("ld b, h");
    a.op("ld c, l");
    for _ in 0..4 {
        a.op("add hl, hl");
    }
    a.op("ld a, l");
    a.op("sub c");
    a.op("ld l, a");
    a.op("ld a, h");
    a.op("sbc b");
    a.op("ld h, a");
    a.op("ld bc, 63");
    a.op("add hl, bc");
    a.op("add hl, hl");
    a.op("add hl, hl");
    a.op("ld a, h");
    a.op("pop bc");
    a.op("pop hl");
    a.label(&set);
    a.op("ldh [hSndWave], a");
    a.op("ret");
}
