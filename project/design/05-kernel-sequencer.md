# LoadHigh: the sound service and the sequencer kernel, `std.sound` and `std.sequencer`

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md), under [05-runtime-kernels.md](05-runtime-kernels.md) ▸ Kernels. Written 2026-11-10 (leaf `5vUXyz`) for the example-games test (leaf `TLRpK3`), on the model of [05-kernel-shmup.md](05-kernel-shmup.md) and, for a surface that is still a proposal, [05-kernel-draw.md](05-kernel-draw.md). Revised the same day (leaf `9BWfvG`) when the example changed from a hex tracker to a band of creatures.

**Status: the sound service and the kernel's five questions are ruled, and the bodies follow all five.** Ben ruled questions 86 to 90 on 2026-11-10 (rulings ▸ Thirty-sixth round 25 to 29). The fifth named the kernel `std.sequencer`; it was `std.tracker`, and this file `05-kernel-tracker.md`, until Revision 4. Ben ruled how a program plays the sound channels, who owns a voice, and what an effect is (questions 74, 75 and 77; rulings ▸ Thirty-fourth round 9, Thirty-fifth round 1). He then ruled that the music example is not a hex tracker but a band of creatures a child plays in (rulings ▸ Thirty-fourth round 10, Thirty-fifth round 5, Thirty-sixth round; [the interface](../2026-11-10-music-app-interface.md)), and `std.sequencer` below is redesigned for that. Since Revision 7 the sound service is in parts 02 to 09 (04 §7a is normative; ▸ Where it lands lists what each part gained). The bodies below parse and their names resolve today (▸ What was checked; a clean `ldh check` does not yet prove typing, gotchas 2026-11-10); the one new piece of syntax, the scene declaration `voices`, parses since Revision 7. **Revision 5 (2026-11-10, leaf `WjOBei`):** the example is now the app's four scenes, Stage, Chooser, Flair and Options, changed with `goto … seamless fade 4`, and its four row sprites have parts that `wear` sets after `dress` (rulings ▸ Thirty-seventh round; 04 §7); both pieces of syntax parse and check.

Evidence markers are the design set's: **[V]** verified against a named source, **[I]** inference with the arithmetic shown, **[R]** recollection.

**What this part holds.**

| piece | what it is | new language? |
|---|---|---|
| `std.sound` | the sound service: a program strikes, tunes and stops the machine's four voices in typed terms | no: a `std` module in LoadHigh, with one step in the hardware layer |
| `voices` | a scene declaration naming the voices the program plays itself, directly and continuously, in that scene; music and effects keep the rest | **yes**: one scene declaration (question 75, ruled; 02 ▸ Revision 27) |
| effects | what `play` is underneath: a tiny song on the voices it needs, which it holds for its length | no new syntax here; the `sfx` format is 09's |
| `std.sequencer` | a step sequencer for a program that makes music as it runs: the song (patterns of notes in a scale), the play engine, playing a note in, a pattern's flair, and what a screen needs to know | no |

The music app is an original small program: a band of four creatures, one a voice, whose bars you play in and loop. It copies no existing program's screens, names or look.

## The sound service

The Game Boy has four **voices**: two pulse voices (the first with a pitch sweep), a wave voice that plays a 32-sample shape, and a noise voice. Today a program reaches them only through `play` and `music` (05 ▸ Audio glue). `std.sound` lets a program play them itself.

**Three verbs.** A program **strikes** a voice (starts a note with a timbre and a pitch), **tunes** it (moves the pitch of the note that is sounding), and **stops** it. Everything else is a setting that a strike carries.

| call | does |
|---|---|
| `sound.pulse(which, tone, pitch)` | strikes pulse `.one` or `.two` with a `Tone`: duty, envelope, length |
| `sound.sweep(s)` | sets pulse one's pitch sweep; it stays until changed and is heard from the next strike or tune |
| `sound.glide(tone, pitch, sweep, after)` | strikes pulse one sliding into `pitch` on its sweep, started as many sweep steps away as the sweep makes in `after` ticks; the caller then stops the sweep (pace 0, the same way) and tunes to the pitch (Revision 36) |
| `sound.wave(level, pitch, length)` | strikes the wave voice at one of four volumes |
| `sound.volume(level)` | changes the wave voice's volume now, without a new note (Revision 36) |
| `sound.shape(samples)` | loads the wave voice's 32 samples, each 0 to 15; the wave voice is silent until its next strike |
| `sound.noise(kind, env, rate, length)` | strikes the noise voice: `.long` or `.short` sequence, an envelope, and a rate from 0 (a slow crackle) to 59 (a hiss) |
| `sound.tune(voice, pitch)` | moves a sounding note's pitch without restarting it (pulse and wave) |
| `sound.stop(voice)` | silences a voice; its DAC stays on (Revision 36) |
| `sound.pan(voice, to)` | sends a voice `.left`, `.right`, to `.both` or to neither (`.off`) |
| `sound.master(left, right)` | the two output volumes, 0 to 7 |
| `sound.pitch(note, fine)` | a `fn`: the pitch of semitone `note`, raised by `fine` 256ths of a semitone |

**The terms are the author's, not the machine's**, as `raster` targets are `scroll.x` and not `scx` (04 §7 ▸ Raster bands, Revision 4). There is no register name and no magic number in the surface:

- **A pitch is a `u16` in 256ths of a semitone.** 0 is C1 (32.7 Hz); `sound.pitch(36)` is C4, middle C. The same pitch sounds the same note on every voice that has one [I: the wave voice plays an octave below a pulse voice given the same period, `gbcli help music` [V]; the service reads its table twelve semitones apart for the two, ▸ The module]. A pulse voice reaches C2 to C8 and the wave voice C1 to C7; a pitch outside a voice's range takes the nearest it has. A change of volume needs a new strike: the hardware latches the envelope when a note starts [R: Pan Docs ▸ Audio Registers ▸ NR12]. The wave voice has no envelope, and its volume changes at once (`sound.volume`).
- **An envelope is a record**, `Env(level: 12, way: .down, pace: 3)`: a starting level 0 to 15, a direction, and a pace, one step every pace/64 of a second, with pace 0 holding the level [V `gbcli help music` ▸ envelope].
- **A length is 256ths of a second**, 1 to 64 (the wave voice 1 to 255), after which the hardware silences the note by itself; 0 lets it ring [V `gbcli help music` ▸ length]. It is the one timing finer than a tick the service offers, and it is how a hat or a click is made shorter than a frame.
- **Duty, direction, volume, noise kind and pan are enums.**

A second target keeps the calls and changes the profile: the NES has two pulse voices with duty, envelope and sweep, a triangle with no shape or volume, and noise with a short mode [R], so there `Voice` has other members and `sound.shape` is D-TARGET-ONLY.

**Sound is published with the frame.** A call does not write a sound register. It writes the **image**: 18 bytes holding what each voice's registers should next be, with a mark for each voice saying whether it is to be struck, tuned or stopped. When the tick publishes its frame (04 §7 ▸ Commit groups), the marks are handed to the hardware layer, and the VBlank handler's **sound step** writes the registers of the marked voices and nothing else. This is what the display already does with its register shadows, and it buys the same three things:

1. **One tick, one sound.** However many calls a tick makes on a voice, the last strike or stop wins and a tune after either changes its pitch only (04 §7a, Revision 32), so a tick writes each voice at most once: 37 register bytes at the very most (▸ Cost).
2. **Steady time.** Every write lands a few hundred M-cycles into VBlank, whatever the tick's logic cost. A write made at the statement would land anywhere in the frame, and a note's start would wander by up to a frame as the program's load changed.
3. **Something to compare.** The image is ordinary `var`s, so both executors hold it, and the sound step is a few lines whose Rust model lists the writes a tick should make (▸ Timing and the oracle).

**It is a `std` module, not built-ins.** Everything a call does is arithmetic into the image, which LoadHigh already says exactly, and which the interpreter and the ROM then run from one source (rulings ▸ 2: only the hardware layer is written twice). The hardware layer gains one small routine, the sound step, with its model. `std.sound` is a runtime service like the camera, so it holds state; it is not a kernel. The alternatives are in [question 74](11-open-questions.md).

## Who owns a voice

Three things want the voices: the program through `std.sound`, `play` and `music`. hUGEDriver, which plays `music`, writes every voice it has not been told to leave alone, on every tick [V `crates/build/data/hUGEDriver/hUGEDriver.asm` in gbcli, `hUGE_dosound`]. So the rule has to be known before a note sounds.

> **Revision 7 (2026-11-10, leaf `5vUXyz`; questions 74, 75 and 77 applied).** The rules of this section, of ▸ The sound service and of ▸ Effects are normative in [04-semantics.md](04-semantics.md) §7a: the declaration `voices NAME, …` or `voices all` in a scene's body (02 ▸ Revision 27), the order program, then effects, then music, the interpreter's stop for a call on a voice the scene does not own (D-VOICE-NOT-OWNED), D-VOICES-UNDECLARED, and what a scene's start stops. They were stated here, and this section keeps the reasoning and the evidence. Where the two differ, 04 wins.

The declaration is for a program that plays a voice directly and continuously: the music app, an engine note (rulings ▸ Thirty-fifth round 1). Like `sprites cycle` it is a fixed fact about the scene, so the checker, `ldh budget` and the runtime all know it without running anything. A scene's start leaves the music to pick a voice up again at its next note that names an instrument because the driver skips a muted channel's instrument writes [V `hUGEDriver.asm` `checkMute 0, .do_setvol1`], so nothing restores them sooner.

**No driver in a program that needs none.** hUGEDriver is linked only when the program declares a `song`. The music app declares none and owns all four voices, so it carries neither the driver's 100 bytes of RAM [V 06 ▸ Memory layout] nor its tick of 357 to 1,287 M-cycles [V [S3(c)(d)](../2026-11-07-spike-s3cd-stat.md) ▸ audio]. Nothing has to be said to get this.

**How the driver is told** [V, all in `hUGEDriver.asm` at the commit gbcli vendors]. The driver keeps a mask, `_hUGE_mute_mask`, one bit a channel, and its routines that write a channel's registers test the bit first and return: "muted channels are left entirely alone by the driver, so that you can repurpose them". `hUGE_init` zeroes the mask, so the runtime writes it again after every `music NAME`, before the driver's next tick, with the bits of any running effect's voices as well as the scene's (04 §7a, Revision 32). It writes the byte itself, and does not call `hUGE_mute_channel`, because that routine also cuts the channel's note, which would silence a note the program is sounding. gbcli's rhythm example runs this way, with its effects on a muted channel and the audio log showing that only its own routine writes that channel's registers [V `examples/rhythm/README.md` ▸ "The effects are on channel 2 alone"].

**Two settings are shared, and the last writer wins:** the master volume and the pan. A song's effects 5 and 8 write those whole registers [V `fx_set_master_volume`, `fx_set_pan`], so a song that uses them undoes `sound.master` and `sound.pan`; W-SONG-SETS-MIX says so when a scene with `voices` plays such a song.

**Why a declaration and not a claim at run time.** A claim (`sound.claim(.pulse2)`, later `sound.release`) is more flexible, but then nothing is known statically: the checker cannot say an effect will be silent, `ldh budget` cannot say whether the driver's tick is in a scene's cost, and a claim made on one path and not another is a bug found only by ear. Every use so far is a fixed fact about a screen: a tracker owns everything, a rhythm game keeps one voice for its hit sounds in the play scene, a racer keeps one for its engine, a sound toy owns all four. The options are [question 75](11-open-questions.md).

**What the service does not reach.** Digitized sound (`sample`, in the catalog) feeds the wave voice thousands of times a second from an interrupt of its own. `voices wave` is the ownership it would need; the feeding is hardware-layer work this part does not design.

## Effects

**An effect is a tiny song** (rulings ▸ Thirty-fourth round 9, Thirty-fifth round 1). Ben's example is a coin: "three rapid notes, on different voices, with different properties." So an `sfx` is a short list of strikes, each with a time in ticks from the effect's start, a voice, and what `std.sound` would be given for it. It may use several voices and many notes.

What an effect does (it starts with the next published frame, holds the voices it uses for its length, lets the music keep its time, goes through the same image, and is dropped on a voice the scene owns) is normative in 04 §7a ▸ Effects since Revision 7, and two effects at once are still the integrator's, not ruled. The player drops a strike on an owned voice before it makes the call, which is why the interpreter's stop (▸ Who owns a voice) is the program's alone.

This replaces the first version's "an effect borrows one voice". What the `sfx` text looks like is 09's (▸ Where it lands), and who reads it is [question 109](11-open-questions.md).

## Timing and the oracle

**A sound call takes effect at the next frame the tick publishes.** The handler's order gains one step: after it has applied a published frame and enabled interrupts, it runs the sound step, then the music driver's tick (06 ▸ VBlank handler). The step runs only for a tick that published, so:

- **A lag frame delays the program's sound with its picture.** The music does not wait, since the driver ticks every frame.
- **Ticks do not run inside a `cut`**, so a program that sequences sound stalls for the cut's two to four frames (04 §7), though a sounding note rings on. A scene start is a cut unless it is `goto X seamless`. **The music app's band view and creature view are one scene, modes redrawn a few rows a tick under the write budget; its other three screens are scenes reached with `goto … seamless fade N`, which brings their tiles in while ticks run (04 §7 ▸ Tile data under `seamless`; question 91, ruled).** The song and the player are top-level `var`s, so they live through the change, and each scene steps the player from its own `every frame`.

  > **Corrected 2026-11-10 (spike S13, [finding](../2026-11-10-spike-s13-tile-census.md)).** This said the whole app is one scene whose screens are modes. Its five screens need about 700 background tiles and one scene has 256; the two views named above fit, at 163.
- **A note starts within about 1.2 ms of the same point in every frame** [I: the handler's work before the sound step varies by at most 1,295 M-cycles, measured for its whole body in [S3(c)(d)](../2026-11-07-spike-s3cd-stat.md) ▸ 5, and an M-cycle is 0.954 µs]. A frame is 16.74 ms.

**A tick-rate sequencer is good enough, and this part does not design sub-tick timing.** A tick is 1/59.73 s [I: 4,194,304 ÷ 70,224 = 59.7275 Hz; [V] 06 ▸ The target seam]. With four steps to a beat, s ticks a step is 895.9 ÷ s beats a minute [I: 59.7275 × 60 ÷ 4]:

| ticks a step | 5 | 6 | 7 | 8 |
|---|---|---|---|---|
| beats a minute | 179.2 | 149.3 | 128.0 | 112.0 |

Those jumps are too wide, and the cure is steps of unequal length. `std.sequencer` keeps a step's length in 256ths of a tick and carries the remainder from step to step (▸ The kernel, `TICKS`): at 120 beats a minute a step is 7.46 ticks, played as sevens and eights, and the beat does not drift. (This part's first version got the same result from a "groove", a list of tick counts the user typed; Revision 2 replaced it with a tempo.) The price is that single steps differ by one tick, 16.7 ms. That is the grid every once-a-frame music driver has, hUGEDriver with its timer off included [V `gbcli help music` ▸ `timer off | timer on D`].

Finer timing would mean running the player from the timer interrupt, outside the tick. Then the interpreter, which has no timing model (04 §11), could not say when a note starts, and the oracle would have nothing to compare. **Recommend: stay on the tick.** If a later program needs a tempo the grid cannot give, the place to look is the tick's own rate, not a second clock.

**What is compared.**

1. **The image, as state.** `std.sound`'s `var`s are in the trace's `vars` like any others, read at each tick boundary. The handoff at publication clears the marks on both sides, so the two agree whenever the compiler is right. This is the ordinary oracle; it needs nothing new.
2. **The writes, against gbcli's audio log.** The sound step's Rust model turns a tick's marks and image into the list of register writes it must make, and the trace gains `sound: [[addr, value], …]` for a tick that published any. On the ROM side `gbcli run --audio-log --json` gives every sound-register write with its `frame`, `ly`, writer `pc`, `addr` and `value` [V `crates/gbcli/tests/cli/golden/audio.json.txt`]. The oracle keeps the rows whose writer is the sound step, groups them by frame, and compares the groups in order with the trace's. S3(d) compared the driver's writes the same way, as (frame offset, register, value) over 590 frames [V]. Filtering by writer is what separates the program's writes from the driver's; gbcli's `--audio-summary` already names writers by symbol [V rhythm README].
3. **Not compared: samples.** Whether the registers make the right sound is the emulator's business and gbcli's (`--wav`, `--piano`), as 05 ▸ Audio glue already says of effects and songs.

**The interpreter** runs `std.sound` as it runs any LoadHigh, so it holds the image; it makes no sound. A player that wants to hear a program without building it can feed the trace's `sound` writes to any Game Boy sound model, since they are the real register writes; that is tooling, and not designed here.

## What it looks like in a program

The music app as four scenes (rulings ▸ Thirty-seventh round 1; 04 §7 ▸ Tile data under `seamless`): **Stage**, the band view and the creature view, which are one scene with two modes; **Chooser**, who plays the picked row; **Flair**, the pattern's hat and trick for the picked row; and **Options**, the song's key and tempo. Select walks Stage, Chooser, Flair, Options and back to Stage, and B leaves any of the other three for Stage; the real app's buttons are the [interface](../2026-11-10-music-app-interface.md)'s. Every change is `goto … seamless fade 4`, so ticks never stop and each scene steps the song from its own `every frame` (`run`). The four rows are four sprites, each with three parts (04 §7 ▸ Sprite parts): who stands there, the hat and the trick's accessory. After `dress` changes a pattern's flair, and whenever the pattern shown turns, `wear` sets the row's parts from the pattern. Every scene declares `voices all`, since each plays all four voices itself: the four screens step the song, and Begin's `rewind` stops every voice (04 §7a: a `std.sound` call on a voice the scene does not own stops the interpreter). (**Revision 7 (2026-11-10, leaf `5vUXyz`):** the declaration was a comment in Stage alone, since it did not parse; the other four scenes lacked it, and Begin's `rewind`, which calls `halt` and so `sound.stop` on each voice, would have stopped the interpreter.)

```ldh
use std.sound
use std.sequencer

// A row of the band: who stands there, the hat (the wave's shape) and the trick's accessory,
// each a part drawn over both poses.
sprite lead 32x32 from "lead.png" (rest, sing)
  part who (froggy, amelia, sophia, breadcat, huggy, zoey)
  part hat from "lead-hats.png" (eighth, quarter, half)
  part trick from "lead-tricks.png" (plain, shades, phones, bowtie, feather, patch)
sprite harmony 32x32 from "harmony.png" (rest, sing)
  part who (froggy, amelia, sophia, breadcat, huggy, zoey)
  part hat from "harmony-hats.png" (eighth, quarter, half)
  part trick from "harmony-tricks.png" (plain, shades, phones, bowtie, feather, patch)
sprite bass 32x32 from "bass.png" (rest, sing)
  part who (floppy, cinnamon, snowy, sunny, beijo)
  part hat from "bass-hats.png" (triangle, saw, round, square)
  part trick from "bass-tricks.png" (plain, shades, phones, bowtie, feather, patch)
sprite drums 32x32 from "drums.png" (rest, sing)
  part who (stripey, chocolate, jizo, ketchup)
  part hat from "drums-hats.png" (hiss, buzz)
  part trick from "drums-tricks.png" (plain, shades, phones, bowtie, feather, patch)

var piece: sequencer.Song saved                // the song: 1,211 bytes, in the save record
var deck: sequencer.Player
var pick: u8 = 0                             // the row picked, 0 to 3
var close: bool = false                      // the Stage's mode: false the band view, true the creature view
var place: u8 = 7                            // the row of notes picked in the creature view, 0 to 13
var worn: u8 = 8                             // the pattern the band is dressed for; 8: none yet

// ---- the cast: each creature's sound (spike S15, as Ben ruled it by ear) --------------------------

// A creature is an Inst with its family's handles: pulse an envelope, a length, a wobble and a
// slide-in (pulse one's alone); wave a stepped level (its envelope's way and pace, a stage every
// pace ticks); noise a kit. `Song.lineup` is each row's creature, counted within its family.
let FIRST: u8[4] = [0, 0, 6, 11]             // where each row's family starts in CAST: pulse, pulse, wave, noise
let SIZE: u8[4] = [6, 6, 5, 4]
let CAST: sequencer.Inst[15] = [
  sequencer.Inst(env: sound.Env(level: 15, way: .down, pace: 1), length: 24),   // Froggy: a short, bright pluck
  sequencer.Inst(env: sound.Env(level: 6, way: .down, pace: 5), low: 48),       // Big Miss Amelia: soft and high
  sequencer.Inst(env: sound.Env(level: 10, way: .down, pace: 6), wobble: 2),    // Sophia: a watery waver
  sequencer.Inst(env: sound.Env(level: 2, way: .up, pace: 2)),                  // Breadcat: a swell, rising like dough
  sequencer.Inst(env: sound.Env(level: 12, pace: 0), wobble: 3,                 // Huggy: held, wavering, sliding down into each note
    slide: sound.Sweep(pace: 2, way: .down, shift: 7), land: 5),
  sequencer.Inst(env: sound.Env(level: 15, way: .down, pace: 3),                // Zoey: a bark, chirping up into each note
    slide: sound.Sweep(pace: 1, way: .up, shift: 6), land: 2),
  sequencer.Inst(env: sound.Env(level: 15, way: .down, pace: 2), length: 40, low: 12),   // Floppy: full, half, a quarter; springy
  sequencer.Inst(env: sound.Env(level: 8), low: 12),                            // Cinnamon: half, held; soft and round
  sequencer.Inst(env: sound.Env(level: 15), low: 0),                            // Snowy: full, held, an octave below the rest
  sequencer.Inst(env: sound.Env(level: 15, way: .down, pace: 5), low: 24),      // Sunny: a plucked start, an octave up
  sequencer.Inst(env: sound.Env(level: 4, way: .up, pace: 4), wobble: 2, low: 12),   // Beijo: a quarter, half, full; a purr
  sequencer.Inst(env: sound.Env(level: 15), kit: [                              // Stripey: punchy
    sequencer.Drum(rate: 36, pace: 1, length: 24), sequencer.Drum(rate: 46, pace: 2, length: 0), sequencer.Drum(rate: 56, pace: 1, length: 6),
  ]),
  sequencer.Inst(env: sound.Env(level: 10), kit: [                              // Chocolate: deep, soft thumps, long fades
    sequencer.Drum(rate: 32, pace: 4, length: 0), sequencer.Drum(rate: 40, pace: 5, length: 0), sequencer.Drum(rate: 48, pace: 3, length: 0),
  ]),
  sequencer.Inst(env: sound.Env(level: 8), kit: [                               // Jizo: light, brushed, short hats
    sequencer.Drum(rate: 37, pace: 1, length: 12), sequencer.Drum(rate: 50, pace: 3, length: 0), sequencer.Drum(rate: 58, pace: 1, length: 3),
  ]),
  sequencer.Inst(env: sound.Env(level: 15), kit: [                              // Ketchup: splats, short and bright
    sequencer.Drum(rate: 40, pace: 1, length: 16), sequencer.Drum(rate: 52, pace: 1, length: 16), sequencer.Drum(rate: 59, pace: 1, length: 6),
  ]),
]

proc cast_in(i: u8) {                        // row i's creature, copied from the cast into the song
  let r = i & 3
  piece.insts[r] = CAST[FIRST[r] + min(piece.lineup[r], SIZE[r] -| 1)]
}

fn next_of(i: u8) -> u8 {                    // the next creature of row i's family; the two pulse rows never share one
  let r = i & 3
  var w = (piece.lineup[r] + 1) % SIZE[r]
  if r < 2 && w == piece.lineup[1 -| r] { w = (w + 1) % SIZE[r] }
  return w
}

// ---- the band ---------------------------------------------------------------------------------

fn high(i: u8) -> px {                       // a row's height on screen, one pixel down on the beat
  var y: px = 16 + 32 * (i as px)
  if sequencer.bop(deck) && sequencer.awake(piece, deck, i) { y += 1 }
  return y
}

fn singing(i: u8) -> bool { return sequencer.sounding(deck, i) && sequencer.awake(piece, deck, i) }

actor Lead 32x32 sprite lead {
  every frame {
    pos = (0, high(0))
    if singing(0) { frame = lead.sing } else { frame = lead.rest }
  }
}

actor Harmony 32x32 sprite harmony {
  every frame {
    pos = (0, high(1))
    if singing(1) { frame = harmony.sing } else { frame = harmony.rest }
  }
}

actor Bass 32x32 sprite bass {
  every frame {
    pos = (0, high(2))
    if singing(2) { frame = bass.sing } else { frame = bass.rest }
  }
}

actor Drums 32x32 sprite drums {
  every frame {
    pos = (0, high(3))
    if singing(3) { frame = drums.sing } else { frame = drums.rest }
  }
}

proc show(i: u8) {                           // one row's creature, for a scene that shows only the picked row
  match i & 3 {
    0 => { spawn Lead(pos: (64, 48)) }
    1 => { spawn Harmony(pos: (64, 48)) }
    2 => { spawn Bass(pos: (64, 48)) }
    _ => { spawn Drums(pos: (64, 48)) }
  }
}

// ---- dressing the band: a part's variant from what the song stores ---------------------------

proc wear(i: u8) {                           // row i shows who plays it and the flair of the pattern shown
  let pt = piece.patterns[deck.shown].parts[i & 3]
  let who = piece.lineup[i & 3]
  match i & 3 {
    0 => { wear_lead(who, pt) }
    1 => { wear_harmony(who, pt) }
    2 => { wear_bass(who, pt) }
    _ => { wear_drums(who, pt) }
  }
}

// A number becomes a part's variant with `as`, kept below the part's count with `min` as the
// `match`es' last arms did; the kernel's Trick and a row's accessories are different enums.
proc wear_lead(who: u8, pt: sequencer.Part) {
  lead.who = min(who, 5) as lead.Who
  lead.hat = min(pt.hat, 2) as lead.Hat
  match pt.trick {
    .plain => { lead.trick = .plain }
    .arp => { lead.trick = .shades }
    .echo => { lead.trick = .phones }
    .swing => { lead.trick = .bowtie }
    .bend => { lead.trick = .feather }
    .sync => { lead.trick = .patch }
  }
}

proc wear_harmony(who: u8, pt: sequencer.Part) {
  harmony.who = min(who, 5) as harmony.Who
  harmony.hat = min(pt.hat, 2) as harmony.Hat
  match pt.trick {
    .plain => { harmony.trick = .plain }
    .arp => { harmony.trick = .shades }
    .echo => { harmony.trick = .phones }
    .swing => { harmony.trick = .bowtie }
    .bend => { harmony.trick = .feather }
    .sync => { harmony.trick = .patch }
  }
}

proc wear_bass(who: u8, pt: sequencer.Part) {
  bass.who = min(who, 4) as bass.Who
  bass.hat = min(pt.hat, 3) as bass.Hat
  match pt.trick {
    .plain => { bass.trick = .plain }
    .arp => { bass.trick = .shades }
    .echo => { bass.trick = .phones }
    .swing => { bass.trick = .bowtie }
    .bend => { bass.trick = .feather }
    .sync => { bass.trick = .patch }
  }
}

proc wear_drums(who: u8, pt: sequencer.Part) {
  drums.who = min(who, 3) as drums.Who
  drums.hat = min(pt.hat, 1) as drums.Hat
  match pt.trick {
    .plain => { drums.trick = .plain }
    .arp => { drums.trick = .shades }
    .echo => { drums.trick = .phones }
    .swing => { drums.trick = .bowtie }
    .bend => { drums.trick = .feather }
    .sync => { drums.trick = .patch }
  }
}

proc run() {                                 // every scene, every tick: the song goes on, dressed for its pattern
  sequencer.step(&deck, piece)
  if deck.shown != worn {
    worn = deck.shown
    for i in 0..4 { wear(i) }
  }
}

// ---- Stage: the band view and the creature view -------------------------------------------------

proc label(row: u8) {                        // a row of the creature view: its note's name, "C4" or "F#5"
  let n = sequencer.row_tone(piece, pick, 13 -| row)
  text "{sequencer.keys[sequencer.key_of(n)].name}{sequencer.octave_of(n)}" at (0, 4 + row)
}

scene Stage {
  voices all                                 // each scene plays all four voices itself
  every frame {
    run()
    if close && held.a { sequencer.hold(&piece, &deck, pick) } else { sequencer.lift(&deck, pick) }
    if close && held.b && deck.playing { sequencer.erase(&piece, &deck, pick) }
  }
  on press start {
    if deck.playing {
      sequencer.halt(&deck)
      save(0)                                // the band remembers
    } else {
      sequencer.resume(&deck)
    }
  }
  on press right { sequencer.shift(&deck, piece, true) }     // a pattern while playing, a step while paused
  on press left { sequencer.shift(&deck, piece, false) }
  on press up {
    if close { place = min(place + 1, 13) } else { pick = (pick + 3) & 3 }
  }
  on press down {
    if close { place = place -| 1 } else { pick = (pick + 1) & 3 }
  }
  on press a {                               // the band view: wake the creature, then open its view; the creature view: a note
    if close {
      sequencer.tap(&piece, &deck, pick, place)
    } else if !sequencer.awake(piece, deck, pick) {
      sequencer.sit(&piece, &deck, pick, false)
    } else {
      close = true
      for r in 0..14 { label(r) }
    }
  }
  on press b {                               // take out
    let k = deck.step
    if !close { sequencer.sit(&piece, &deck, pick, true) }
    if close && !deck.playing { sequencer.clear(&piece, &deck, pick, k) }
  }
  on press select {
    if close { close = false } else { goto Chooser seamless fade 4 }
  }
  spawn Lead(pos: (0, 16))
  spawn Harmony(pos: (0, 48))
  spawn Bass(pos: (0, 80))
  spawn Drums(pos: (0, 112))
  loop { yield }
}

// ---- Chooser: who plays the picked row ----------------------------------------------------------

scene Chooser {
  voices all
  every frame { run() }
  on press right when !loading {             // the next creature of the row's family; the look changes in view
    piece.lineup[pick] = next_of(pick)
    cast_in(pick)                            // heard from the row's next note
    wear(pick)
  }
  on press a { goto Stage seamless fade 4 }
  on press b { goto Stage seamless fade 4 }
  on press select { goto Flair seamless fade 4 }
  show(pick)
  loop { yield }
}

// ---- Flair: the pattern's hat and trick for the picked row --------------------------------------

scene Flair {
  voices all
  hat: u8 = 0                                // the hat and trick being tried, typed as the song stores them
  trick: sequencer.Trick = .plain
  every frame { run() }
  on press up when !loading {
    hat = (hat + 1) % 4
    sequencer.dress(&piece, &deck, pick, hat, trick)
    wear(pick)                               // the row's sprite shows it as soon as the tiles land
  }
  on press right when !loading {
    trick = ((trick as u8 + 1) % 6) as sequencer.Trick
    sequencer.dress(&piece, &deck, pick, hat, trick)
    wear(pick)
  }
  on press b { goto Stage seamless fade 4 }
  on press select { goto Options seamless fade 4 }
  hat = piece.patterns[deck.shown].parts[pick].hat
  trick = piece.patterns[deck.shown].parts[pick].trick
  show(pick)
  loop { yield }
}

// ---- Options: the song's key and tempo -------------------------------------------------------

proc options() {
  text "KEY {sequencer.keys[piece.key].name}  " at (2, 4)
  text "TEMPO {piece.tempo}  " at (2, 6)
}

scene Options {
  voices all
  every frame { run() }
  on press right { piece.key = (piece.key + 1) % 12; options() }
  on press left { piece.key = (piece.key + 11) % 12; options() }
  on press up { piece.tempo = min(piece.tempo + 1, 12); options() }
  on press down { piece.tempo = piece.tempo -| 1; options() }
  on press b { goto Stage seamless fade 4 }
  on press select { goto Stage seamless fade 4 }
  options()
  loop { yield }
}

scene Begin {                                // power-on: the song comes back, and the band starts playing
  voices all
  let loaded = restore(0)
  if !loaded {
    sequencer.reset(&piece)
    piece.lineup[1] = 1                      // Froggy leads and Big Miss Amelia sings harmony; each other row its family's first
    for i in 0..4 { cast_in(i) }
  }
  sequencer.rewind(&deck)                      // pattern 1, step 1, whatever song came back
  sequencer.resume(&deck)
  goto Stage seamless
}

start Begin
```

Every effect is visible where it happens: `&deck` is the player that gets stepped, `piece` is read by the engine and written only by the calls that take `&piece`, each of which is a thing the player did with a button. The creatures are sprites, so their bop costs no writes; a change of creature, hat or trick copies only the tiles that part draws in, a few ticks' worth, while the song plays on (04 §7 ▸ Sprite parts, ▸ Cost).

**What the parts cost the program to write.** A song keeps a hat and the lineup as numbers, and each becomes a row's variant with `as`, `min(pt.hat, 2) as lead.Hat`, where `min` keeps it below the part's count as the earlier `match`es' last arms did (an `as` past the count stops the interpreter). The kernel's `Trick` and a row's accessories are different enums, so that `match` stays, six arms in each `wear` proc. Flair keeps the trick it is trying as a `sequencer.Trick`, the type the song stores, and starts from the pattern's own. Each part stands on its own line (**Revision 6 (2026-11-10, leaf `loCO0j`; rulings ▸ Thirty-ninth round 2 to 4, [questions 95 to 97](11-open-questions.md), option b each):** the sprites wrapped inside their variant lists, since a line break before `part` ended the declaration; a part's enum could not be written, so `wear` turned each number into a variant with a `match` of up to four arms and Flair turned its trick's number into a `Trick` with a `fn` of six; Flair also started its trick at `plain` whatever the pattern held, so the first press of up re-dressed the row with no trick).

**The cast.** The program's `CAST` holds the fifteen creatures' `Inst`s in the roster's order ([the interface](../2026-11-10-music-app-interface.md) ▸ Flair, the tricks and the band, 5): six pulse, five wave, four noise. `Song.lineup` is each row's creature counted within its family, and `cast_in` copies its `Inst` into `Song.insts`, at a new song and whenever Chooser changes the row's creature; Chooser's right steps through the family, and the two pulse rows never hold the same creature (rulings ▸ Thirty-sixth round 35). The values are spike S15's as Ben heard them (rulings ▸ Eighty-fourth round 7; [the finding](../2026-11-14-spike-s15-audition.md) ▸ The cast), in the kernel's units: S15's octave is `low` (pulse from C4, 36; the wave from C2, 12), and a wave creature's three levels and stage ticks are its envelope's level, way and pace. Ketchup's hits are 16, 16 and 6 256ths of a second, lengthened from 6, 6 and 2 after Ben listened. (**Revision 37 (2026-11-14, leaf `ynf9wH`):** the program named three placeholder creatures a row, Froggy, Mimi and Moss and so on, stepped `lineup` modulo 3, and only said in a comment that it copies an `Inst` from its own cast, which did not exist.)

## The module, `std.sound`

`std.sound` on the `dmg` target. This file is the one place that knows the machine's layout; a program sees the calls and types above.

```ldh
// std.sound. A pitch is a u16 in 256ths of a semitone: 0 is C1 (32.7 Hz), 256 a semitone.
enum Pulse { one, two }
enum Voice { pulse1, pulse2, wave, noise }
enum Duty { eighth, quarter, half, wide }    // 12.5%, 25%, 50%, 75% of the cycle high
enum Way { down, up }
enum Level { silent, full, half, quarter }   // the wave voice's volume
enum Hiss { long, short }                    // noise: the full sequence, or the short metallic one
enum Pan { off, right, left, both }

record Env { level: u8 = 15, way: Way = .down, pace: u8 = 0 }    // pace 0 holds; else a step every pace/64 s
record Sweep { pace: u8 = 0, way: Way = .up, shift: u8 = 0 }     // pace 0 is off; else a step every pace/128 s
record Tone { duty: Duty = .half, env: Env = Env(), length: u8 = 0 }   // length 0 rings on; else length/256 s

// ---- the image: what the next published frame's sound step writes --------------------
enum Pending { idle, tune, strike, stop }

let P1: u8 = 0                               // offsets into `image`, one run of bytes a voice
let P2: u8 = 5
let WV: u8 = 9
let NS: u8 = 14
let LOW: u8[3] = [3, 7, 12]                  // where each pitched voice keeps its period
let FRESH_SHAPE: u8 = 1
let FRESH_MIX: u8 = 2

var image: u8[18]
var cells: u8[16]                            // the wave voice's 32 samples, two to a byte
var pending: Pending[4]
var fresh: u8 = 0
var mix_master: u8 = 0x77
var mix_pan: u8 = 0xFF

// Periods for C2 to C8 on a pulse voice: round(2048 - 131072 / f), f = 440 * 2^((n - 33) / 12).
let PERIODS: u16[73] = [
  44, 157, 263, 363, 457, 547, 631, 711, 786, 856, 923, 986,
  1046, 1102, 1155, 1205, 1253, 1297, 1339, 1379, 1417, 1452, 1486, 1517,
  1547, 1575, 1602, 1627, 1650, 1673, 1694, 1714, 1732, 1750, 1767, 1783,
  1798, 1812, 1825, 1837, 1849, 1860, 1871, 1881, 1890, 1899, 1907, 1915,
  1923, 1930, 1936, 1943, 1949, 1954, 1959, 1964, 1969, 1974, 1978, 1982,
  1985, 1989, 1992, 1995, 1998, 2001, 2004, 2006, 2009, 2011, 2013, 2015,
  2017,
]

fn pitch(note: u8, fine: u8 = 0) -> u16 { return ((note as u16) << 8) | (fine as u16) }

fn period_at(step: u16) -> u16 {             // step: 256ths of a semitone above the table's first entry
  let top: u16 = 72 << 8
  let s = min(step, top)
  let n = (s >> 8) as u8
  let f = (s & 255) as u8
  let a = PERIODS[n]
  if f == 0 { return a }
  let gap = (PERIODS[n + 1] -| a) as u8      // at most 113
  return a + (((gap as u16) * (f as u16)) >> 8)
}

fn pulse_period(p: u16) -> u16 { return period_at(p -| (12 << 8)) }   // a pulse voice starts at C2

fn wave_period(p: u16) -> u16 { return period_at(p) }                 // the wave voice sounds an octave lower

fn env_byte(e: Env) -> u8 {
  return (min(e.level, 15) << 4) | ((e.way as u8) << 3) | min(e.pace, 7)
}

fn length_bit(length: u8) -> u8 {
  if length == 0 { return 0 }
  return 0x40
}
```

```ldh
// ---- striking ------------------------------------------------------------------------

proc pulse(which: Pulse, t: Tone, p: u16) {
  let per = pulse_period(p)
  let len = (64 -| min(t.length, 64)) & 63
  let b: u8 = if which == .one { P1 + 1 } else { P2 }
  image[b] = ((t.duty as u8) << 6) | len
  image[b + 1] = env_byte(t.env)
  image[b + 2] = (per & 255) as u8
  image[b + 3] = ((per >> 8) as u8) | length_bit(t.length)
  pending[which as u8] = .strike
}

proc sweep(s: Sweep) {                       // pulse one's; kept until changed, heard from its next strike or tune
  image[P1] = (min(s.pace, 7) << 4) | (((s.way == .down) as u8) << 3) | min(s.shift, 7)
}

// Strike pulse one sliding into pitch p: its sweep starts as many steps away as it makes in
// `after` ticks, so it lands near p. Then the caller stops it, `sweep` with pace 0 and the same
// way (clearing the way after a downward step turns pulse one off), and tunes to p.
proc glide(t: Tone, p: u16, s: Sweep, after: u8) {
  sweep(s)
  pulse(.one, t, p)
  if s.pace == 0 || s.shift == 0 { return }
  var n = ((((min(after, 15) as u16) * 30) / ((min(s.pace, 7) as u16) * 7)) + 1) >> 1   // 128/pace steps a second: 15/7 a tick at pace 1
  var per = pulse_period(p)
  while n > 0 max 32 {
    per = before(per, s.way, min(s.shift, 7))
    n -= 1
  }
  image[P1 + 3] = (per & 255) as u8
  image[P1 + 4] = (image[P1 + 4] & 0x40) | ((per >> 8) as u8)
}

fn before(per: u16, way: Way, shift: u8) -> u16 {   // the period one sweep step short of per
  let a = per >> shift                       // a step is per +- per >> shift; back is about -+ that, plus per >> 2 shift
  let b = a >> shift
  if way == .down { return min(per + a + b, 2047) }
  return (per + b) -| a
}

proc wave(level: Level, p: u16, length: u8 = 0) {
  let per = wave_period(p)
  image[WV] = 0x80
  image[WV + 1] = 0 -% length
  image[WV + 2] = (level as u8) << 5
  image[WV + 3] = (per & 255) as u8
  image[WV + 4] = ((per >> 8) as u8) | length_bit(length)
  pending[2] = .strike
}

proc shape(samples: u8[32]) {                // 32 samples, 0 to 15 each; the wave voice stops until its next strike
  for i in 0..16 {
    cells[i] = ((samples[i * 2] & 15) << 4) | (samples[i * 2 + 1] & 15)
  }
  fresh = fresh | FRESH_SHAPE
  if pending[2] != .strike { pending[2] = .stop }
}

// A noise strike sounds only after 15 of its clock's beats: rate 32 waits 13 ms, rate 14 290 ms.
proc noise(kind: Hiss, e: Env, rate: u8, length: u8 = 0) {
  let r = min(rate, 59)
  var poly: u8 = 59 -| r                     // rates 56 to 59: the four fastest
  if r < 56 { poly = ((13 -| (r >> 2)) << 4) | (7 -| (r & 3)) }
  image[NS] = (64 -| min(length, 64)) & 63
  image[NS + 1] = env_byte(e)
  image[NS + 2] = poly | ((kind as u8) << 3)
  image[NS + 3] = length_bit(length)
  pending[3] = .strike
}

// ---- while a note sounds ---------------------------------------------------------------

proc tune(v: Voice, p: u16) {                // move a sounding note's pitch; noise has none
  if v == .noise { return }
  let per = if v == .wave { wave_period(p) } else { pulse_period(p) }
  let b = LOW[v as u8]
  image[b] = (per & 255) as u8
  image[b + 1] = (image[b + 1] & 0x40) | ((per >> 8) as u8)
  if pending[v as u8] == .idle { pending[v as u8] = .tune }
}

proc volume(level: Level) {                  // the wave voice's volume, changed now without restarting its note
  image[WV + 2] = (level as u8) << 5
  if pending[2] == .idle { pending[2] = .tune }
}

proc stop(v: Voice) {
  if v == .wave { image[WV + 2] = 0 }        // a later tune writes the volume, and must not sound it again
  pending[v as u8] = .stop
}

proc pan(v: Voice, to: Pan) {
  let n = v as u8
  let right = ((to as u8) & 1) << n
  let left = (((to as u8) >> 1) << 4) << n
  mix_pan = (mix_pan & ~((0x11 as u8) << n)) | left | right
  fresh = fresh | FRESH_MIX
}

proc master(left: u8, right: u8) {           // 0 to 7 each
  mix_master = (min(left, 7) << 4) | min(right, 7)
  fresh = fresh | FRESH_MIX
}
```

**The image, byte by byte** [R: the register layouts are Pan Docs ▸ Audio Registers, not re-read for this part; the two facts marked [V] are checked against the driver]:

| bytes | voice | holds |
|---|---|---|
| 0–4 | pulse one | sweep (pace, direction, shift), duty and length, envelope, period low, period high with the length-on bit |
| 5–8 | pulse two | the same four without the sweep |
| 9–13 | wave | on, length, volume, period low, period high with the length-on bit |
| 14–17 | noise | length, envelope, the rate and kind, the length-on bit |

**The sound step**, the hardware layer's one routine (asm with a Rust model, 05 ▸ the layer table). For each voice by its mark:

- **strike:** write the voice's bytes in order, the last with the start bit (bit 7) added. The start bit is never kept in the image, so a later tune cannot restart a note. For the wave voice, only if a new shape is waiting: turn it off, load the 16 `cells` bytes, turn it on; then write.
- **tune:** write the two period bytes; on pulse one write its sweep byte first, and on the wave voice its volume byte first, so that a tune can stop a slide and `sound.volume` can step the wave's level without a new note.
- **stop:** on a pulse voice or noise, write $08 to the envelope byte (level 0, way up) and then the start bit alone to the last byte, which restarts the voice silent with its DAC on; on the wave voice write 0 to the volume byte. A stop never turns a DAC off.
- then, if the mix changed, the master volume and the pan.

> **Revision 36 (2026-11-14, leaf `ynf9wH`; rulings ▸ Eighty-fourth round 4 and 7, spike [S15](../2026-11-14-spike-s15-audition.md) ▸ Ben's ear).** Ben heard pops at notes' starts and ends in S15, which switched the wave voice's DAC off and on before every bass note and turned a voice off with a zero envelope at each rest; on the DMG a DAC switched off falls to the middle of its range, and switched on jumps back to the level for 0, a full-scale step [R: Pan Docs ▸ Audio details ▸ DACs]. So the step keeps every DAC on: a stop wrote 0 to the envelope byte or to the wave's on byte, and now restarts the voice silent ($08) or zeroes the wave's volume; a wave strike turned the voice off and on every time, and now does so only to load a new shape. At power-on the hardware layer writes $08 to the three envelopes and turns the wave voice on at volume 0, once. A tune wrote the two period bytes alone; it now writes pulse one's sweep or the wave's volume first, for the slide-in and the stepped level (`sound.glide`, `sound.volume`, ▸ The module).
>
> **What remains, and cannot be avoided by the step.** (1) A wave strike over a sounding wave note can corrupt the wave's samples on the DMG, which is why the off-and-on was there [V the driver's `play_ch3_note`, with that comment; R: Pan Docs ▸ Audio details: a start while the voice reads a sample byte rewrites the first four bytes of wave RAM]. A strike after a rest, or after a note that ended by its length, cannot, since the voice is idle; a note struck straight over another can. If the window is one beat of the voice's 2,097,152 Hz timer, that is about 1 strike in (2,048 − period) [I]: 1 in 1,000 at C2, 1 in 500 at C3, 1 in 125 near C5. The damage lasts until the next shape is loaded, at the next change of hat. The Game Boy Color does not have the fault [R]. Whether to accept it is [question 455](11-open-questions.md). (2) A loaded shape still switches the wave's DAC, a click at a change of hat, and so does power-on. (3) A note's own start and cut are steps in the signal, and the wave voice has only four volumes, so its stepped level moves in steps. (4) What S15's WAVs carried and a Game Boy does not: gbcli runs SameBoy with its high-pass filter off, so a DC step reaches the WAV raw; `scripts/wav_highpass.py` applies the hardware's filter to a render, and a render is judged after it.

The marks are then idle. The handoff is in two halves so that neither executor sees a half-applied tick: at publication, in main code, the marks and `fresh` move to a latch the hardware layer owns and are cleared in the image; the handler's step works from the latch. The image's bytes cannot change between the two, since the next tick does not start until the handler has run (04 §7).

**The noise scale** [R: the noise clock is 262,144 ÷ (r × 2^s) Hz, r = 0 counting as ½, Pan Docs ▸ NR43]. Rate 0 to 55 walks s from 13 down to 0 and r through 7, 6, 5, 4, which is four even steps to the octave with no rate repeated [I: at one s the clock is in the ratios 1/7, 1/6, 1/5, 1/4, and the next s begins at 2/7, above 1/4]; 56 to 59 are r = 3, 2, 1, 0 at s = 0. A strike sounds only after 15 beats of that clock, since the start fills the voice's shift register with ones [V S15, measured silent at rates 4 to 30; R Pan Docs ▸ Noise channel]: rate 32 waits 13 ms and rate 14 290 ms [I: 15 ÷ 1,170 Hz; 15 ÷ 51 Hz], so a drum's rate is 32 or more (`std.sequencer`'s `SLOWEST`).

### Typing notes

- *Widths.* `-|` keeps its operands' type (04 §6), so `64 -| min(t.length, 64)`, `59 -| r` and `PERIODS[n + 1] -| a` stay unsigned and stop at 0 where `-` would overflow, which stops the interpreter (04 §6). `(gap as u16) * (f as u16)` is taken in `u16`, at most 113 × 255, since a `u8` product would overflow; adding `a` stays `u16` (the `as u16` round the shifted product, which the checker's old rows needed since they widened a product to `u32`, went with leaf `cl5jx3`). `(0 -% length) as! u8` is 256 − length on purpose, the wave voice's length counter, a wrap written `-%`; its `as! u8` is for the old rows too, which widen the difference to `i16`.
  > **Revision 34 (2026-11-11, rulings ▸ Fifty-second round 1, question 384, leaf `ajGZFM`):** `period_at` returned `a + ((gap * f) >> 8)`, whose `u8` product the old rows widened to `u16` and the hard line would overflow, and `wave` wrote `(0 - length) as! u8`, which the hard line would stop at the first nonzero `length`; both are rewritten in the block and in `std/sound.ldh`, to forms that check clean under the old rows too with the same values. This bullet said `-` "would widen to a signed type" and `gap * f` "is `u8 × u8`, a `u16` that cannot wrap". The example's `high` reads `16 + 32 * (i as px)`, a `px` under both rule sets; under the hard line `32 * i` is a `u8`.
- *Enums as numbers.* `t.duty as u8`, `level as u8`, `v as u8` and `which as u8` read a member's tag; the members are declared in the hardware's order, so no table is needed. `(s.way == .down) as u8` is 0 or 1 (04 §6 ▸ `as` from `bool`). The sweep's bit is set for *down* and the envelope's for *up* because that is how the two registers read [R].
- *Fine pitch.* `period_at` reads one table entry when `fine` is 0, which is every note a sequencer strikes, and interpolates between two when it is not. The table is a top-level `let`, so it is a constant in ROM (03 ▸ Inference), written out with the formula that makes it. hUGEDriver's own table, taken from an older published list, differs from it in 6 of its 72 entries, by 1 in five and by 2 in one [V: `python3 -B -I scripts/sound_periods_compare.py ../gbcli/crates/build/data/hUGEDriver/hUGE_note_table.inc`; `scripts/sound_periods.py` prints the table].
- *Callables.* Everything that writes the image is a `proc`, so a strike is a statement and never part of an expression. `pitch` and the period helpers are `fn`s.
- *Preconditions.* None stop the program: every argument is clamped to its range (`min(e.level, 15)`, `min(rate, 59)`), since a sequencer passes values a user typed.

## The kernel, `std.sequencer`

> **Revision 2 (2026-11-10, leaf `9BWfvG`; rulings ▸ Thirty-fourth round 10, Thirty-fifth round 5, Thirty-sixth round).** The first version of this half was a hex tracker's: songs of rows of phrase numbers, instruments and commands typed in hexadecimal, and helpers that drew a step as `C-4 01 A37`. Ben ruled the example is a band of creatures that a child plays in, and this half is redesigned for it ([the interface](../2026-11-10-music-app-interface.md)). Gone: `Row`, `Phrase`, `Cmd`, the song-wide instrument list, grooves, `audition`, `solo`, and the helpers `show_step`, `show_rows`, `show_cells`, `nudge` and the digit tables. `std.sound` above is unchanged.

> **Revision 3 (2026-11-10, the same leaf, after an independent review).** Fixed: a key held across a turn of pattern or a pause wrote into the wrong pattern or left the part silent (`turn_to` and `hush` now end the recording); `source` could stay on a pattern a new song does not own (`rewind`); two notes could overlap in the data (`vacate`); a held key made no long note while paused; a tap on a resting creature was silent; a drum could be stored above the hat; the arp restarted at every step. In ▸ Effects, the mute bits and the interpreter's ownership stop are now stated so that they agree with ▸ Who owns a voice.

> **Revision 4 (2026-11-10, the same leaf; rulings ▸ Thirty-sixth round 25, question 86).** The kernel is `std.sequencer`. It was `std.tracker`, named for the hex tracker it no longer is, and this file was `05-kernel-tracker.md`. Only names changed: the module, the `sequencer.` prefix in the example, and the file.

> **Revision 35 (2026-11-14, leaf `ynf9wH`; rulings ▸ Eighty-fourth round 4 and 7, spike [S15](../2026-11-14-spike-s15-audition.md)).** Each family has its own handle in `Inst`, so each of the fifteen creatures can sound like itself, and the kernel plays the cast Ben ruled by ear. An `Inst` was an envelope, a length, a wobble and `low`, 6 bytes, and the wave heard only the envelope's level and the noise only its level, every drummer playing the one kit of `DRUM_RATE`, `DRUM_PACE` and `DRUM_LEN`. Now, at 19 bytes (the song 1,211, was 1,159; ▸ Cost):
>
> - **Pulse: a slide-in** (`slide`, a `sound.Sweep`, and `land`, its ticks). On pulse one `sing` strikes with `sound.glide`, which starts the note as many sweep steps away as the sweep makes in `land` ticks; `settle` then stops the sweep, keeping its way (clearing the way bit after a downward step turns pulse one off [V S15]), and tunes to the note, and `carry` makes no tune while it slides. A sweep's step is a share of the period, so the slide is deeper on higher notes [V S15: Huggy's 3.9 semitones at G4, 10 at G5]. Pulse two has no sweep, and a slide-in there is ignored. A creature with no slide turns the sweep off at each strike.
> - **Wave: a stepped level**, with no new field: the envelope's level picks the first volume, its way whether the level falls (full, half, a quarter) or rises, and its pace the ticks a stage lasts, about the pulse envelope's pace/64 s; pace 0 holds. `settle` writes it with `sound.volume`.
> - **Noise: a kit** (`kit`, three `Drum`s: rate, fade and length for the kick, the snare and the hat). A rate below 32 is raised to 32 (`SLOWEST`): a noise strike waits 15 beats of its clock before it sounds, and the old kick, rate 14, waited 290 ms, longer than its 156 ms, so it never sounded [V S15, measured at rate 12; I at 14] (▸ The module ▸ The noise scale). The default `KIT` keeps the old snare and hat, with the kick at 32.
> - **The wobble is four times deeper**, (WAVER − 4) << (wobble + 2) 256ths of a semitone, up to half a semitone each way at wobble 3: at the old depth wobble 2 moved a lead note's period by at most one unit and could not be heard [V S15].
>
> `settle` runs every tick, paused too, so a note previewed while paused lands. `Track` gains `since` and `gliding`. The wave's samples were already loaded only when its shape changed; the sound step now turns its DAC off only then (▸ The module, Revision 36). The kernel's sound is checked by `ldh test` on `crates/ldh-std/tests/sequencer_sound.ldh`, run in the suite by `crates/ldh/tests/it/std_sequencer.rs`.

Records hold the song and the player, procs step and edit; the kernel owns no state and no loop (05 ▸ Kernels). The author declares the song and the player, and calls `step` from their own `every frame`. **The kernel draws nothing**: the screens are the program's, and the kernel answers what they need to know (what sounds at a step, a row's note name, whether a creature is singing).

**The song.** A song is eight **patterns**. A pattern is one bar for the whole band: four **parts** of sixteen **steps**, one part a voice, in the order pulse one, pulse two, wave, noise (the app's Lead, Harmony, Bass and Drums). A step is empty or starts a note, and a note has a length in steps.

**A note is a place in the scale, not a pitch.** A step holds a place 0 to 13, counted up the song's scale from the part's lowest row, so the piano roll's fourteen rows are fourteen places. The song has a key and a scale; changing either re-voices every note and breaks none (rulings ▸ Thirty-sixth round 15). Seven-note scales span two octaves in fourteen rows; the five-note one spans nearly three. On the noise part a place is a drum: 0 the kick, 1 the snare, 2 the hat.

**Three things make a part's sound, and each has one home** (the interface's proposal 1):

| what | where it lives | what it is |
|---|---|---|
| the creature | `Song.insts`, one a part, for the whole song | how a note starts and fades (an envelope and a length), a waver, and how low the part sits, and its family's own handle: a slide-in on pulse one, a stepped level on the wave, a drum kit on noise (Revision 35). The program keeps its own table of creatures, its cast, and copies one in; `Song.lineup` records which, and means nothing to the kernel |
| the hat | `Part.hat`, for one pattern | the wave's shape: on a pulse part the duty (0 an eighth, 1 a quarter, 2 a half); on the wave part one of four shapes (triangle, saw, round, square); on the noise part the kind (0 hiss, 1 buzz) |
| the trick | `Part.trick`, for one pattern | one behavior over the part's notes, below |

**An untouched pattern plays the pattern you arrived from** (rulings ▸ Thirty-sixth round 7). A pattern is `own` or not. The player keeps two numbers: `shown`, the pattern on screen, and `source`, the pattern whose notes are heard. Turning to an own pattern makes it the source; turning to one that is not own leaves the source alone, so the band keeps playing what it was playing. The first change made while such a pattern is shown copies the source into it, 141 bytes, and marks it own (`claim`). Pattern 1 is always own. Nothing is ever copied for a pattern nobody changes.

```ldh
// std.sequencer. A song is eight patterns of sixteen steps for four parts, one a voice.
// A note is a place in the song's scale, counted up from the part's lowest row.
use std.sound

enum Scale { major, minor, penta, blues }
enum Trick { plain, arp, echo, swing, bend, sync }

record Step { note: u8 = 0, len: u8 = 0 }    // note: a place plus 1 (1 to 14; a drum, 1 to 3), 0 empty. len: steps it lasts
record Part {
  steps: Step[16],
  hat: u8 = 0,                               // the wave's shape: a duty, one of four shapes, or a kind of noise
  trick: Trick = .plain,
  resting: bool = false,                     // sitting this pattern out; its notes are kept
}
record Pattern { parts: Part[4], own: bool = false }   // not own: it plays the pattern it was arrived at from
record Drum { rate: u8 = 32, pace: u8 = 2, length: u8 = 0 }   // `sound.noise`'s rate (32 or more), its fade, its length
record Inst {                                // a creature: one family's handles, the rest unused
  env: sound.Env = sound.Env(),              // how a note starts and fades; the wave steps its level so (`settle`)
  length: u8 = 0,                            // 0 rings for the note's steps; else the note ends itself, in 256ths of a second
  wobble: u8 = 0,                            // 0 steady; 1 to 3, a deeper waver
  low: u8 = 36,                              // the semitone of the lowest row in the key of C; 36 is C4
  slide: sound.Sweep = sound.Sweep(),        // pulse one only: the sweep each note slides in on; pace 0, none
  land: u8 = 0,                              // ticks the slide runs before the note's own pitch takes over
  kit: Drum[3] = KIT,                        // noise only: the kick, the snare and the hat
}
record Song {
  key: u8 = 0,                               // semitones above C, 0 to 11
  scale: Scale = .major,
  tempo: u8 = 6,                             // which of TICKS: 60 to 180 beats a minute by tens; 6 is 120
  lineup: u8[4],                             // the author's: who plays each part
  insts: Inst[4],
  patterns: Pattern[8],
}

record Track {
  note: u8 = 0,                              // the place sounding, plus 1; 0: nothing
  next: u8 = 0,                              // the place about to be struck, plus 1
  left: u8 = 0,                              // steps the note still lasts
  soft: u8 = 0,                              // an echo: 1 at half the level, 2 at a quarter
  age: u8 = 0, delay: u8 = 0,                // ticks into the step; the tick a held-back note starts on
  phase: u8 = 0, turn: u8 = 0,               // the arp's member; the waver's angle
  pitch: u16 = 0, bend: u16 = 0, under: bool = false,   // the note's pitch; how far a bend has to go, and from which side
  rec: u8 = 0, skip: bool = false,           // the step a held key is writing, plus 1; a tapped note its step must not strike twice
  loaded: u8 = 0,                            // the wave shape in the voice, plus 1
  since: u8 = 0, gliding: bool = false,      // ticks since the note was struck; its slide has not landed
}
record Player {
  playing: bool = false,
  fresh: bool = false,                       // this tick began a step
  shown: u8 = 0,                             // the pattern on screen and under the keys, 0 to 7
  source: u8 = 0,                            // the pattern heard: `shown`, or the one it plays for
  next: u8 = 0,                              // the pattern asked for, plus 1
  step: u8 = 0, left: u8 = 0, span: u8 = 0, frac: u8 = 0,   // left: ticks left in this step, of span
  tracks: Track[4],
}

let MAJOR: u8[7] = [0, 2, 4, 5, 7, 9, 11]
let MINOR: u8[7] = [0, 2, 3, 5, 7, 8, 10]
let PENTA: u8[5] = [0, 2, 4, 7, 9]
let BLUES: u8[6] = [0, 3, 5, 6, 7, 10]

// Ticks a step, in 256ths: round(59.7275 * 60 / 4 * 256 / bpm) for bpm = 60, 70, ... 180.
let TICKS: u16[13] = [3823, 3276, 2867, 2548, 2294, 2085, 1911, 1764, 1638, 1529, 1433, 1349, 1274]
let SWING: u8 = 2                            // ticks an off-beat step is held back

let TRIANGLE: u8[32] = [
  0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
  15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0,
]
let SAW: u8[32] = [
  0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7,
  8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13, 14, 14, 15, 15,
]
let ROUND: u8[32] = [                        // round(7.5 + 7.5 * sin(2 * pi * (i + 0.5) / 32))
  8, 10, 11, 12, 13, 14, 15, 15, 15, 15, 14, 13, 12, 11, 10, 8,
  7, 5, 4, 3, 2, 1, 0, 0, 0, 0, 1, 2, 3, 4, 5, 7,
]
let SQUARE: u8[32] = [
  15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15,
  0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
]

// A kit: kick, snare, hat. A noise strike sounds after 15 beats of its clock, so a rate below 32
// waits longer than a short hit lasts (rate 14 waits 290 ms) and is raised to 32.
let KIT: Drum[3] = [Drum(rate: 32, pace: 2, length: 40), Drum(rate: 38, pace: 2, length: 28), Drum(rate: 56, pace: 1, length: 8)]
let SLOWEST: u8 = 32
let WAVER: u8[8] = [4, 6, 8, 6, 4, 2, 0, 2]  // a triangle around 4, in 16ths of a semitone << wobble
```

**The tricks.** One trick at a time for a part in a pattern (the interface's proposals 3 and 4; [question 89](11-open-questions.md)). Each keeps the notes as written and changes how they sound:

| trick | wears | does |
|---|---|---|
| `plain` | nothing | nothing |
| `arp` | sunglasses | while a note sounds, its pitch steps through the place, two places up and four places up (a chord of the scale), changing every 2 ticks (3 for a member that spans a step's first tick, which `carry` does not see) |
| `echo` | headphones | a note sounds again 3 steps later at half its level and 6 steps later at a quarter, where those steps are empty and nothing is sounding. It stays on its own voice |
| `swing` | bow tie | a note on an odd step starts 2 ticks late |
| `bend` | feather | a note starts at the pitch of the note before it and closes half the distance every tick |
| `sync` | eye patch | a note written on a beat sounds one step late, when that step is empty |

The noise part takes `echo`, `swing` and `sync`; `arp` and `bend` have no pitch to move there and do nothing.

```ldh
// ---- a new song, and starting and stopping ---------------------------------------------

proc reset(inout s: Song) {                  // an empty song in C major at 120
  s.key = 0
  s.scale = .major
  s.tempo = 6
  for i in 0..4 { s.insts[i] = Inst() }
  s.insts[2].low = 12                        // the bass sits two octaves down, at C2
  for n in 0..8 { s.patterns[n].own = false }
  blank(&s.patterns[0])
  s.patterns[0].own = true
}

proc blank(inout pt: Pattern) {
  for i in 0..4 {
    for k in 0..16 { pt.parts[i].steps[k] = Step() }
    pt.parts[i].hat = 0
    pt.parts[i].trick = .plain
    pt.parts[i].resting = false
  }
}

proc resume(inout p: Player) {               // play on from the start of the step the player is at
  p.left = 0
  p.playing = true
}

proc halt(inout p: Player) {                 // pause: silence the voices and keep the place
  p.playing = false
  p.next = 0                                 // a pattern asked for and not yet reached is forgotten
  for i in 0..4 { hush(&p.tracks[i], i) }
}

proc rewind(inout p: Player) {               // after `reset` or loading a song: stop, on pattern 1, step 1
  halt(&p)
  p.shown = 0
  p.source = 0
  p.step = 0
  p.frac = 0
}

proc hush(inout t: Track, i: u8) {
  t.note = 0
  t.left = 0
  t.delay = 0
  t.bend = 0
  t.rec = 0                                  // a key still down plays nothing more until it is pressed again
  t.skip = false
  t.gliding = false
  sound.stop(i as sound.Voice)
}

proc turn_to(inout p: Player, s: Song, n: u8) {   // an untouched pattern keeps the notes it is arrived at with
  p.shown = min(n, 7)
  if s.patterns[p.shown].own { p.source = p.shown }
  let live = p.playing
  for i in 0..4 {                            // a key held across the turn stops writing: its note stays where it was tapped
    if p.tracks[i].rec != 0 {
      if live { p.tracks[i].left = 1 } else { hush(&p.tracks[i], i) }   // paused, nothing else would end it
    }
    p.tracks[i].rec = 0
    p.tracks[i].skip = false
  }
}

proc shift(inout p: Player, s: Song, forward: bool) {   // right or left: a pattern while playing, a step while paused
  var at = p.shown
  if p.playing {
    if p.next != 0 { at = p.next -| 1 }
    at = if forward { (at + 1) & 7 } else { (at + 7) & 7 }
    p.next = at + 1                          // it turns at the next bar
    return
  }
  if forward {
    if p.step < 15 {
      p.step += 1
      return
    }
    p.step = 0
    turn_to(&p, s, (at + 1) & 7)
  } else {
    if p.step > 0 {
      p.step -= 1
      return
    }
    p.step = 15
    turn_to(&p, s, (at + 7) & 7)
  }
}
```

```ldh
// ---- the engine: once a tick -------------------------------------------------------------

proc step(inout p: Player, s: Song) {
  p.fresh = false
  let src = p.source
  for i in 0..4 { settle(&p.tracks[i], s, s.patterns[src].parts[i], i) }   // paused too: a previewed note lands
  if !p.playing { return }
  if p.left == 0 {
    p.fresh = true                           // a step's first tick: read it for every part
    let k = p.step
    for i in 0..4 { begin(&p.tracks[i], s, s.patterns[src].parts[i], i, k) }
    let total = TICKS[min(s.tempo, 12)] + (p.frac as u16)
    p.span = (total >> 8) as u8              // the whole ticks; the 256ths are carried to the next step
    p.frac = (total & 255) as u8
    p.left = p.span
  } else {
    for i in 0..4 { carry(&p.tracks[i], s, s.patterns[src].parts[i], i) }
  }
  p.left -= 1
  if p.left == 0 { advance(&p, s) }
}

proc advance(inout p: Player, s: Song) {     // after a step's last tick
  p.step += 1
  if p.step < 16 { return }
  p.step = 0                                 // the bar loops, or turns to the pattern asked for
  if p.next != 0 {
    let n = p.next -| 1
    p.next = 0
    turn_to(&p, s, n)
  }
}

proc begin(inout t: Track, s: Song, part: Part, i: u8, k: u8) {   // a step's first tick, for one part
  t.age = 0
  t.delay = 0
  if t.rec != 0 {                            // a key is held: the part listens to the key alone
    if t.rec == k + 1 { t.skip = false }
    return
  }
  if t.skip {                                // tapped a moment ago for this step, and sounding already
    t.skip = false
    t.left = max(part.steps[k].len, 1)
    return
  }
  if t.left != 0 {
    t.left -= 1
    if t.left == 0 && t.note != 0 { hush(&t, i) }   // its note has run its steps
  }
  var st = part.steps[k]
  var soft: u8 = 0
  if part.trick == .sync {
    if (k & 3) == 0 && st.note != 0 && part.steps[k + 1].note == 0 { return }   // held back a step
    if (k & 3) == 1 && st.note == 0 { st = part.steps[k -| 1] }
  }
  if part.trick == .echo && st.note == 0 && t.note == 0 {
    st = part.steps[(k + 13) & 15]           // the step 3 back, round the bar
    soft = 1
    if st.note == 0 {
      st = part.steps[(k + 10) & 15]         // 6 back
      soft = 2
    }
    st.len = 1
  }
  if st.note == 0 { return }
  t.left = max(st.len, 1)
  t.next = st.note
  t.soft = soft
  if part.trick == .swing && (k & 1) == 1 {
    t.delay = SWING                          // `carry` strikes it
    return
  }
  strike(&t, s, part, i)
}

proc strike(inout t: Track, s: Song, part: Part, i: u8) {   // start the part's next note
  let was = t.pitch
  t.note = t.next
  t.phase = 0
  t.bend = 0
  t.since = 0
  t.gliding = false
  if i != 3 {
    t.pitch = sound.pitch(tone(s, s.insts[i].low, t.note -| 1))
    if part.trick == .bend && was != 0 {
      t.under = was < t.pitch
      t.bend = if t.under { t.pitch -| was } else { was -| t.pitch }
    }
  }
  if part.resting { return }
  sing(&t, s, part, i)
}

proc sing(inout t: Track, s: Song, part: Part, i: u8) {   // strike the voice: creature, hat and level
  let k = s.insts[i]
  var e = k.env
  e.level = softened(e.level, t.soft)
  let p = bent(t.pitch, t.bend, t.under)
  if i < 2 {
    let tone = sound.Tone(duty: min(part.hat, 2) as sound.Duty, env: e, length: k.length)
    if i == 1 {
      sound.pulse(.two, tone, p)             // pulse two has no sweep, so no slide-in
    } else if k.slide.pace != 0 && k.slide.shift != 0 && k.land != 0 {
      sound.glide(tone, p, k.slide, k.land)
      t.gliding = true                       // `settle` stops it
    } else {
      sound.sweep(sound.Sweep())
      sound.pulse(.one, tone, p)
    }
  }
  if i == 2 {
    let w = part.hat & 3
    if t.loaded != w + 1 {                   // the wave's samples are reloaded only when its shape changes
      load(w)
      t.loaded = w + 1
    }
    sound.wave(wave_level(e.level), p, k.length)
  }
  if i == 3 {
    let d = k.kit[clamp(t.note, 1, 3) -| 1]
    sound.noise(min(part.hat, 1) as sound.Hiss, sound.Env(level: e.level, way: .down, pace: d.pace), max(d.rate, SLOWEST), d.length)
  }
}

fn softened(level: u8, soft: u8) -> u8 {     // an echo: half the level, then a quarter
  if soft == 1 { return level >> 1 }
  if soft == 2 { return level >> 2 }
  return level
}

proc settle(inout t: Track, s: Song, part: Part, i: u8) {   // every tick after a strike: the slide lands, the wave's level steps
  if t.note == 0 || part.resting || i == 3 { return }
  t.since +|= 1
  let k = s.insts[i]
  if t.gliding && t.since >= k.land {
    t.gliding = false
    sound.sweep(sound.Sweep(way: k.slide.way))   // stopped with its way kept: clearing it after a downward step turns pulse one off
    sound.tune(.pulse1, bent(t.pitch, t.bend, t.under))
  }
  let pace = k.env.pace
  if i != 2 || pace == 0 || t.since % pace != 0 || t.since / pace > 2 { return }
  let first = wave_level(softened(k.env.level, t.soft)) as u8
  if first == 0 { return }
  let n = t.since / pace                     // full, half and a quarter are 1, 2, 3: down is louder to softer
  let lv = if k.env.way == .down { min(first + n, 3) } else { max(first -| n, 1) }
  sound.volume(lv as sound.Level)
}

proc load(w: u8) {                           // put one of the four shapes in the wave voice
  if w == 0 { sound.shape(TRIANGLE) }
  if w == 1 { sound.shape(SAW) }
  if w == 2 { sound.shape(ROUND) }
  if w == 3 { sound.shape(SQUARE) }
}

fn wave_level(v: u8) -> sound.Level {        // the wave voice has four volumes and no envelope; `settle` steps them
  if v == 0 { return .silent }
  if v < 6 { return .quarter }
  if v < 12 { return .half }
  return .full
}

fn bent(pitch: u16, bend: u16, under: bool) -> u16 {
  if under { return pitch -| bend }
  return pitch + bend
}

proc carry(inout t: Track, s: Song, part: Part, i: u8) {   // a step's later ticks
  t.age +|= 1
  if t.delay != 0 && t.age == t.delay {
    t.delay = 0
    strike(&t, s, part, i)
    return
  }
  if t.note == 0 || part.resting || i == 3 || t.gliding { return }   // a tune would fight the sliding sweep
  let v = i as sound.Voice
  if part.trick == .arp {
    t.phase = if t.phase >= 5 { 0 } else { t.phase + 1 }   // six ticks round: two for each member
    if (t.phase & 1) == 0 {
      sound.tune(v, sound.pitch(tone(s, s.insts[i].low, (t.note -| 1) + (t.phase & 6))))
    }
    return
  }
  if t.bend != 0 {
    t.bend = t.bend >> 1
    sound.tune(v, bent(t.pitch, t.bend, t.under))
    return
  }
  let w = min(s.insts[i].wobble, 3)
  if w != 0 {
    let mid: u16 = 4
    t.turn = (((t.turn as u16) + 24) & 255) as u8
    let d = w + 2                            // at most half a semitone each way: shallower is not heard at lead pitches
    sound.tune(v, (t.pitch + ((WAVER[t.turn >> 5] as u16) << d)) -| (mid << d))
  }
}

// ---- the scale ---------------------------------------------------------------------------

fn size_of(sc: Scale) -> u8 {                // the notes in an octave of the scale
  if sc == .penta { return 5 }
  if sc == .blues { return 6 }
  return 7
}

fn semis(sc: Scale, n: u8) -> u8 {           // semitones above the key, for n below size_of(sc)
  if sc == .minor { return MINOR[n] }
  if sc == .penta { return PENTA[n] }
  if sc == .blues { return BLUES[n] }
  return MAJOR[n]
}

fn tone(s: Song, low: u8, place: u8) -> u8 { // the semitone of a place: 0 is C1, as `sound.pitch` counts
  let n = size_of(s.scale)
  var at = place
  var up: u8 = 0
  while at >= n max 8 {
    at -= n
    up += 12
  }
  return low + min(s.key, 11) + up + semis(s.scale, at)
}
```

**Playing it in** (rulings ▸ Thirty-fifth round 5, Thirty-sixth round 1). The program calls `tap` when the key goes down, `hold` every tick it stays down, and `lift` when it comes up. `tap` sounds the note at once and stores it on the **nearest step**: the step being played if less than half of it has gone, otherwise the next one. While the key is down the part plays the key and not its written notes, and each new step that begins makes the stored note one step longer and empties the step it grew over. Paused, the same `tap` stores the note on the step the player stands on, and holding the key while walking right (`shift`) grows it a step at a time; `put` writes a note of any length. **A part holds one note at a time:** a note written inside a longer one ends the longer one there (`vacate`), so a roll drawn through `cover` and the engine never disagree. (A long note written by `put` over later notes leaves them in place; each cuts it short when it starts, in the engine and in `cover` alike.) Tapping a creature that is sitting out wakes it. A key held while the pattern turns, or through a pause, stops writing: its note stays in the pattern and on the step where it was tapped.

```ldh
// ---- changing the song ----------------------------------------------------------------------

proc claim(inout s: Song, inout p: Player) { // before any change: make the pattern shown its own
  if s.patterns[p.shown].own { return }
  s.patterns[p.shown] = s.patterns[p.source]
  s.patterns[p.shown].own = true
  p.source = p.shown
}

fn cover(part: Part, k: u8) -> u8 {          // the step whose note sounds at step k, plus 1; 0 if none does
  var ago: u8 = 0
  while ago < 16 max 16 {
    let j = ((k + 16) -| ago) & 15
    if part.steps[j].note != 0 {
      if part.steps[j].len > ago { return j + 1 }
      return 0
    }
    ago += 1
  }
  return 0
}

fn top(tr: u8) -> u8 {                       // the highest place a part has: three drums, or fourteen rows
  if tr == 3 { return 2 }
  return 13
}

proc vacate(inout pt: Pattern, tr: u8, k: u8) {   // empty step k, or end the longer note that reaches it
  let j = cover(pt.parts[tr], k)
  if j == 0 { return }
  if j -| 1 == k {
    pt.parts[tr].steps[k] = Step()
  } else {
    pt.parts[tr].steps[j -| 1].len = ((k + 16) -| (j -| 1)) & 15
  }
}

proc put(inout s: Song, inout p: Player, i: u8, k: u8, place: u8, len: u8) {   // write a note
  let tr = i & 3
  let at = k & 15
  claim(&s, &p)
  let shown = p.shown
  vacate(&s.patterns[shown], tr, at)         // one note at a time: a note it lands inside ends here
  s.patterns[shown].parts[tr].steps[at] = Step(note: min(place, top(tr)) + 1, len: clamp(len, 1, 16))
}

proc clear(inout s: Song, inout p: Player, i: u8, k: u8) {   // empty a step, or end the longer note that reaches it
  let tr = i & 3
  let at = k & 15
  if cover(s.patterns[p.source].parts[tr], at) == 0 { return }   // nothing there: the pattern stays untouched
  claim(&s, &p)
  let shown = p.shown
  vacate(&s.patterns[shown], tr, at)
}

proc erase(inout s: Song, inout p: Player, i: u8) {   // B held while playing: clear under the playhead
  let k = p.step
  clear(&s, &p, i, k)
  if p.tracks[i & 3].note != 0 { hush(&p.tracks[i & 3], i & 3) }
}

proc tap(inout s: Song, inout p: Player, i: u8, place: u8) {   // sound a note now, and keep it on the nearest step
  let tr = i & 3
  var k = p.step
  var ahead = false
  if p.playing {
    if p.left == 0 {
      ahead = true                           // that step is about to begin
    } else if p.left <= (p.span >> 1) {
      k = (k + 1) & 15                       // nearer the next step than this one
      ahead = true
    }
  }
  claim(&s, &p)
  let shown = p.shown
  vacate(&s.patterns[shown], tr, k)
  s.patterns[shown].parts[tr].steps[k] = Step(note: min(place, top(tr)) + 1, len: 1)
  s.patterns[shown].parts[tr].resting = false   // playing a creature wakes it
  p.tracks[tr].rec = k + 1
  p.tracks[tr].skip = ahead
  p.tracks[tr].next = min(place, top(tr)) + 1
  p.tracks[tr].soft = 0
  p.tracks[tr].delay = 0
  strike(&p.tracks[tr], s, s.patterns[shown].parts[tr], tr)
}

proc hold(inout s: Song, inout p: Player, i: u8) {   // every tick the key stays down: the note grows a step at a time
  let tr = i & 3
  let r = p.tracks[tr].rec
  if r == 0 || (p.playing && !p.fresh) { return }
  let shown = p.shown
  let n = s.patterns[shown].parts[tr].steps[r -| 1].len
  if n >= 16 || p.step != (((r -| 1) + n) & 15) { return }   // only when the player stands on the step after the note's last
  s.patterns[shown].parts[tr].steps[r -| 1].len = n + 1
  s.patterns[shown].parts[tr].steps[p.step] = Step()
}

proc lift(inout p: Player, i: u8) {          // the key is up: the note ends with its step
  let tr = i & 3
  if p.tracks[tr].rec == 0 { return }
  p.tracks[tr].rec = 0
  p.tracks[tr].left = 1
  if !p.playing { hush(&p.tracks[tr], tr) }
}

proc preview(inout p: Player, s: Song, i: u8, place: u8) {   // sound a note and keep nothing
  let tr = i & 3
  let src = p.source
  p.tracks[tr].next = min(place, top(tr)) + 1
  p.tracks[tr].soft = 0
  p.tracks[tr].left = 1
  strike(&p.tracks[tr], s, s.patterns[src].parts[tr], tr)
}

proc sit(inout s: Song, inout p: Player, i: u8, resting: bool) {   // sit a part out of this pattern, or bring it in
  let tr = i & 3
  if s.patterns[p.source].parts[tr].resting == resting { return }
  claim(&s, &p)
  s.patterns[p.shown].parts[tr].resting = resting
  if resting { sound.stop(tr as sound.Voice) }
}

proc dress(inout s: Song, inout p: Player, i: u8, hat: u8, trick: Trick) {   // a part's flair, for this pattern
  claim(&s, &p)
  s.patterns[p.shown].parts[i & 3].hat = hat
  s.patterns[p.shown].parts[i & 3].trick = trick
}
```

**What the screens ask.** The band view draws each part's bar and animates each creature; the creature view labels fourteen rows. These answer without drawing:

```ldh
// ---- what a screen needs to know -------------------------------------------------------------

fn bop(p: Player) -> bool {                  // down for the first half of every beat
  return p.playing && (p.step & 3) < 2
}

fn sounding(p: Player, i: u8) -> bool { return p.tracks[i & 3].note != 0 }

fn awake(s: Song, p: Player, i: u8) -> bool { return !s.patterns[p.source].parts[i & 3].resting }

fn row_tone(s: Song, i: u8, place: u8) -> u8 {   // the semitone a row plays, for its label
  return tone(s, s.insts[i & 3].low, place)
}

record Name { name: text }
table keys: Name (name) {
  "C"
  "C#"
  "D"
  "D#"
  "E"
  "F"
  "F#"
  "G"
  "G#"
  "A"
  "A#"
  "B"
}

fn key_of(note: u8) -> u8 {                  // which of the twelve, 0 to 11
  var n = note
  while n >= 12 max 8 { n -= 12 }
  return n
}

fn octave_of(note: u8) -> u8 {               // note 0 is C1
  var n = note
  var o: u8 = 1
  while n >= 12 max 8 {
    n -= 12
    o += 1
  }
  return o
}

record Cursor { col: u8 = 0, row: u8 = 0, hold: u8 = 0 }

proc steer(inout c: Cursor, cols: u8, rows: u8) -> bool {   // move with the pad, wrapping; true when it moved
  var dx: i8 = 0
  var dy: i8 = 0
  if held.left { dx = -1 }
  if held.right { dx = 1 }
  if held.up { dy = -1 }
  if held.down { dy = 1 }
  if dx == 0 && dy == 0 {
    c.hold = 0
    return false
  }
  c.hold += 1
  if c.hold == 20 { c.hold = 16 }            // held: again after 16 ticks, then every 4
  if c.hold != 1 && c.hold != 16 { return false }
  c.col = wrapped(c.col, dx, cols)
  c.row = wrapped(c.row, dy, rows)
  return true
}

fn wrapped(v: u8, d: i8, n: u8) -> u8 {
  if d > 0 {
    if v + 1 >= n { return 0 }
    return v + 1
  }
  if d < 0 {
    if v == 0 { return n -| 1 }
    return v -| 1
  }
  return v
}
```

**What the kernel does not do.** It installs no handlers and reads no button but the pad in `steer`, which the author calls or does not: which button plays, which sits a creature out and what the screens are belong to the program. It draws nothing: no roll, no creature, no label. It knows no creature: the program's table of creatures holds each one's `Inst`, art and name, and copies the `Inst` into the song when the lineup changes, which is also how a candidate is auditioned over the pattern that is playing (the part goes on with the candidate's `Inst`; put the old one back to cancel). It does not chain patterns into a song (rulings ▸ Thirty-sixth round 5), name songs, copy, paste or undo.

### Typing notes

- *The song is read by the engine and written by the editing procs.* `step`, `shift` and `preview` take `s: Song` by value, which passes the author's 1,211 bytes without copying (03 ▸ Parameters); `tap`, `hold`, `put`, `clear`, `erase`, `sit`, `dress` and `claim` take it `inout`, and `reset` and `blank` take what they write `inout`. `sequencer.step(&deck, piece)` and `sequencer.tap(&piece, &deck, who, place)` each lend two different variables, so both pass exclusivity.
- *No argument reads what the call lends.* Where a proc would pass `&p` and a field of `p` together, it reads the field into a `let` first (`src`, `k`, `shown`, `n`): `turn_to(&p, s, n)`, `strike(&p.tracks[tr], s, s.patterns[shown].parts[tr], tr)`.
- *Passing a part on.* `begin(&p.tracks[i], …)` and `carry(&p.tracks[i], …)` lend one element of an `inout` record for the call; `strike(&t, s, part, i)` and `sing(&t, s, part, i)` pass an `inout` parameter on. A `Part` passed by value is 35 bytes read in place.
- *Nothing in the kernel is a task* (rulings ▸ Thirty-third round, question 66: a task copies its by-value arguments), so no song is ever copied by a call.
- *Zero is empty.* A step's note 0, `Track.note` 0, `Track.rec` 0, `Player.next` 0 and `Track.loaded` 0 all mean "none", and an all-zero `Player` is a stopped player on pattern 1. A pattern that is not `own` is never read once the player is rewound (`rewind`, which a program calls after `reset` or after loading another song, so that `source` cannot be left on a pattern the new song does not own), so `reset` clears one pattern and not eight, and the bodies are right whether an array field of a record starts as zeros or as its element's defaults (TG-2).
- *Everything is unsigned.* Subtractions are `-|`, which keeps its operands' type and stops at 0 (04 §6), since `-` on two unsigned operands would overflow below 0 and stop the interpreter: `p.next -| 1`, `((k + 16) -| ago) & 15`, `t.pitch -| was`. A bend is a distance and a side (`bend`, `under`), and the waver is a triangle around 4 with the 4 taken back off, so no pitch is ever signed. The arp's member is `t.phase & 6`, places 0, 2 and 4, with no multiplication to overflow.
- *Ranges.* A place is at most 13, and 17 with an arp, so `tone`'s loop runs at most 3 times for the five-note scale; `max 8` is its bound. The highest semitone asked for is 87 (the lead in the key of B on the five-note scale, at an arp's top member: 36 + 11 + 36 + 4), three above the 84 that is C8, and `std.sound` gives a pitch outside a voice's range the nearest it has. `total` is at most 3,823 + 255, so a step is at most 15 ticks and at least 4.
- *Enums from numbers.* `min(part.hat, 2) as sound.Duty` and `min(part.hat, 1) as sound.Hiss` are an integer to an enum, interpreter-checked, clamped first so the check cannot fail; the three duties and the two kinds are the first members of each enum, in the hardware's order. `i as sound.Voice` has `i` from `0..4` or masked with `& 3`.
- *Wrapping on purpose.* The waver's angle goes round a `u8` circle, written in `u16` and masked before it is narrowed.
- *Loops.* `for` over a range is bounded by construction; `cover` looks back at most 16 steps; `key_of` and `octave_of` loop at most 7 times for a semitone up to 87.
- *Preconditions, not checked:* `steer`'s `cols` and `rows` are at least 1; a drum's place is 0 to 2 (`sing` clamps it).

**Bit-determinism.** Integers only. Both executors run the same `std.sound` and `std.sequencer` source; the tables are ROM constants; the engine reads no `rand`, and a step's length comes from an integer sum whose remainder is carried; and the sound step is defined write by write, so the trace's `sound` list is a function of the image and the marks.

### Cost

**Memory** [I: the sums of the records' fields, one byte for a `u8`, a `bool` and an enum, two for a `u16`]:

| what | bytes | where |
|---|---|---|
| a `Step` | 2 | |
| a `Part`: 16 steps (32), hat, trick, resting | 35 | |
| a `Pattern`: 4 parts (140) and `own` | 141 | |
| an `Inst`: envelope (3), length, wobble, low, slide (3), land, kit of 3 drums (9) | 19 | was 6 until Revision 35 |
| a `Song`: key, scale, tempo (3), lineup (4), 4 instruments of 19 (76), 8 patterns (1,128) | **1,211** | the author's `var`; 15% of the 8,192 bytes of RAM; 1,159 until Revision 35 |
| a `Player`: 9, and 4 tracks of 18 | 81 | the author's `var` |
| `std.sound`: the image 18, the samples 16, the marks 4, three more | 41 | the service's `var`s, plus a 5-byte latch in the hardware layer |
| the period table; the scales, tempos, shapes, default kit and waver; the note names | 146; 196; about 40 | ROM [I: 73 × 2; 25 + 26 + 128 + 9 + 8; 12 names of one or two letters with a pointer each] |

**Saving.** The author marks the song `saved`, so `save(slot)` copies it to the cartridge with the record's header (05 ▸ Save/SRAM). The app's four song slots are 4,844 bytes and their headers, of an 8 KB cartridge's 8,192 [I: 4 × 1,211]. The program's cast is ROM, 285 bytes [I: 15 × 19].

**Time** [I: instruction counts for code that is not yet compiled, in the manner of 05 ▸ `props_at`, and carried from this part's first version where the work is the same; not measured; ±50%]. A frame is 17,556 M-cycles.

| piece | cost | from |
|---|---|---|
| the sound step, the most it can do | ≈ 280 M, 37 register bytes | as before: pulse 5 + 4 bytes, wave 1 + 16 + 5, noise 4, mix 2; a tune is 2 bytes, 3 on pulse one and the wave, and a stop 2 (Revision 36) |
| `step`, a step's first tick, four parts striking | ≈ 2,600 M | per part: the step's address, the scale walk in `tone`, the instrument, a `Tone`, the strike, about 650 M |
| `step`, a later tick, four tricks running | ≈ 1,800 M | `carry`, `tone` and `tune`, about 450 M a part; about 40 M for a part with none |
| `claim`, the first change to an untouched pattern | ≈ 900 M, once | a 141-byte copy at about 6 M a byte |
| `tap` | ≈ 800 M, plus `claim` when it copies | `vacate`'s look back, one store and a strike |

So a playing tick is at most about 2,900 M with the sound step, 17% of a frame, and about 4,600 M, 26%, on the one tick where a tap also makes a pattern its own. There is no music driver in the program to add to it. What the screens cost (the roll's tiles, the creatures' poses) is the program's, and spike S12 measures it for the band view.

### Checked against what it must do

There is no bake-off spec for the music app. These are the behaviors the example should show, with how the bodies meet them, by reading [I: no model has been run; the kernel's `test` blocks are the check when it is built]:

- **K1. A step lasts its tempo's ticks, and no beat drifts.** At 120, `TICKS` gives 1,911 256ths: steps of 7, 7, 8, 7, 8, 7, 8, 7 … ticks, 7.46 on average, as `step` carries `frac`.
- **K2. A note starts on its step's first tick, on its part's voice, and ends after its steps.** `begin` strikes it; each later call of `begin` for the part counts `left` down, and the one that reaches 0 calls `hush`.
- **K3. The bar loops, and a pattern asked for starts at the next bar.** `advance` wraps `step` at 16 and turns to `next` there; `shift` only sets `next` while playing.
- **K4. An untouched pattern plays the one you came from, and its first change makes it its own.** `turn_to` leaves `source` alone for a pattern that is not own; `tap`, `put`, `clear`, `sit` and `dress` call `claim` before they write; `hold` writes only the pattern its `tap` claimed, since a turn ends the recording; `clear` and `sit` change nothing, and so claim nothing, when there is nothing to change.
- **K5. A tapped note sounds at once, lands on the nearest step, and is not struck twice.** `tap` strikes and stores; `skip` covers the case where the stored step is still to come.
- **K6. A held key makes a longer note, in the pattern and on the step where it was tapped.** `hold` adds a step each time the player reaches the step after the note's last, playing or walked to while paused; `lift`, a pause or a turn of pattern ends it.
- **K7. A part sitting out makes no sound and keeps its notes.** `strike` records the note and returns before `sing`; `carry` returns at once; `sit` stops the voice.
- **K8. A new key or scale re-voices the song.** Nothing stores a pitch: `strike` asks `tone` every time.
- **K9. Each trick does what its row says.** `begin` (echo, swing, sync) and `carry` (arp, bend, swing's late strike).
- **K10. A saved song comes back.** The song is one `saved` `var`; 04 §8.
- **K11. The program's voices are written by the sound step alone.** No `song` is declared, so no driver is linked; `gbcli run --audio-summary` names every writer.

### What was checked

The bodies were taken from this part's code blocks by a scratch script and run through the toolchain's checker, `cargo run -q -p ldh -- check FILE`, on 2026-11-10:

- **`std.sound` as printed**, with a `game` line and a scene added, since `ldh check` takes a program: clean.
- **`std.sequencer` and the example as printed**, in one file after `std.sound`, with the `use` lines removed and the prefixes `sound.` and `sequencer.` taken off, since `ldh-std` does not embed the two modules, and with the example's two declarations (`game`, `sprite froggy`) added: clean.
- **Both files through the executable grammar**, `uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 scripts/ldh_grammar_check.py FILE FILE`: 2 parsed, 0 failed.

> **Revision 5 (2026-11-10, leaf `WjOBei`).** The four-scene example was checked the same way, every `ldh` block of this part in one file (`std.sound`, `std.sequencer`, the example; `use` lines removed, the two prefixes taken off, a `game` line added; it declares its sprites itself now): `cargo run -q -p ldh -- check FILE` printed no diagnostic, and two seeded errors (`lead.hat = .tall`, `drums.who = 3`) were both reported, D-UNKNOWN-NAME and D-TYPE-MISMATCH, so the part fields are typed. `ldh_grammar_check.py project/design/05-kernel-sequencer.md FILE`: 9 blocks, 9 parsed, 0 failed. Unchanged: the checker does not type the bodies beyond names, the part fields, `loading` and `pending`.

> **Revision 6 (2026-11-10, leaf `loCO0j`).** The rewritten example (each part on its own line, `as` to a part's enum) was checked the same way: `ldh check` printed no diagnostic, and four seeded errors in a proc added to the file were all reported: `lead.hat = min(pt.hat, 2) as harmony.Hat` and `lead.who = min(who, 2) as lead.Hat` (D-TYPE-MISMATCH, each naming both enums), `as drums.Nope` (D-UNKNOWN-NAME) and `var t: Trick = 3` (D-TYPE-MISMATCH). `uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 scripts/ldh_grammar_check.py project/design/05-kernel-sequencer.md`: 8 blocks, 8 parsed, 0 failed.

> **Revision 7 (2026-11-10, leaf `5vUXyz`).** ldh-std now embeds both modules, `std/sound.ldh` and `std/sequencer.ldh`, which are this part's blocks byte for byte (`crates/ldh-std/tests/design_blocks.rs` compares them, so an edit to either side alone fails), and each checks clean on its own (`crates/ldh-std/tests/check.rs`). The example is checked as printed, `use` lines and prefixes kept, by `crates/ldh-check/tests/sound.rs` ▸ `the_parts_music_example_checks_clean`: no diagnostic, with `voices all` in each scene. Members resolve: seeded `sound.strum`, `sound.Env(lvl: 3)` and `sequencer.strum` are D-UNKNOWN-NAME, `sound.stop(.wave, 1)` is D-ARG-COUNT, and a `sound.Tone` or a `sequencer.Trick` stored in a `u8` is D-TYPE-MISMATCH. `uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 scripts/ldh_grammar_check.py project/design/05-kernel-sequencer.md`: 8 blocks, 8 parsed, 0 failed.

What that does not show: a clean check proves parsing and names, not types (gotchas 2026-11-10), so the typing notes above are by hand; and no body has been run, by the interpreter or as a ROM. (Before Revision 7 the `voices` declaration was a comment, so it was unparsed.)

### Where it lands

When this half's questions were ruled, each part was to gain the row below. **Applied 2026-11-10 (Revision 7, leaf `5vUXyz`)**: every row's design text is in its part (04 Revision 31, 05 Revision 17, 06 Revision 17, 08 Revision 33, 09 Revision 16, 02 Revision 27), `voices` parses in both syntax checkers, ldh-std embeds both modules, ldh-check reports D-VOICE-UNKNOWN and D-VOICES-UNDECLARED, and `ldh help sound` has the verbs; L-SFX-VOICE-OWNED, W-SONG-SETS-MIX and D-VOICE-NOT-OWNED have 08 rows and catalog entries and no emitter, since they need an `sfx`'s voices, a converted song's effects or the interpreter. Nothing runs sound yet.

| part | gains |
|---|---|
| 02 and `scripts/ldh.lark` | the scene declaration `voices NAME, …` and `voices all`; `voices` joins the words the lexer reads as a scene declaration at the start of a scene's line, as `sprites` does |
| 04, a new section "Sound" after §7 | this part's ▸ The sound service (the three verbs, the units, "published with the frame"), ▸ Who owns a voice and ▸ Effects, as the normative text; in §11, the image is compared as `var`s and the `sound` writes are compared for a tick that published any |
| 05 ▸ the layer table | the hardware layer row gains "the sound step"; the runtime row's "audio glue" becomes "`std.sound`, the effect player, the music glue" |
| 05 ▸ Audio glue | replaced by: "**Sound.** A program plays the voices itself through `std.sound` ([05-kernel-sequencer.md](05-kernel-sequencer.md)): its calls write an image that the VBlank handler's sound step applies for each published tick. `music song` calls hUGEDriver's `hUGE_dosound` once per frame from the handler, after the sound step; the driver is linked only when the program declares a `song`. A scene's `voices` are the program's: the runtime sets the driver's mute mask for them at the scene's start and after every `music NAME`, since `hUGE_init` clears it. `play` runs an effect, a tiny song of timed strikes on one or more voices, through the same image; it starts with the next published frame and holds the voices it uses for its length, the music keeping its time on the rest; a strike on a voice the scene owns is dropped. The interpreter runs `std.sound` like any LoadHigh and models `play` and `music` as events; the oracle compares the image as state, the events, and the sound step's register writes against `gbcli run --audio-log`. Sound output is gbcli's job." |
| 05 ▸ Kernels | `std.sound` and `std.sequencer` in the list, with a link here; the catalog's `apu`, `sequencer` and `trackerui` rows point here |
| 06 ▸ The target seam | the profile lists the target's voices and each one's pitch range |
| 06 ▸ Memory layout | the hardware layer row gains the sound latch (5 bytes, in HRAM); `std.sound`'s 41 bytes are `var`s; hUGEDriver's ~100 bytes only when a `song` is declared |
| 06 ▸ Interrupts ▸ VBlank handler | after `ei` and before the audio tick: "if the sound latch is set, run the sound step and clear it". `Publish` moves the marks into the latch |
| 06 ▸ Budgets | `ldh budget` charges a scene the driver's tick only when the program declares a `song`, and names the scene's voices |
| 06 ▸ Trace | `sound?: [[addr, value], …]`, the sound step's writes for the tick, compared; the ROM side is the audio log's rows whose writer is the sound step, grouped by frame |
| 08 | D-VOICE-UNKNOWN (`voices` names something that is not one of the target's voices; lists them); D-VOICES-UNDECLARED (the program calls `std.sound` and no scene declares `voices`); L-SFX-VOICE-OWNED (a scene's own `play` of an effect that strikes a voice the scene owns); W-SONG-SETS-MIX (a scene with `voices` plays a song that uses effect 5 or 8); and the interpreter's stop, "scene Title does not own pulse2" |
| 09 ▸ Authoring forms | an `sfx` is a tiny song: timed strikes in `std.sound`'s terms, each naming its voice, on as many voices as it needs (rulings ▸ Thirty-fourth round 9) |
| `ldh-std`, `ldh help sound` | embed `std/sound.ldh` and `std/sequencer.ldh`; the help page gains the three verbs, `voices`, and a pointer to `std.sequencer` |

03 ▸ Templates gains nothing: [question 76](11-open-questions.md) (hexadecimal in a template) is withdrawn, since nothing here shows a byte in hex any more.

### Gaps these bodies hit

Each is a design question or a limit. The bodies use the recommended answer.

- **TG-1. The surface itself.** A `std` module with state, a hardware-layer step and a scene declaration. Ruled: questions 74 and 75.
- **TG-2. What an array field of a record starts as** (`tracks: Track[4]` in `Player()`, `var piece: Song`) is not stated: zeros, or each element's defaults. The bodies are right either way. *Recommend:* each element's defaults, as a spawn gives an actor's fields; it needs a line in 03 ▸ Arrays, and no question unless the integrator finds the two readings differ somewhere.
- **TG-3. Hexadecimal in a template: withdrawn.** Question 76.
- **TG-4. What `play` does underneath.** Ruled: question 77, an effect is a tiny song (▸ Effects).
- **TG-5. A test cannot ask what is sounding.** A `test` can read the player (`expect deck.tracks[0].note == 8`) and the oracle compares the writes, but there is no author-level "pulse one is playing C4": the hardware ends a note by its envelope or length without telling the program. *Recommend:* leave it; the audio log is the check.
- **TG-6. A cut stops the program's sequencing.** Above, ▸ Timing. The music app avoids cuts, and its five screens do not fit one scene, so it changes screens with `goto … seamless fade N` (04 §7). *Recommend:* say what a cut does to sequencing in `ldh help sound`.
- **TG-7. Sizes are the kernel's.** A record's array sizes are fixed where it is declared, so an author cannot ask for 16 patterns or 32 steps without copying the module. *Recommend:* leave it.
- **TG-8. There is no button-release event in the bodies.** The example calls `lift` on every tick the key is not held, which is cheap and correct; if the language has or gains `on release`, that is the tidier place.
- **TG-9. `SWING` and the arp's 2 ticks are numbers chosen by reading, not by ear.** *Recommend:* tune them when the engine first runs. (**Revision 35:** this named the drums' three sounds, `DRUM_RATE`, `DRUM_PACE` and `DRUM_LEN`, too; each drum creature now carries its own kit, ruled by ear (rulings ▸ Eighty-fourth round 7), and the kernel's default `KIT` keeps the old snare and hat with its kick moved from rate 14, which never sounded, to 32.)

## Questions for Ben

**455** (open, 2026-11-14): on the DMG, a wave note struck over a sounding one can corrupt the wave's samples now that the sound step keeps its DAC on (Revision 36); built as recommended, the DAC kept on. Otherwise none outstanding. Spike S13 raised two about the app more than the kernel, **91** (how a program changes screens without stopping its song) and **92** (how a sprite's picture changes at run time, which flair needs), and both are ruled and in 04 §7 (rulings ▸ Thirty-seventh round). The program, not the kernel, carries a part's flair to the screen: after `dress` it assigns the row's sprite parts from the pattern's hat and trick. The example (▸ What it looks like in a program) shows both since Revision 5. Questions 74, 75 and 77 are ruled and 76 is withdrawn. Revision 2 raised five, in [11-open-questions.md](11-open-questions.md), all ruled on 2026-11-10 (rulings ▸ Thirty-sixth round 25 to 31):

- **86.** The kernel is `std.sequencer`. Applied in Revision 4.
- **87.** Paused, left and right move a step: `shift` does.
- **88.** Sitting a creature out is stored in the pattern: `Part.resting`.
- **89.** One trick at a time, with the tricks as tabled; echo stays on its own voice. The numbers (`SWING`, the arp's ticks) are still to be tuned by ear; the drums are each creature's kit, ruled by ear (Revision 35).
- **90.** Left and right are time wherever a pattern can be seen, and select options elsewhere. That is the program's to wire; the kernel's `shift` is the time half.
