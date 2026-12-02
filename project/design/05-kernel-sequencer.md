# LoadHigh: the sound service and the sequencer kernel, `std.sound` and `std.sequencer`

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md), under [05-runtime-kernels.md](05-runtime-kernels.md) ▸ Kernels. Written 2026-11-10 (leaf `5vUXyz`) for the example-games test (leaf `TLRpK3`), on the model of [05-kernel-shmup.md](05-kernel-shmup.md) and, for a surface that is still a proposal, [05-kernel-draw.md](05-kernel-draw.md). Revised the same day (leaf `9BWfvG`) when the example changed from a hex tracker to a band of creatures.

**Status: the sound service and the kernel's five questions are ruled, and the bodies follow all five.** Ben ruled questions 86 to 90 on 2026-11-10 (rulings ▸ Thirty-sixth round 25 to 29). The fifth named the kernel `std.sequencer`; it was `std.tracker`, and this file `05-kernel-tracker.md`, until Revision 4. Ben ruled how a program plays the sound channels, who owns a voice, and what an effect is (questions 74, 75 and 77; rulings ▸ Thirty-fourth round 9, Thirty-fifth round 1). He then ruled that the music example is not a hex tracker but a band of creatures a child plays in (rulings ▸ Thirty-fourth round 10, Thirty-fifth round 5, Thirty-sixth round; [the interface](../2026-11-10-music-app-interface.md)), and `std.sequencer` below is redesigned for that. Since Revision 7 the sound service is in parts 02 to 09 (04 §7a is normative; ▸ Where it lands lists what each part gained). The bodies below parse and their names resolve today (▸ What was checked; a clean `ldh check` does not yet prove typing, gotchas 2026-11-10); the one new piece of syntax, the scene declaration `voices`, parses since Revision 7. **Revision 5 (2026-11-10, leaf `WjOBei`):** the example is now the app's four scenes, Stage, Chooser, Flair and Options, changed with `goto … seamless fade 4`, and its four row sprites have parts that `wear` sets after `dress` (rulings ▸ Thirty-seventh round; 04 §7); both pieces of syntax parse and check. **Revision 1968 (2026-11-29, leaf `zf5I2a`):** Chooser is the Band tab and Options the Song tab of one 16 px bar, Flair's rows are its hat and trick under a Back bar, and A opens Flair from a Band row (▸ The music app; ▸ What it looks like in a program).

Evidence markers are the design set's: **[V]** verified against a named source, **[I]** inference with the arithmetic shown, **[R]** recollection.

**What this part holds.**

| piece | what it is | new language? |
|---|---|---|
| `std.sound` | the sound service: a program strikes, tunes and stops the machine's four voices in typed terms | no: a `std` module in LoadHigh, with one step in the hardware layer |
| `voices` | a scene declaration naming the voices the program plays itself, directly and continuously, in that scene; music and effects keep the rest | **yes**: one scene declaration (question 75, ruled; 02 ▸ Revision 27) |
| effects | what `play` is underneath: a tiny song on the voices it needs, which it holds for its length | no new syntax here; the `sfx` format is 09's |
| `std.sequencer` | a step sequencer for a program that makes music as it runs, in the shape the program gives it: parts of notes in a scale, the play engine, playing a note in, and what a screen needs to know (Revision 39) | no |

The music app is an original small program: a band of four creatures, one a voice, whose bars you play in and loop. It copies no existing program's screens, names or look.

## The sound service

The Game Boy has four **voices**: two pulse voices (the first with a pitch sweep), a wave voice that plays a 32-sample shape, and a noise voice. Today a program reaches them only through `play` and `music` (05 ▸ Audio glue). `std.sound` lets a program play them itself.

**Three verbs.** A program **strikes** a voice (starts a note with a timbre and a pitch; `glide` is a strike that slides in), **tunes** it (moves the pitch of the note that is sounding; `volume` moves the wave voice's level the same way, Revision 36), and **stops** it. Everything else is a setting that a strike carries.

| call | does |
|---|---|
| `sound.pulse(which, tone, pitch)` | strikes pulse `.one` or `.two` with a `Tone`: duty, envelope, length |
| `sound.sweep(s)` | sets pulse one's pitch sweep; it stays until changed and is heard from the next strike or tune |
| `sound.glide(tone, pitch, sweep, after)` | strikes pulse one sliding into `pitch` on its sweep, started as many sweep steps away as the sweep makes in `after` ticks; the caller then stops the sweep (pace 0, the same way) and tunes to the pitch (Revision 36) |
| `sound.wave(level, pitch, length)` | strikes the wave voice at one of four volumes |
| `sound.volume(level)` | changes the wave voice's volume now, without a new note (Revision 36); after a `sound.stop` the voice is idle, so it does not bring the note back (Revision 47) |
| `sound.shape(samples)` | loads the wave voice's 32 samples, each 0 to 15; the wave voice is silent until its next strike |
| `sound.noise(kind, env, rate, length)` | strikes the noise voice: `.long` or `.short` sequence, an envelope, and a rate from 0 (a slow crackle) to 59 (a hiss) |
| `sound.tune(voice, pitch)` | moves a sounding note's pitch without restarting it (pulse and wave) |
| `sound.stop(voice)` | silences a voice; its DAC stays on (Revision 36), and the wave voice goes idle within the tick (Revision 47) |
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

This replaces the first version's "an effect borrows one voice". What the `sfx` text looks like is 09's (▸ Where it lands), and who reads it is [question 109](11-open-questions.md). (**Revision 476 (2026-11-15, rulings ▸ Ninety-fourth round 5, [question 608](11-answered-questions.md), leaf `a640Bz`):** an effect may also be one tone declared in the source, `sfx blip: tone E6 to A6 for 4`, which the player strikes, tunes as it slides and stops on `pulse2` through this module's own calls; 04 §7a ▸ An inline tone is normative.)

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

The music app as four scenes (rulings ▸ Thirty-seventh round 1; 04 §7 ▸ Tile data under `seamless`): **Stage**, the band view and the creature view, which are one scene with two modes; **Chooser**, the Band tab, who plays each row; **Flair**, the pattern's hat and trick for the picked row; and **Options**, the Song tab, the song's slot, key, scale and tempo. Stage's Select opens the Band tab with its tab bar focused; left and right on the bar change tabs, down enters the tab's first row and up returns to the bar, and Select from either tab returns to Stage (B keeps its old Stage shortcut from both). A on a Band row opens Flair for that row; Flair's rows are the hat and the trick, its Back bar is reached by Up from the hat and returns by A or Select, and B or Up+A returns to the Band tab; Flair cannot change the creature. Every change is `goto … seamless fade 4`, so ticks never stop and each scene steps the song from its own `every frame` (`run`). The four rows are four sprites, each with three parts (04 §7 ▸ Sprite parts): who stands there, the hat and the trick's accessory. After `dress` changes a pattern's flair, and whenever the pattern shown turns, `wear` sets the row's parts from the pattern. Every scene declares `voices all`, since each plays all four voices itself: the four screens step the song, and Begin's `rewind` stops every voice (04 §7a: a `std.sound` call on a voice the scene does not own stops the interpreter). (**Revision 7 (2026-11-10, leaf `5vUXyz`):** the declaration was a comment in Stage alone, since it did not parse; the other four scenes lacked it, and Begin's `rewind`, which calls `halt` and so `sound.stop` on each voice, would have stopped the interpreter.) (**Revision 1968 (2026-11-29, leaf `zf5I2a`):** Select opened Chooser, Select again Flair and Select again Options, and Flair's rows were who, hat and trick; B stepped a Flair choice back. The tabbed hierarchy above replaces that walk: Chooser and Options are the Band and Song tabs of one bar, Flair's Who row is gone, and A opens Flair.)

```ldh
use std.sound
use std.sequencer
game Music { target: dmg, edition: 1, sram: 32768, save_slots: 4 }

// A row of the band: who stands there, the hat (the wave's shape) and the trick's accessory,
// each a part drawn over all three poses. A family's sheets are its creatures down (09 ▸ Sprite parts),
// so the two pulse rows share theirs.
sprite lead 32x32 from "art/pulse.png" (rest, sing, change)
  part who (froggy, amelia, sophia, huggy, zoey)
  part hat from "art/pulse-hats.png" (eighth, quarter, half)
  part trick from "art/pulse-tricks.png" (plain, shades, phones, bowtie, feather, patch)
sprite harmony 32x32 from "art/pulse.png" (rest, sing, change)
  part who (froggy, amelia, sophia, huggy, zoey)
  part hat from "art/pulse-hats.png" (eighth, quarter, half)
  part trick from "art/pulse-tricks.png" (plain, shades, phones, bowtie, feather, patch)
sprite bass 32x32 from "art/wave.png" (rest, sing, change)
  part who (floppy, cinnamon, snowy, sunny, beijo)
  part hat from "art/wave-hats.png" (triangle, saw, round, square)
  part trick from "art/wave-tricks.png" (plain, shades, phones, bowtie, feather, patch)
sprite drums 32x32 from "art/noise.png" (rest, sing, change)
  part who (stripey, chocolate, jizo, squirrel, breadcat)
  part hat from "art/noise-hats.png" (hiss, buzz)
  part trick from "art/noise-tricks.png" (plain, shades, phones, bowtie, feather, patch)

// ---- the song: sixteen patterns of sixteen steps, one part a voice (std.sequencer's sizes are ours) ----

record Pattern { parts: sequencer.Part[4], own: bool = false }   // not own: it plays the pattern it was arrived at from
record Song {
  key: sequencer.Key = sequencer.Key(),
  tempo: u8 = 6,                             // which of the kernel's TICKS: 60 to 180 beats a minute by tens; 6 is 120
  lineup: u8[4],                             // who plays each row, counted within its family
  insts: sequencer.Inst[4],
  patterns: Pattern[16],
  ver: u8 = 0,                               // the song format the record was written in, inside it so it shares the record's save tag
}

// A slot's saved song is `piece`, one record, so a slot opens whole or not at all: where an older
// build's form differs, `restore` skips it and `ver` keeps the 0 `open_slot` cleared it to, and an
// older format byte is refused the same way. Either opens as the default song.
var piece: Song saved                        // the song: its patterns, key, tempo, lineup and instruments
var slot: u8 saved                           // the song slot in use, 0 to 2; slot 3 is the memory of the last one used
var focus: u8 = 0                            // the row the arrows are on in Chooser, Flair and Options
var bar: bool = false                        // a screen's top bar has the focus: the tabs, or Flair's Back
var clock: sequencer.Clock
var tracks: sequencer.Track[4]               // row i plays voice i: pulse one, pulse two, the wave, noise
var shown: u8 = 0                            // the pattern on screen and under the keys, 0 to 15
var source: u8 = 0                           // the pattern heard: `shown`, or the one it plays for
var asked: u8 = 0                            // the pattern to turn to at the next bar, plus 1
var mode: u8 = 0                             // 0 pattern loop, 1 song loop: a bar's first tick turns the song on to the next pattern
var play_mark: bool = false                   // the band view's focus is the Play mark, reached by Up past the top row
var pick: u8 = 0                             // the row picked, 0 to 3
var close: bool = false                      // the Stage's mode: false the band view, true the creature view
var place: u8 = 7                            // the place picked in the creature view, 0 to the voice's top
var base: u8 = 0                             // the place its bottom row shows: the view holds fourteen places
var grab: u8 = 0                             // the note A took hold of, by its first step plus 1; 0: none. The arrows edit it while A is held
var worn: u8 = 16                            // the pattern the band is dressed for; 16: none yet
var wearing: u8 = 0                          // and the next of its four rows to dress, 0 when dressed: one row a tick
var turned: bool = false                     // the pattern heard changed: every row's notes are to draw again
var edited: u8 = 0                           // the rows whose notes an edit changed, a bit each: the drawing refreshes them, and nothing else
var restyled: bool = false                   // the banner or the header changed (the pattern's own mark, a hat, a trick, the picked row)
var leaving: bool = false                    // a goto is fading out: the picture stops, the music plays on

fn own_of(n: u8) -> bool {                   // pattern n is one the song made its own, not one that plays its source
  return piece.patterns[n].own
}

proc copy_pattern(to: u8, from: u8) {        // pattern `from`'s whole content into pattern `to`
  piece.patterns[to] = piece.patterns[from]
}

proc reset() {                               // an empty song in C major at 120: every pattern blank, pattern 1 its own
  piece.key = sequencer.Key()
  piece.tempo = 6
  for i in 0..4 { piece.insts[i] = sequencer.Inst() }
  piece.insts[2].low = 12                    // the bass sits two octaves down, at C2
  for n in 0..16 {
    piece.patterns[n].own = false
    for i in 0..4 { sequencer.blank(&piece.patterns[n].parts[i]) }
  }
  piece.patterns[0].own = true
}

proc pause() {                               // silence the band and keep the place
  sequencer.halt(&clock)
  asked = 0                                  // a pattern asked for and not yet reached is forgotten
  for i in 0..4 { sequencer.hush(&tracks[i], i as sound.Voice) }
}

proc rewind() {                              // after `reset` or loading a song: stopped, on pattern 1, step 1
  pause()
  shown = 0
  source = 0
  clock.step = 0
  clock.frac = 0
}

// ---- an untouched pattern plays the one it was arrived at from ---------------------------------

proc turn_to(n: u8) {
  shown = min(n, 15)
  if own_of(shown) {
    if source != shown { turned = true }     // the notes heard change; an untouched pattern plays its source, so they do not
    source = shown
  }
  if tracks[0].rec != 0 {                    // a key held across the turn stops writing: its note stays where it was tapped
    if clock.playing { tracks[0].left = 1 } else { sequencer.hush(&tracks[0], .pulse1) }
  }
  if tracks[1].rec != 0 {
    if clock.playing { tracks[1].left = 1 } else { sequencer.hush(&tracks[1], .pulse2) }
  }
  if tracks[2].rec != 0 {
    if clock.playing { tracks[2].left = 1 } else { sequencer.hush(&tracks[2], .wave) }
  }
  if tracks[3].rec != 0 {
    if clock.playing { tracks[3].left = 1 } else { sequencer.hush(&tracks[3], .noise) }
  }
  tracks[0].rec = 0                          // one call a row, not a loop: a computed track is about 1,000 M-cycles on the worst tick
  tracks[1].rec = 0
  tracks[2].rec = 0
  tracks[3].rec = 0
  tracks[0].skip = false
  tracks[1].skip = false
  tracks[2].skip = false
  tracks[3].skip = false
  grab = 0
}

proc claim() {                               // before any change: make the pattern shown its own
  if own_of(shown) { return }
  copy_pattern(shown, source)
  piece.patterns[shown].own = true
  source = shown
  restyled = true                            // the banner's dots gain its mark
}

proc shift(forward: bool) {                  // right or left: a pattern while playing, a step while paused
  var at = shown
  if clock.playing {
    if asked != 0 { at = asked -| 1 }
    at = if forward { (at + 1) % 16 } else { (at + 15) % 16 }
    asked = at + 1                           // it turns at the next bar
    return
  }
  if forward {
    if clock.step < 15 {
      clock.step += 1
      return
    }
    clock.step = 0
    turn_to((at + 1) % 16)
  } else {
    if clock.step > 0 {
      clock.step -= 1
      return
    }
    clock.step = 15
    turn_to((at + 15) % 16)
  }
}

// ---- playing in: each change claims the pattern shown first ------------------------------------

proc tap_in(i: u8, row: u8) {                // the note at `row` now, kept on the nearest step
  let r = i & 3
  claim()
  let key = piece.key
  let who = piece.insts[r]
  sequencer.tap(&piece.patterns[shown].parts[r], &tracks[r], clock, key, who, r as sound.Voice, row)
  edited = edited | CBIT[r]
}

proc play_in(i: u8, row: u8) {               // paused: the note at `row` on the step the cursor stands on; one already there keeps its length, and a longer note's later step is left alone
  let r = i & 3
  let k = sequencer.within(clock.step, clock.size)
  if r == 3 {                                // the drums: A toggles the picked lane's hit on this step, a hit of another drum giving way
    let c = sequencer.cover(piece.patterns[source].parts[3], k, 16)
    var n: u8 = 0
    if c != 0 { n = piece.patterns[source].parts[3].steps[c - 1].note }
    if n == place + 1 {                      // the hit is under A: take it out
      take_out(3, k)
      grab = 0
      return
    }
    tap_in(3, place)
    grab = k + 1
    return
  }
  let c = sequencer.cover(piece.patterns[source].parts[r], k, 16)
  if c == 0 {
    tap_in(i, row)
    grab = k + 1
    return
  }
  grab = c                                   // the note A took hold of, by its first step
  if c != k + 1 { return }                   // under a longer note's later step A drops, moves and sounds nothing; the arrows edit that note's end and pitch
  claim()
  let key = piece.key
  let who = piece.insts[r]
  let v = r as sound.Voice
  sequencer.repitch(&piece.patterns[shown].parts[r], 16, v, k, row)
  sequencer.touch(&piece.patterns[shown].parts[r], &tracks[r], key, who, v, k)
  edited = edited | CBIT[r]
}

proc take_out(i: u8, k: u8) {                // empty a step, or end the note that reaches it; claims nothing if there is none
  let r = i & 3
  let b = r << 4
  if nt[b + (k & 15)] == 0 { return }        // no note under the playhead as drawn: B does nothing, and scans nothing
  let c = sequencer.cover(piece.patterns[source].parts[r], k, 16)
  if c == 0 { return }
  claim()
  let old = piece.patterns[shown].parts[r].steps[c - 1].len
  if c - 1 == k {                            // the note starts here: it goes
    piece.patterns[shown].parts[r].steps[k] = sequencer.Step()
  } else {                                   // a longer one reaches here: it ends the step before
    piece.patterns[shown].parts[r].steps[c - 1].len = k - (c - 1)
  }
  for j in k..(c - 1 + old) {                // what it covered is empty now: its cells and columns are drawn from that, not rescanned
    nt[b + j] = 0
    fl[b + j] = 0
    cells(r, j, 0, 0)
    mark(j, CBIT[r])
  }
  burst = true
}

proc sit_out(i: u8, resting: bool) {         // a creature sits this pattern out, or comes back
  let r = i & 3
  if piece.patterns[source].parts[r].resting == resting { return }
  claim()
  sequencer.sit(&piece.patterns[shown].parts[r], &tracks[r], r as sound.Voice, resting)
  edited = edited | CBIT[r]
}

proc dress(i: u8, hat: u8, trick: sequencer.Trick) {   // a row's flair for this pattern: its hat is the part's timbre
  claim()
  piece.patterns[shown].parts[i & 3].timbre = hat
  piece.patterns[shown].parts[i & 3].trick = trick
  restyled = true
}

fn awake(i: u8) -> bool {                    // row i is not sitting this pattern out
  return !piece.patterns[source].parts[i & 3].resting
}

// ---- the cast: each creature's sound (spike S15, as Ben ruled it by ear) --------------------------

// A creature is an Inst with its family's handles: pulse an envelope, a length, a wobble and a
// slide-in (pulse one's alone); wave a stepped level (its envelope's way and pace, a stage every
// pace ticks); noise a kit. `Song.lineup` is each row's creature, counted within its family.
let FIRST: u8[4] = [0, 0, 5, 10]             // where each row's family starts in CAST: pulse, pulse, wave, noise
let SIZE: u8[4] = [5, 5, 5, 5]
let CAST: sequencer.Inst[15] = [
  sequencer.Inst(env: sound.Env(level: 15, way: .down, pace: 1), length: 24),   // Froggy: a short, bright pluck
  sequencer.Inst(env: sound.Env(level: 6, way: .down, pace: 5), low: 48),       // Big Miss Amelia: soft and high
  sequencer.Inst(env: sound.Env(level: 10, way: .down, pace: 6), wobble: 2),    // Sophia: a watery waver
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
    sequencer.Drum(rate: 36, pace: 1, length: 24), sequencer.Drum(rate: 46, pace: 2, length: 0),
    sequencer.Drum(rate: 56, pace: 1, length: 6), sequencer.Drum(rate: 56, pace: 1, length: 30),
    sequencer.Drum(rate: 41, pace: 2, length: 12), sequencer.Drum(rate: 56, pace: 1, length: 48),
  ]),
  sequencer.Inst(env: sound.Env(level: 10), kit: [                              // Chocolate: deep, soft thumps, long fades
    sequencer.Drum(rate: 32, pace: 4, length: 0), sequencer.Drum(rate: 40, pace: 5, length: 0),
    sequencer.Drum(rate: 48, pace: 3, length: 0), sequencer.Drum(rate: 48, pace: 3, length: 24),
    sequencer.Drum(rate: 35, pace: 5, length: 12), sequencer.Drum(rate: 48, pace: 1, length: 42),
  ]),
  sequencer.Inst(env: sound.Env(level: 8), kit: [                               // Jizo: light, brushed, short hats
    sequencer.Drum(rate: 37, pace: 1, length: 12), sequencer.Drum(rate: 50, pace: 3, length: 0),
    sequencer.Drum(rate: 58, pace: 1, length: 3), sequencer.Drum(rate: 58, pace: 1, length: 27),
    sequencer.Drum(rate: 45, pace: 3, length: 12), sequencer.Drum(rate: 58, pace: 1, length: 45),
  ]),
  sequencer.Inst(env: sound.Env(level: 15), kit: [                              // Squirrel: splats, short and bright
    sequencer.Drum(rate: 40, pace: 1, length: 16), sequencer.Drum(rate: 52, pace: 1, length: 16),
    sequencer.Drum(rate: 59, pace: 1, length: 6), sequencer.Drum(rate: 59, pace: 1, length: 30),
    sequencer.Drum(rate: 47, pace: 1, length: 28), sequencer.Drum(rate: 59, pace: 1, length: 48),
  ]),
  sequencer.Inst(env: sound.Env(level: 12), kit: [                              // Breadcat: a soft, doughy thump
    sequencer.Drum(rate: 33, pace: 3, length: 20), sequencer.Drum(rate: 43, pace: 4, length: 6),
    sequencer.Drum(rate: 55, pace: 2, length: 4), sequencer.Drum(rate: 55, pace: 2, length: 28),
    sequencer.Drum(rate: 38, pace: 4, length: 18), sequencer.Drum(rate: 55, pace: 1, length: 46),
  ]),
]

proc cast_in(i: u8) {                        // row i's creature, copied from the cast into the song
  let r = i & 3
  piece.insts[r] = CAST[FIRST[r] + min(piece.lineup[r], SIZE[r] -| 1)]
}

proc step_who(i: u8, forward: bool) {        // row i's next or previous creature, heard from its next note; the two pulse rows never share one
  let r = i & 3
  var w = (piece.lineup[r] + 1) % SIZE[r]
  if !forward { w = (piece.lineup[r] + SIZE[r] - 1) % SIZE[r] }
  if r < 2 && w == piece.lineup[1 -| r] {
    w = if forward { (w + 1) % SIZE[r] } else { (w + SIZE[r] - 1) % SIZE[r] }
  }
  piece.lineup[r] = w
  cast_in(r)
  wear(r)
  restyled = true
}

// ---- the song slots: three songs, and the memory of which one was open last --------------------

let MEMORY: u8 = 3                           // the save's fourth slot: only its `slot` is read, at power-on
let VERSION: u8 = 2                          // this build's song format: one record of sixteen patterns; bump it whenever Song's or Inst's form changes

proc keep(n: u8) {                           // save the song, its format beside it in its own record
  piece.ver = VERSION
  save(n)
}

proc defaults() {                            // the song a cartridge starts with, and an empty slot opens as
  reset()
  for i in 0..4 { piece.lineup[i] = 0 }
  piece.lineup[1] = 1                        // Froggy leads and Big Miss Amelia sings harmony; each other row its family's first
  for i in 0..4 { cast_in(i) }
}

proc open_slot(n: u8) {                      // song slot n comes back, or the default song when it holds none or an older format's; the band stands at pattern 1, step 1
  piece.ver = 0                              // a restore that finds no matching song record leaves it, so an older build's song is known
  let loaded = restore(n)
  if !loaded || piece.ver != VERSION { defaults() }
  slot = n
  worn = 16                                  // every row is dressed again, for the song that came
  restyled = true
  rewind()
}

proc change_slot(forward: bool) {            // the song in hand is kept first, then the next or previous slot opens and is remembered
  let was = clock.playing
  keep(slot)
  let to = if forward { (slot + 1) % 3 } else { (slot + 2) % 3 }
  slot = to
  keep(MEMORY)
  open_slot(to)
  if was { sequencer.resume(&clock) }
}

// ---- the band ---------------------------------------------------------------------------------

fn high(i: u8) -> px {                       // a row's height on screen, one pixel down on the beat
  if close { return if i == pick { 0 } else { 144 } }   // the creature view: the picked one in the portrait, the rest off the screen
  var y: px = 16 + 32 * (i as px)
  if solo {                                  // Flair: the picked one alone, at its top row
    if i != pick { return 144 }
    y = 16
  }
  if clock.playing && (clock.step & 3) < 2 && awake(i) { y += 1 }   // down for the first half of every beat
  return y
}

fn singing(i: u8) -> bool { return sequencer.sounding(tracks[i & 3]) && awake(i) }
let CLOSING: u8 = 4                          // ticks a row shows `change`, its mouth half closed, after a note

actor Lead 32x32 sprite lead {
  shut: u8 = 0                               // ticks of `change` still to show
  every frame {
    if !loading && !leaving {                            // a change of scene is loading: the picture is the kernel's, the music still plays
      if !clock.fresh { pos = (0, high(0)) }   // a step's first tick starts its notes: the bob waits a frame
      if singing(0) {
        frame = lead.sing
        shut = CLOSING
      } else if shut > 0 {
        frame = lead.change
        shut -= 1
      } else { frame = lead.rest }
    }
  }
}

actor Harmony 32x32 sprite harmony {
  shut: u8 = 0                               // ticks of `change` still to show
  every frame {
    if !loading && !leaving {
      if !clock.fresh { pos = (0, high(1)) }   // a step's first tick starts its notes: the bob waits a frame
      if singing(1) {
        frame = harmony.sing
        shut = CLOSING
      } else if shut > 0 {
        frame = harmony.change
        shut -= 1
      } else { frame = harmony.rest }
    }
  }
}

actor Bass 32x32 sprite bass {
  shut: u8 = 0                               // ticks of `change` still to show
  every frame {
    if !loading && !leaving {
      if !clock.fresh { pos = (0, high(2)) }   // a step's first tick starts its notes: the bob waits a frame
      if singing(2) {
        frame = bass.sing
        shut = CLOSING
      } else if shut > 0 {
        frame = bass.change
        shut -= 1
      } else { frame = bass.rest }
    }
  }
}

actor Drums 32x32 sprite drums {
  shut: u8 = 0                               // ticks of `change` still to show
  every frame {
    if !loading && !leaving {
      if !clock.fresh { pos = (0, high(3)) }   // a step's first tick starts its notes: the bob waits a frame
      if singing(3) {
        frame = drums.sing
        shut = CLOSING
      } else if shut > 0 {
        frame = drums.change
        shut -= 1
      } else { frame = drums.rest }
    }
  }
}

// ---- dressing the band: a part's variant from what the song stores ---------------------------

// A number becomes a part's variant with `as`, kept below the part's count with `min` as the
// `match`es' last arms did; the kernel's Trick and a row's accessories are different enums.
proc wear(i: u8) {                           // row i shows who plays it and the flair of the pattern heard: an untouched pattern wears what it plays
  var pt = piece.patterns[source].parts[i & 3]
  let who = piece.lineup[i & 3]
  landing = true                             // its parts may stream: the picture yields until they have
  match i & 3 {
    0 => {
      lead.who = min(who, 4) as lead.Who
      lead.hat = min(pt.timbre, 2) as lead.Hat
      match pt.trick {
        .plain => { lead.trick = .plain }
        .arp => { lead.trick = .shades }
        .echo => { lead.trick = .phones }
        .swing => { lead.trick = .bowtie }
        .bend => { lead.trick = .feather }
        .sync => { lead.trick = .patch }
      }
    }
    1 => {
      harmony.who = min(who, 4) as harmony.Who
      harmony.hat = min(pt.timbre, 2) as harmony.Hat
      match pt.trick {
        .plain => { harmony.trick = .plain }
        .arp => { harmony.trick = .shades }
        .echo => { harmony.trick = .phones }
        .swing => { harmony.trick = .bowtie }
        .bend => { harmony.trick = .feather }
        .sync => { harmony.trick = .patch }
      }
    }
    2 => {
      bass.who = min(who, 4) as bass.Who
      bass.hat = min(pt.timbre, 3) as bass.Hat
      match pt.trick {
        .plain => { bass.trick = .plain }
        .arp => { bass.trick = .shades }
        .echo => { bass.trick = .phones }
        .swing => { bass.trick = .bowtie }
        .bend => { bass.trick = .feather }
        .sync => { bass.trick = .patch }
      }
    }
    _ => {
      drums.who = min(who, 4) as drums.Who
      drums.hat = min(pt.timbre, 1) as drums.Hat
      match pt.trick {
        .plain => { drums.trick = .plain }
        .arp => { drums.trick = .shades }
        .echo => { drums.trick = .phones }
        .swing => { drums.trick = .bowtie }
        .bend => { drums.trick = .feather }
        .sync => { drums.trick = .patch }
      }
    }
  }
}

proc run() {                                 // every scene, every tick: the song goes on, dressed for its pattern
  clock.tempo = sequencer.TICKS[min(piece.tempo, 12)]
  let last = clock.at                          // the step the tick before this one played
  sequencer.step(&clock)
  if clock.fresh && clock.at == 0 {            // a bar begins
    if asked != 0 {                            // the pattern asked for
      let n = asked -| 1
      asked = 0
      turn_to(n)
    } else if mode != 0 && last + 1 == sequencer.bar(clock.size) {   // song mode: on from this bar's pattern, round the twelve
      turn_to((shown + 1) % 16)
    }
  }
  // One call a row, not a loop: each row's three computed indexes (tracks, insts, parts) are
  // constants, about 1,000 M-cycles a tick on the ROM.
  sequencer.perform(&tracks[0], clock, piece.key, piece.insts[0], piece.patterns[source].parts[0],
    .pulse1)
  sequencer.perform(&tracks[1], clock, piece.key, piece.insts[1], piece.patterns[source].parts[1],
    .pulse2)
  sequencer.perform(&tracks[2], clock, piece.key, piece.insts[2], piece.patterns[source].parts[2],
    .wave)
  sequencer.perform(&tracks[3], clock, piece.key, piece.insts[3], piece.patterns[source].parts[3],
    .noise)
  if shown != worn {                         // a turn dresses a row a tick, so its part's tiles stream beside the music; a new song is dressed at once
    let first = worn == 16
    worn = shown
    if first {
      for i in 0..4 { wear(i) }
    } else {
      wearing = 1                            // the first row waits a tick: the turn's own tick is a step's first
    }
  } else if wearing != 0 {
    wear(wearing - 1)
    wearing = if wearing == 4 { 0 } else { wearing + 1 }
  }
  if landing {                               // a look is streaming: the picture yields until it has landed
    if !awaiting() { landing = false }
  }
}
```

**The scenes are `scenes.ldh`.** The four scenes and Begin, each with the uses its names need, are one file beside `music.ldh`: a scene's declaration order is its index in the ROM, and a folder's files are read sorted, so four files named for their scenes would renumber them. The two listings are the two files, word for word; the test `the_program_is_05s_block` holds them to the frozen copy in `fixtures/band/`.

```ldh
use std.sound
use std.sequencer

// ---- Stage: the band view and the creature view -------------------------------------------------

fn editing() -> bool {                       // paused, A held on a note, or on a later step of a longer one: the arrows edit that note, and the cursor stays
  let k = (grab -| 1) & 15
  if pick == 3 { return false }              // the drums: the arrows always move the lane and the step, and A toggles a hit
  if !(close && !clock.playing && held.a && grab != 0) { return false }
  return piece.patterns[source].parts[pick].steps[k].note != 0
}

proc stretch(forward: bool) {                // the note A took hold of: its end a step later, to the step before the next note, or a step sooner, to one step long
  claim()
  let k = (grab -| 1) & 15
  let len = piece.patterns[shown].parts[pick].steps[k].len
  sequencer.resize(&piece.patterns[shown].parts[pick], 16, k,
    if forward { len + 1 } else { len -| 1 })
  edited = edited | CBIT[pick & 3]
}

proc fit() {                                 // keep the picked place inside the fourteen rows the view shows
  let top = sequencer.top(pick as sound.Voice)   // the highest place the picked row takes
  let hi = top -| 13
  if base > hi { base = hi }
  if place > top { place = top }
  if place < base { base = place }
  if place > base + 13 { base = place - 13 }
}

proc slide(up: bool) {                       // the note A took hold of: to the next or previous degree, within the voice's rows; the cursor goes with it
  claim()
  let r = pick & 3
  let k = (grab -| 1) & 15
  let v = r as sound.Voice
  let key = piece.key
  let who = piece.insts[r]
  let now = piece.patterns[shown].parts[r].steps[k].note -| 1
  let to = if up { min(now + 1, sequencer.top(v)) } else { now -| 1 }
  place = to
  fit()
  sequencer.repitch(&piece.patterns[shown].parts[r], 16, v, k, to)
  sequencer.touch(&piece.patterns[shown].parts[r], &tracks[r], key, who, v, k)   // heard at the new pitch
  edited = edited | CBIT[r]
}

scene Stage {
  map stage
  voices all                                 // each scene plays all four voices itself
  drawn: bool = false                        // the first drawing is done, so the ticks may draw on
  every frame {
    run()
    if drawn && !loading && !leaving { paint_some() }    // a change of scene is loading: its stream has the frame
    if close && held.a && pick != 3 {        // a drum hit is one step: the drums have nothing to grow
      if clock.playing {                     // paused, the note keeps the length the arrows give it
        sequencer.hold(&piece.patterns[shown].parts[pick], tracks[pick], clock)   // the pattern its tap claimed
      }
    } else {
      sequencer.lift(&tracks[pick], clock, pick as sound.Voice)
      grab = 0
    }
    if close && held.b && clock.playing && !clock.fresh {   // B held while playing: clear under the playhead, on the tick after the one that starts notes (a one-tick tap on that tick does nothing; the clear is a hold)
      take_out(pick, clock.at)
      if tracks[pick].note != 0 { sequencer.hush(&tracks[pick], pick as sound.Voice) }
    }
  }
  on press start {
    if clock.playing {
      pause()
      keep(slot)                             // the band remembers, in the slot in use
    } else {
      sequencer.resume(&clock)
    }
  }
  on press right {                           // a pattern while playing, a step while paused; A held on a note: it grows
    if editing() { stretch(true) } else { shift(true) }
  }
  on press left {
    if editing() { stretch(false) } else { shift(false) }
  }
  on press up {
    if editing() {
      slide(true)
    } else if close {
      if place < sequencer.top(pick as sound.Voice) {
        if place == base + 13 {               // the top row: page to the next octave, the cursor at the bottom
          base = min(base + sequencer.size_of(piece.key.scale),
            sequencer.top(pick as sound.Voice) -| 13)
          place = base
        } else { place += 1 }
      }
    } else if play_mark {
      play_mark = false                      // past the top row from below, the mark is the focus; up from it, the last row
      pick = 3
      restyled = true
    } else if pick == 0 {
      play_mark = true
      restyled = true
    } else { pick = (pick + 3) & 3 }
  }
  on press down {
    if editing() {
      slide(false)
    } else if close {
      if place > 0 {
        if place == base && base > 0 {        // the bottom row: page to the previous octave, the cursor at the top
          base = base -| sequencer.size_of(piece.key.scale)
          place = min(base + 13, sequencer.top(pick as sound.Voice))
        } else { place -= 1 }
      }
    } else if play_mark {
      play_mark = false
      pick = 0
      restyled = true
    } else if pick == 3 {
      play_mark = true
      restyled = true
    } else { pick = (pick + 1) & 3 }
  }
  on press a {                               // the band view: on the Play mark, song or pattern loop; on a creature, wake it or open its view; the creature view: a note
    if play_mark {
      mode = 1 - mode
      restyled = true
    } else if close {
      if clock.playing { tap_in(pick, place) } else { play_in(pick, place) }
    } else if !awake(pick) {
      sit_out(pick, false)
    } else {
      close = true
      fit()                                  // a pulse row's place may be past the drums' top
      redraw()                               // the creature view draws from its top
    }
  }
  on press b {                               // take out
    let k = clock.step
    if !close { sit_out(pick, true) }
    if close && !clock.playing { take_out(pick, k) }
  }
  on press select {
    if close {
      close = false
      redraw()
    } else {
      leaving = true
      goto Chooser seamless fade 4
    }
  }
  leaving = false
  solo = false
  spawn Lead(pos: (0, 16))
  spawn Harmony(pos: (0, 48))
  spawn Bass(pos: (0, 80))
  spawn Drums(pos: (0, 112))
  landing = true                             // a new scene's look may stream: the picture yields until it lands
  wait until !loading
  for part in 0..4 {                         // the map the scene starts with is drawn in, a quarter a tick
    start_drawing(part)
    yield
  }
  drawn = true
  loop { yield }
}

// ---- Chooser: who plays each row, and the Band tab ---------------------------------------------

scene Chooser {
  map chmap                                  // its own tileset: the tabs, the names, the candidates' pictures, the marks
  voices all                                 // each scene plays all four voices itself
  drawn: bool = false                        // the screen's cells are drawn on, a few a tick
  every frame {
    run()
    if drawn && !leaving { paint_pick() }
  }
  on press up {                              // the bar is the top; below it, the row whose creature the arrows change
    if !bar {
      if focus == 0 {
        bar = true
        mark_cursors(0, 0)
      } else {
        mark_cursors(focus, focus - 1)
        focus -= 1
      }
    }
  }
  on press down {
    if bar {
      bar = false
      focus = 0
      mark_cursors(0, 0)
    } else {
      let n = (focus + 1) & 3
      mark_cursors(focus, n)
      focus = n
    }
  }
  on press right when !loading {             // on the bar: the other tab; on a row: the next creature of its family
    if bar {
      leaving = true
      goto Options seamless fade 4
    } else {
      step_who(focus, true)
      dirty = dirty | bit(focus) | bit(focus ^ 1)   // the other pulse row's candidates lose the one taken
    }
  }
  on press left when !loading {
    if bar {
      leaving = true
      goto Options seamless fade 4
    } else {
      step_who(focus, false)
      dirty = dirty | bit(focus) | bit(focus ^ 1)
    }
  }
  on press a {
    if bar {                                 // enters the first row, as down does
      bar = false
      focus = 0
      mark_cursors(0, 0)
    } else {
      pick = focus                            // Flair dresses the row A was pressed on
      leaving = true
      goto Flair seamless fade 4
    }
  }
  on press b {
    leaving = true
    goto Stage seamless fade 4
  }
  on press select {
    leaving = true
    goto Stage seamless fade 4
  }
  leaving = false
  solo = false
  bar = true                                 // it opens on the tab bar
  focus = 0
  spawn Lead(pos: (0, 16))                   // all four stand at the left, as on the Stage
  spawn Harmony(pos: (0, 48))
  spawn Bass(pos: (0, 80))
  spawn Drums(pos: (0, 112))
  landing = true                             // a new scene's look may stream: the picture yields until it lands
  wait until !loading
  begin(15)
  drawn = true
  loop { yield }
}

// ---- Flair: the pattern's hat and trick for the picked row --------------------------------------

let HATS: u8[4] = [3, 3, 4, 2]               // each row's hats: its part's variants

proc flair(forward: bool) {                  // the focused row's next or previous choice: its hat or trick
  var pt = piece.patterns[source].parts[pick & 3]   // what is heard, which a pattern nobody changed shares
  if focus == 0 {
    var next: u8 = 0
    if forward { next = (pt.timbre + 1) % HATS[pick & 3] } else { next = (pt.timbre + HATS[pick & 3] - 1) % HATS[pick & 3] }
    dress(pick, next, pt.trick)                // round the row's own hats, so each press is a new one
  } else {
    var next: u8 = 0
    if forward { next = ((pt.trick as u8) + 1) % 6 } else { next = ((pt.trick as u8) + 5) % 6 }
    dress(pick, pt.timbre, next as sequencer.Trick)
  }
  wear(pick)                                 // the row's sprite shows it as soon as the tiles land
  dirty = dirty | bit(focus)
}

scene Flair {
  map flmap                                  // its own tileset: the Back bar, the hats' and tricks' icons, the bar's roll
  voices all
  drawn: bool = false
  every frame {
    run()
    if drawn && !leaving {
      flair_watch()
      paint_flair()
    }
  }
  on press up {                              // the Back bar is above the hat; Down returns to it
    if !bar {
      if focus == 0 {
        bar = true
        dirty = dirty | bit(3)
        mark_cursors(0, 0)
      } else {
        mark_cursors(1, 0)
        focus = 0
      }
    }
  }
  on press down {
    if bar {
      bar = false
      dirty = dirty | bit(3)
      focus = 0
      mark_cursors(0, 0)
    } else if focus == 0 {
      mark_cursors(0, 1)
      focus = 1
    } else {
      mark_cursors(1, 0)
      focus = 0
    }
  }
  on press a when !loading {                 // a row steps forward; the Back bar, or up+A, returns to Band
    if bar || held.up {
      leaving = true
      goto Chooser seamless fade 4
    } else {
      flair(true)
    }
  }
  on press right when !loading { if !bar { flair(true) } }
  on press left when !loading { if !bar { flair(false) } }
  on press b when !loading {                 // no longer steps a choice back
    leaving = true
    goto Chooser seamless fade 4
  }
  on press select {
    leaving = true
    goto Chooser seamless fade 4
  }
  leaving = false
  solo = true                                // the picked creature alone, at the top row
  bar = false
  focus = 0                                  // the hat row
  match pick & 3 {
    0 => { spawn Lead(pos: (64, 48)) }
    1 => { spawn Harmony(pos: (64, 48)) }
    2 => { spawn Bass(pos: (64, 48)) }
    _ => { spawn Drums(pos: (64, 48)) }
  }
  landing = true                             // a new scene's look may stream: the picture yields until it lands
  wait until !loading
  seen_shown = shown
  seen_source = source
  refresh(pick)                              // the bar's notes, which the Stage drew
  begin(31)
  drawn = true
  loop { yield }
}

// ---- Options: the song's slot, key, scale and tempo, the Song tab ------------------------------------

proc choose(forward: bool) {                 // the focused row's next or previous choice
  match focus {
    0 => { change_slot(forward) }
    1 => { piece.key.root = if forward { (piece.key.root + 1) % 12 } else { (piece.key.root + 11) % 12 } }
    2 => {
      var next: u8 = 0
      if forward { next = ((piece.key.scale as u8) + 1) % 11 } else { next = ((piece.key.scale as u8) + 10) % 11 }
      piece.key.scale = next as sequencer.Scale
    }
    _ => { piece.tempo = if forward { min(piece.tempo + 1, 12) } else { piece.tempo -| 1 } }
  }
  dirty = dirty | (if focus == 0 { 15 } else { bit(focus) })   // a new slot is a new song: every row
}

scene Options {                              // four rows: song slot, key, scale, tempo
  map opmap                                  // its own tileset: the tabs, the words, the pickers, the scale's steps and the slider
  voices all
  drawn: bool = false
  every frame {
    run()
    if drawn && !leaving { paint_options() }
  }
  on press up {
    if !bar {
      if focus == 0 {
        bar = true
        mark_cursors(0, 0)
      } else {
        mark_cursors(focus, focus - 1)
        focus -= 1
      }
    }
  }
  on press down {
    if bar {
      bar = false
      focus = 0
      mark_cursors(0, 0)
    } else {
      let n = (focus + 1) & 3
      mark_cursors(focus, n)
      focus = n
    }
  }
  on press right when !loading {             // on the bar: the other tab; on a row: its next choice
    if bar {
      leaving = true
      goto Chooser seamless fade 4
    } else {
      choose(true)
    }
  }
  on press left when !loading {
    if bar {
      leaving = true
      goto Chooser seamless fade 4
    } else {
      choose(false)
    }
  }
  on press a {                               // enters the first row, as down does
    if bar {
      bar = false
      focus = 0
      mark_cursors(0, 0)
    }
  }
  on press b {
    leaving = true
    goto Stage seamless fade 4
  }
  on press select {
    leaving = true
    goto Stage seamless fade 4
  }
  leaving = false
  solo = false
  bar = true                                 // it opens on the tab bar
  focus = 0
  wait until !loading
  begin(15)
  drawn = true
  loop { yield }
}

scene Begin {                                // power-on: the last slot's song comes back, and the band starts playing
  voices all
  let known = restore(MEMORY)
  if !known { slot = 0 }                     // a cartridge that never changed slot opens on the first
  open_slot(min(slot, 2))
  sequencer.resume(&clock)
  goto Stage
}

start Begin
```

Every effect is visible where it happens: `&clock` and `&tracks[i]` are what the engine steps, `piece` is read by the engine and written only by the program's own procs, each of which is a thing the player did with a button.

**Stage draws its screens from two sibling files (2026-11-26, leaf `paFffw`).** The block names `map stage`, `redraw()`, `start_drawing(part)` and `paint_some()`; the program is a folder, `music.ldh` and `scenes.ldh` (the scenes, Revision 1971) beside `draw.ldh` (the drawing, hand-written) and `ui.ldh` (the tileset, the starting map and the tables the drawing indexes, written by `scripts/music_ui.py` from the mockup's rules and `examples/music/fonts/` (all three, with `music_screens.py` and the art below, in the stuffieshuffle repo since 2026-11-30; the app here is frozen in `fixtures/band/`); the tiles are `art/ui.pixels`), and `ldh` takes the folder, not `music.ldh` alone. The starting map is the band view with no notes, so a start draws only what the song says. The ROM then draws the changes a few cells a tick, because the program's own tick is long: `ldh measure` finds `put` costing about 1,000 M-cycles a cell, a frame being 17,556, so `watch` looks at what changed (a button down, the playhead moving, the pattern turning), keeps each creature's drawn notes (`refresh`) and sets the smallest piece to draw again: a column of one creature's roll, a row's first four cells, a whole row. The scene holds 229 background tiles beside the 128 object tiles, since the program's glyphs (Options' `text`) are numbered with them: 1 blank and 25 glyphs, 255 of the 256. The note names are in the dark column and not over a creature, which stands at the top left in the creature view.

**The chooser, flair and the options draw their own screens (2026-11-27, leaf `j36SUh`).** Each is a scene with a tileset and a starting map of its own, so the app's tilesets total 737 tiles and the ROM scopes them to scenes (06 Revision 1929): Stage 244, Chooser 185, Flair 173 and Options 135, and a `goto … seamless fade 4` streams the new scene's at the stream limit, 4 tiles a tick, so a change takes about 28 to 61 ticks in the interpreter (`each_scene_changes_within_its_tileset_stream_and_the_fades`) before the screen's own cells are drawn. `Begin`'s change to Stage is a plain `goto`, a cut that loads Stage's tiles with the display off, since a seamless one would hold the first 33 ticks of the app for them. The tiles, the starting map and their tables are `pick.ldh`, `flair.ldh` and `opts.ldh` and `art/pick.pixels`, `flair.pixels` and `opts.pixels`, written by `scripts/music_screens.py` from the mockup, the real chooser pictures (`examples/music/art/NAME-chooser.png`, 60 tiles for the 15 creatures), the hat and trick icons the script draws, and the fonts; the drawing is `screens.ldh`. Chooser and Options each start with the same 16 px tab bar in their former banner rows, SONG and BAND with the selected tab inverse, and Flair with a Back bar there, its word inverse while the bar has the focus; the bar is drawn by the generator, not by the program, so a tab change is the scene change. A screen's rows are marked in `dirty` by the button or the turn of the pattern that changes them, and `paint_pick`, `paint_flair` and `paint_options` look at 16 cells a tick from the first marked row on (`advance`), writing only the cells that differ from what the map shows, so a row that changed little costs little; there is no rescan. The backend lowers a `settile` of a `ram` map only from code its own scene runs, which is why each screen has its own paint. Chooser draws all four creatures at the left as Stage does, each row's name, its family's candidates 16 pixels square (the other pulse row's creature left out) and a mark under the chosen one; Flair shows the picked creature alone, with its hat and trick rows and the bar's roll, and cannot change who it is; Options the slot, key, scale as its steps out of twelve, and tempo as a slider. Not drawn: the mockup's tint of the focused row and box round the chosen candidate (the cursor bar and the mark stand for them). (**Revision 1970 (2026-11-29, leaf `Ds2ieE`):** Options is 163 tiles (was 135) and the big numerals at the left of the options are drawn, 16 px; the total is 765.) (**Revision 1968 (2026-11-29, leaf `zf5I2a`):** the counts were Stage 229, Chooser 175, Flair 239 and Options 117; the screens had title banners, Flair a Who row and no Back bar, and the tabs did not exist. The tab bar reuses the banner rows, and Flair's Who row's name table freed 48 of its tiles, so the total fell from 760 to 737.)

> **Corrects the paragraph above (2026-11-27):** it said Stage's scene holds 229 tiles beside 25 glyphs of Options' `text`, 255 of the 256. Options' `text` is gone (the options are tiles now), so no 25 glyphs are numbered with Stage's tiles: a scene's tiles start at tile 9, `ldh budget --rom`'s figure, which the blank tile and what glyphs the ROM still numbers take.

**The song's shape is the program's** (Revision 39). `std.sequencer` plays parts and knows nothing of patterns, so the program declares its `Song`: eight `Pattern`s of four `sequencer.Part`s, one a voice in the order pulse one, pulse two, wave, noise (the rows Lead, Harmony, Bass and Drums), its key, its tempo as one of the kernel's `TICKS`, the lineup and each row's `Inst`. Its `run` steps the clock and plays the pattern heard, part `i` on voice `i`, and turns to a pattern asked for at the next bar's first tick. **An untouched pattern plays the pattern you arrived from** (rulings ▸ Thirty-sixth round 7): a pattern is `own` or not, and the program keeps `shown`, the pattern on screen, and `source`, the pattern whose notes are heard. Turning to an own pattern makes it the source (`turn_to`); turning to one that is not own leaves the source alone, so the band keeps playing what it was playing. The first change made while such a pattern is shown copies the source into it, 141 bytes, and marks it own (`claim`); `tap_in`, `play_in`, `take_out`, `sit_out` and `dress` claim before they call the kernel, and `take_out` and `sit_out` change nothing, and so claim nothing, when there is nothing to change. Pattern 1 is always own. A key held across a turn of pattern stops writing (`turn_to`), so `hold` writes the pattern its tap claimed. Left and right move the pattern while playing and the step while paused (`shift`, question 87), and the band bops on the first half of every beat (`bop`). **A row's mouth follows its note** (Revision 45): it shows `sing` while its note sounds, `change`, the mouth half closed, for `CLOSING` ticks (4, about half a step at 120 beats a minute) after the note ends, and `rest` after that, so a note struck within those ticks goes from `change` back to `sing`, and a creature that sits out mid-note half-closes its mouth before it sleeps. A row's hat is its part's `timbre`. The creatures are sprites, so their bop and their mouths cost no writes, since all three poses are resident frames; a change of creature, hat or trick copies only the 8 × 16 units that part draws in whose drawing changed, a few ticks' worth, while the song plays on (04 §7 ▸ Sprite parts, ▸ Cost).

**What the parts cost the program to write.** A song keeps a hat and the lineup as numbers, and each becomes a row's variant with `as`, `min(pt.timbre, 2) as lead.Hat`, where `min` keeps it below the part's count as the earlier `match`es' last arms did (an `as` past the count stops the interpreter). The kernel's `Trick` and a row's accessories are different enums, so that `match` stays, six arms in each `wear` proc. Flair keeps the trick it is trying as a `sequencer.Trick`, the type the song stores, and starts from the pattern's own. Each part stands on its own line (**Revision 6 (2026-11-10, leaf `loCO0j`; rulings ▸ Thirty-ninth round 2 to 4, [questions 95 to 97](11-open-questions.md), option b each):** the sprites wrapped inside their variant lists, since a line break before `part` ended the declaration; a part's enum could not be written, so `wear` turned each number into a variant with a `match` of up to four arms and Flair turned its trick's number into a `Trick` with a `fn` of six; Flair also started its trick at `plain` whatever the pattern held, so the first press of up re-dressed the row with no trick).

**The cast.** The program's `CAST` holds the fifteen creatures' `Inst`s in the roster's order ([the interface](../2026-11-10-music-app-interface.md) ▸ Flair, the tricks and the band, 5): five pulse, five wave, five noise. `Song.lineup` is each row's creature counted within its family, and `cast_in` copies its `Inst` into `Song.insts`, at a new song and whenever Chooser changes the row's creature; Chooser's right steps through the family, and the two pulse rows never hold the same creature (rulings ▸ Thirty-sixth round 35). The values are spike S15's as Ben heard them (all but Breadcat's, whose kit is new since Revision 1945) (rulings ▸ Eighty-fourth round 7; [the finding](../2026-11-14-spike-s15-audition.md) ▸ The cast), in the kernel's units: S15's octave is `low` (pulse from C4, 36; the wave from C2, 12), and a wave creature's three levels and stage ticks are its envelope's level, way and pace. Squirrel's hits are 16, 16 and 6 256ths of a second, lengthened from 6, 6 and 2 after Ben listened (**Revision 1940 (2026-11-28):** the noise creature was called Ketchup; Ben renamed it Squirrel, and its sound is unchanged). (**Revision 37 (2026-11-14, leaf `ynf9wH`):** the program named three placeholder creatures a row, Froggy, Mimi and Moss and so on, stepped `lineup` modulo 3, and only said in a comment that it copies an `Inst` from its own cast, which did not exist.) (**Revision 1945 (2026-11-28, leaf `FBe6ZI`):** Ben moved Breadcat from the pulse to the noise family, evening the families at five each. It is appended after Squirrel, so the noise family's stored indices 0 to 3 keep their creatures; its three-drum kit is new (rates 33, 43 and 55 with lengths 20, 6 and 4), so it is the one creature S15 never heard; `crates/ldh-std/tests/it/cast_s15.rs` compares the other fourteen by name. A saved song's `lineup` is an index within a family: a pulse row saved at 3 or 4 now shows Huggy or Zoey, one saved at 5 clamps to Zoey, and a noise row's 4 is Breadcat.)

**It runs.** (2026-11-30: the app is now Stuffie Shuffle, in the stuffieshuffle repo, with its art, fonts, mockup and generators; this repo keeps a frozen copy, and the `scripts/` and `examples/music/` paths named in this part are that repo's.) The program above is `fixtures/band/music.ldh` and `scenes.ldh`, word for word but for a header comment, with seventy-nine test blocks of its own in `tests_*.ldh` (**Revision 1970:** seventy-nine); ldh-interp's tests check it clean, pass its test blocks, and walk the four scenes pressing every button each gives, with and without the placement's tables (`music_app.rs`). `scripts/music_s12_compare.py`, retired with S12's ROM on 2026-11-20 (git history keeps both), played spike S12's song into it through the creature view and compared it with S12's ROM by behavior: the same notes start on the same steps on the same voices in the same places over the first 61 steps and after a pause, with down, A, B, up and Start pressed on the same steps on both; the harmony sounds an octave above S12's and the bass an octave below, the cast's `low` (▸ The cast), and steps begin up to a frame apart, since `sequencer.resume` keeps the remainder of the step it paused in where S12 resets it. Where they differ by design: up and down go round the four rows here and stop at the ends in S12; A on an awake creature opens its view here and does nothing in S12; left, right and Select do nothing in S12. Every scene change clears the whole hardware map, since no scene declares a map ([question 456](11-answered-questions.md#456-how-a-seamless-starts-map-draw-is-shaped-found-2026-11-14-leaf-3677ry--ruled-2026-11-15-rulings--eighty-eighth-round-5-as-built-b-draws-nothing) (b)): about eight ticks of `loading` before any stream set, so a Select pressed in Begin's change, the first eight ticks after power-on, changes nothing. (**Revision 43 (2026-11-14, leaf `cCaLig`):** the sprites named a sheet per row, `lead.png`, `lead-hats.png` and so on, which did not exist; the art is a set of sheets per creature (`examples/music/art/`), and a parted sprite's sheet holds its first part's variants down (09 ▸ Sprite parts), so the sprites now name a sheet per family, which `python3 -I scripts/creature_art.py assemble` writes from the creatures' sheets, keeping the two poses the sprites declare and putting a clear `plain` cell before the five tricks; [question 481](11-answered-questions.md#481-the-art-is-drawn-a-sheet-per-creature-a-parted-sprite-reads-a-sheet-per-family-found-2026-11-14-leaf-ccalig--ruled-2026-11-14-rulings--eighty-sixth-round-11-a) and [question 482](11-answered-questions.md#482-the-art-draws-three-poses-the-program-declares-two-found-2026-11-14-leaf-ccalig--ruled-2026-11-14-rulings--eighty-sixth-round-13-stored-once-three-poses).) (**Revision 44 (2026-11-14, leaf `cCaLig`):** Flair's up went round four hats on every row, `(hat + 1) % 4`, so a pulse row's fourth press stored timbre 3, which `wear` and the sound both clamp to the half hat it already wore, and a drum row's third and fourth pressed nothing new; it now goes round the row's own hats, `HATS`, three, three, four and two (the interpreter's test M14).) (**Revision 45 (2026-11-14, rulings ▸ Eighty-sixth round 13, [question 482](11-answered-questions.md#482-the-art-draws-three-poses-the-program-declares-two-found-2026-11-14-leaf-ccalig--ruled-2026-11-14-rulings--eighty-sixth-round-13-stored-once-three-poses), leaf `4g19Pd`):** the sprites declared `(rest, sing)` and each actor showed `sing` while its note sounded and `rest` otherwise; they now declare `(rest, sing, change)`, the third pose every creature's sheet already drew (the interface's mouth half open between notes), and each actor keeps `shut`, the ticks of `change` still to show, set to `CLOSING` while it sings. Of the rules that read as "between notes", this is the simplest that needs no look ahead into the pattern: a short close after every note, which back-to-back notes, sounding without a gap, do not show. `python3 -I scripts/creature_art.py assemble` keeps all three poses, and the interpreter's test `a_row_half_closes_its_mouth_between_notes` plays a note into each row and watches the frames: never `rest` straight from `sing`, never `change` but after `sing`, and at most four ticks of it. The part tiles the host gives in `music_app.rs` are now three poses' and count two tiles for each 8 × 16 unit a part draws in (09 ▸ Sprite parts, Revision 25): 48, 18 and 48 for the pulse rows' who, hat and trick, 48, 12 and 48 for the bass and the drums; they were two poses' 8 × 8 tiles, 32, 12 and 28 for the pulse rows, 32, 8 and 28 for the bass and 32, 8 and 26 for the drums.) (**Revision 46 (2026-11-14, rulings ▸ Eighty-sixth round 14, question 483 (b), leaf `at5QCi`):** frames now share a cell's video-memory slot where they draw the same unit (04 §7 ▸ Sprite parts, Revision 168), so the host's counts are two tiles for each slot a part draws in: 32, 14 and 32 for the pulse rows' who, hat and trick, 24, 4 and 24 for the bass and the drums; the four sprites take 112 object tiles, where a slot per cell took 192 (`python3 -I scripts/creature_art.py check examples/music/art`).) (**Revision 1971 (2026-11-29, leaf `q0fn4I`):** the program is `music.ldh` and `scenes.ldh` beside it, and its seventy-nine test blocks are `tests_band.ldh`, `tests_notes.ldh`, `tests_held.ldh`, `tests_drums.ldh`, `tests_chooser.ldh`, `tests_flair.ldh`, `tests_options.ldh` and `tests_view.ldh`; `music.ldh` was 3,326 lines, 2,230 of them the tests. The scenes are one file because their declaration order is their index in the ROM, and a folder's files are read sorted, so four files named for their scenes would renumber them; the ROM is byte for byte the same and bank 0 reads 16,123 of 16,384.)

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

proc volume(level: Level) {                  // the wave voice's volume, changed now without restarting its note; a stopped note stays silent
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

- **strike:** write the voice's bytes in order, the last with the start bit (bit 7) added. The start bit is never kept in the image, so a later tune cannot restart a note. For the wave voice, only if a new shape is waiting, load the 16 `cells` bytes first: while the voice is idle by the account below, with its DAC left on; while it is active, turn it off, load, turn it on (Revision 47). Then write.
- **tune:** write the two period bytes; on pulse one write its sweep byte first, and on the wave voice its volume byte first, so that a tune can stop a slide and `sound.volume` can step the wave's level without a new note.
- **stop:** on a pulse voice or noise, write $08 to the envelope byte (level 0, way up) and then the start bit alone to the last byte, which restarts the voice silent with its DAC on; on the wave voice write 0 to the volume byte, then $FF to its length byte (NR31) and the image's period-high byte with the length bit ($40) set and no start bit (NR34), a length of 1/256 s, which leaves the voice idle within the tick (Revision 47). A stop never turns a DAC off.
- then, if the mix changed, the master volume and the pan.

**The wave voice's account** (Revision 47). The hardware layer keeps its own account of whether the wave voice is idle, counted in published ticks, and the step's Rust model keeps the same one; neither reads NR52, so the two agree by construction. The voice is idle at power-on, which turns its DAC on without a strike. A strike makes it active: with no length it stays active until a stop, and with a length of L 256ths of a second it is idle ceil((L + 1) × 15 / 64) published ticks after the strike, L = 1 counting as 256. A stop makes an active voice idle one tick after the stop. A load's strike is from idle, since the load turns the DAC off or finds the voice idle. A tune changes nothing. On it hang two rules:

- **The heal** (question 455 (d)). A wave strike made while the voice is active marks the shape possibly damaged, since on the DMG it can change wave RAM. At the first tick the voice is idle, the step writes the 16 `cells` bytes again in the wave's place among the voices, before any wave strike that tick, with no NR30 write, and clears the mark. It is skipped while a new shape waits, since that shape's load rewrites all 16, and before any shape has been loaded.
- **The idle load** (question 488): above, under strike.

> **Revision 36 (2026-11-14, leaf `ynf9wH`; rulings ▸ Eighty-fourth round 4 and 7, spike [S15](../2026-11-14-spike-s15-audition.md) ▸ Ben's ear).** Ben heard pops at notes' starts and ends in S15, which switched the wave voice's DAC off and on before every bass note and turned a voice off with a zero envelope at each rest; on the DMG a DAC switched off falls to the middle of its range, and switched on jumps back to the level for 0, a full-scale step [R: Pan Docs ▸ Audio details ▸ DACs]. So the step keeps every DAC on: a stop wrote 0 to the envelope byte or to the wave's on byte, and now restarts the voice silent ($08) or zeroes the wave's volume; a wave strike turned the voice off and on every time, and now does so only to load a new shape. At power-on the hardware layer writes $08 to the three envelopes and turns the wave voice on at volume 0, once. A tune wrote the two period bytes alone; it now writes pulse one's sweep or the wave's volume first, for the slide-in and the stepped level (`sound.glide`, `sound.volume`, ▸ The module).
>
> **What remains, and cannot be avoided by the step.** (1) A wave strike over a sounding wave note can corrupt the wave's samples on the DMG, which is why the off-and-on was there [V the driver's `play_ch3_note`, with that comment; R: Pan Docs ▸ Audio details: a start while the voice reads a sample byte rewrites the first four bytes of wave RAM]. A strike after a rest, or after a note that ended by its length, cannot, since the voice is idle; a note struck straight over another can. *Corrected 2026-11-14 by spike S16 ([finding](../2026-11-14-spike-s16-wave-heal.md)): a strike after a rest can, since the stop writes only volume 0 and leaves the voice active; only a note ended by its length, or a shape load, leaves it idle. Question 477 (a) makes the wave's stop also idle the voice (leaf `KVLqXe`, not built). The length stop is silent, but the note after it, struck from idle, opens with a full-scale sample on SameBoy, so the build waits on [question 487](11-answered-questions.md#487-the-waves-length-stop-is-silent-but-the-note-after-it-opens-with-a-full-scale-sample-build-it-drop-it-or-also-mute-that-sample-found-2026-11-14-leaf-kvlqxe-spike-s16--ruled-2026-11-14-rulings--eighty-sixth-round-17-a) (S16 ▸ The length stop, measured). *Built in Revision 47 (question 487 (a)): the wave's stop is the length stop, so a strike after a rest is from idle and cannot corrupt; a note struck straight over another still can, and the step heals it at the first tick the voice is idle, the next rest, rather than at the next change of hat. S16 also measured the rate as 2/(2,048 − period) a strike for an even timer length and 1/(2,048 − period) for an odd one, and the damage as 1, 4 or 5 bytes.* If the window is one beat of the voice's 2,097,152 Hz timer, that is about 1 strike in (2,048 − period) [I]: 1 in 1,000 at C2, 1 in 500 at C3, 1 in 125 near C5. The damage lasts until the next shape is loaded, at the next change of hat. The Game Boy Color does not have the fault [R]. Ben accepted it ([question 455](11-answered-questions.md) (a); rulings ▸ Eighty-sixth round 1). (2) A loaded shape still switches the wave's DAC, a click at a change of hat, and so does power-on. *Revision 47: only a shape loaded while the voice is active, a hat changed on a note struck straight over a sounding one; one loaded after a rest goes in with the DAC on, with no click (question 488). Power-on still does.* (3) A note's own start and cut are steps in the signal, and the wave voice has only four volumes, so its stepped level moves in steps. (4) What S15's WAVs carried and a Game Boy does not: gbcli runs SameBoy with its high-pass filter off, so a DC step reaches the WAV raw; `scripts/wav_highpass.py` applies the hardware's filter to a render, and a render is judged after it.

> **Revision 40 (2026-11-14, leaf `wTXM7d`).** The step's model is `ldh_target::sound::SoundStep`, whose writes are the trace's `sound`. Where this list was open it reads as [question 466](11-open-questions.md) records: a wave strike with a shape waiting writes NR30 $00, the 16 samples to $FF30–$FF3F, NR30 $80, then the voice's five bytes, NR30 again among them; a shape published without a strike waits in the hardware layer until the wave's next strike loads it; voices are written pulse one, pulse two, wave, noise, then the mix, NR50 before NR51; a mix change alone writes the mix. *Revision 47: the off and on is now only for a load while the voice is active by the step's account; while it is idle the samples go in with the DAC left on ([question 488](11-answered-questions.md#488-a-shape-loaded-while-the-wave-voice-is-idle-needs-no-dac-switch-found-2026-11-14-leaf-kvlqxe-spike-s16--ruled-2026-11-14-rulings--eighty-sixth-round-16-yes)).*

> **Revision 47 (2026-11-14, leaf `KVLqXe`; rulings ▸ Eighty-sixth round 8, 10, 16 and 17; questions 455 (d), 477 (a), 487 (a), 488; spike [S16](../2026-11-14-spike-s16-wave-heal.md)).** Three changes to the wave voice, built in `ldh_target::sound::SoundStep` and so in the trace's `sound`. (a) Its stop adds the length stop: S16 found that volume 0 alone leaves the voice active, and that the length stop is sample-identical to it, the voice idle within 3 ms at every phase measured (2.2 ms at most over 32 phases, 3.0 ms for a note whose length was already on). (b) The heal: S16 showed the fault on SameBoy's DMG-B and that 16 bytes written while the voice is idle, its DAC on, land and change the output by nothing, sample for sample. (c) The idle load: S16's part 5 loaded a different shape the same way, and it landed and made no step, where the load with the DAC switched made one (step 2,758 after the high-pass). The account's numbers are S16's [V, measured on SameBoy, part 5]: notes of 4 to 200 256ths went idle within their nominal length, with 5.3 ms or more to spare against the account; a note of length 1 struck while its length bit was off stayed active over 875 ms, since SameBoy's NR34 clocks a newly enabled length at once when the APU divider's low bit is 1 and a start then reloads it to 255 [V apu.c ▸ NR34], so L = 1 counts as 256; and the account's +1 covers the handler's 1.2 ms of jitter in when the step runs (▸ Timing and the oracle) [I: ceil((L + 1) × 15 / 64) ticks is at least (L + 1)/256 s, since a tick is 1/59.73 s, more than 64/15 of 1/256 s, and a note of length L ends within L/256 s]. A lag frame only adds time, so counting published ticks errs late, the safe way. What follows: a strike after a rest is from idle and cannot corrupt; a note struck straight over another still can, and heals at the next rest rather than the next change of hat; a hat changed after a rest loads with no click. The cost: every wave note after a rest is struck from idle, which on SameBoy opens with one full-scale sample (S16 ▸ The length stop, measured); Ben heard no difference (question 487 (a)). `sound.volume` after a stop no longer brings the note back, since the voice is idle; `std.sequencer` never asks it to (its `settle` steps the level only while its track's note sounds and is heard). Not checked on a real DMG.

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

> **Revision 38 (2026-11-14, leaf `uPHx0j`; review rv87 of Revision 35).** Four defects in the handles, each with a test that failed first (`crates/ldh-std/tests/rv87_sequencer_probes.ldh`, the reviewer's, and `sequencer_sound.ldh` S7, V7, V8):
>
> - **A creature changed mid-slide cut pulse one off.** `settle` landed the slide with the song's creature as it stood then, so a program that changed it (the app's `cast_in`, while Huggy slid down) stopped the sweep with the new creature's way, `.up`, and clearing the way bit after a downward step turns pulse one off [V S15]. `Track` now keeps the running slide's landing tick and way (`land`, `way`, which replace `gliding`), set when `sing` glides, so the slide lands when its own ticks are up, with its own way.
> - **A slide that crossed a bar into a pattern where the part sits out never landed**: `settle` returned on `part.resting` before the landing, and the sweep dived for the rest of the note. The landing now comes first.
> - **A wave woken mid-note sounded.** `sit` stopped the voice and left the note, and `settle`'s next stage wrote the wave's volume, whose tune mark sounds the voice again; a note struck while the part sat out, the bar then turning to a pattern where it plays, did the same. `Track.heard` says the voice was struck for this note: `sing` sets it, `strike`, `hush` and `sit` clear it, and `settle`'s level and `carry`'s tunes need it.
> - **A slide longer than 15 ticks overshot.** `sound.glide` measures the start from at most 15 ticks, and `settle` ran the sweep for `land`; `sing` now passes `min(land, 15)` and lands there.
>
> `Track` is 20 bytes, was 18, and the player 89, was 81 (▸ Cost). `WAVER`'s comment said 16ths of a semitone; its units are 64ths (`WAVER << (wobble + 2)` 256ths). The cast is held to S15's by `crates/ldh-std/tests/it/cast_s15.rs`, which reads `CAST` here and `fixtures/roms/s15/cast.asm`.

> **Revision 39 (2026-11-14, leaf `V0CEwC`; rulings ▸ Eighty-fourth round 8, 05-runtime-kernels.md ▸ Kernels).** Ben: "Kernels should provide general functionality, which apps can compose however they see fit. The sequencer should be able to do much simpler and much more sophisticated things based on how the user calls into it." The kernel was the music app's: a `Song` of eight patterns of four parts of sixteen steps, a `Player` of four tracks that held the pattern shown and heard, and the app's rules and words. Now it is a step sequencer the program shapes:
>
> - **Kept:** the step timing (a tempo in 256ths of a tick, its remainder carried), the scales and the key, the instrument with each family's handles, the six tricks, note editing (`put`, `clear`, `tap`, `hold`, `lift`, `preview`, `sit`) and the queries (`sounding`, `tone`, `keys`, `key_of`, `octave_of`).
> - **The shape is the program's.** `Song`, `Pattern` and `Player` are gone. The program declares the parts it plays, and `perform(&track, clock, key, inst, part, voice)` plays one part on one voice; `step(&clock)` runs first each tick, and `Clock` holds the tempo (was `Song.tempo`, an index into `TICKS`), the bar's size, 1 to 16 (was always 16), and the place (was `Player`'s). `Key` is the root and scale (were `Song.key` and `Song.scale`). A track's voice is a `sound.Voice`, not a part's index, so any voice can play any part. A place runs to 31 (`TOP`), was 13 (`top`), and the fourteen rows are the music app's; `tone` takes a `Key` and keeps `low` at most 84, and `key_of` and `octave_of` loop up to 16 times for the higher semitones. A clock's tempo 0 is 120 beats a minute and its size 0 is 16, so a clock declared without an initializer, which the interpreter starts as zeros, plays (TG-2).
> - **Moved into the music app's program:** the untouched-pattern-plays-its-source rule (`shown`, `source`, `turn_to`, `claim`, and the pattern asked for), `shift`, `reset`, `rewind`, `erase` (the Stage's B held while playing), `bop`, `awake`, `dress` and `Song.lineup`; `Part.hat` is `Part.timbre`, and the app calls it a hat. `steer`, `wrapped` and `Cursor` are gone: the app never called them. `row_tone` is `tone`; `blank` takes a part.
> - **What is not the program's yet: a part's sixteen steps.** A record's array size is fixed where it is declared and LoadHigh has no record generic over a size, so the kernel's `Part` holds 16 steps and a bar plays 1 to 16 of them; a longer phrase is two parts played in turn. [Question 470](11-open-questions.md) asks whether to leave it.
>
> Two programs show the range (▸ Two programs): a beeper of one part on pulse one, and a waltz of three twelve-step bars chained into an eight-bar song on three voices, with a key change. The music app's program (▸ What it looks like in a program) is the third, and its sizes, 8 patterns, 4 parts, 16 steps and 14 rows, are its own. The kernel is 480 lines, was 607 (this said 618 until Revision 42; review rv88b). The tests in `crates/ldh-std/tests/sequencer_sound.ldh` and `rv87_sequencer_probes.ldh` drive it through a two-pattern shape of their own, and gain C1 to C6 for the clock's size and tempo, `put` round a short bar and the place's cap.

> **Revision 42 (2026-11-14, leaf `QbTHVs`; review rv88b).** Three defects in a shape other than the music app's, and one in every shape:
>
> - **Sync lost a note on a short bar's last step.** A note on a beat is held back when the next step is empty, and was picked up on a step whose `k & 3` is 1; in a bar of 5, 9 or 13 the last step is a beat and the next is step 0, so the note was held and never sounded. `begin` now picks up the step before, round the bar, when that step is a beat with a note: the same test that held it back.
> - **A bar made smaller played outside itself.** `step` moved the clock on with the old size, so a bar shrunk to 8 on step 11's last tick played step 12, and one shrunk earlier in the step went on to step 4 (`ahead`'s `11 % 8 + 1`). The clock now goes on from the bar's first step when the step it would play is past the bar's last (`within`), at a step's first tick and when it moves on; `tap` and a paused `hold` read the clock's step the same way.
> - **`put` past the bar's size cut an earlier note to nothing.** `vacate` measured round the bar and `put` wrote at `k & 15`, outside it. A step past the bar's last is now its last, in `put` and `clear` alike, as a place past `TOP` is `TOP`.
> - **A creature changed mid-note changed the note.** `settle` stepped a wave note's level with the new `Inst`'s envelope and `carry` tuned an arp from the new `low` and wavered with the new `wobble`, though the Chooser says a new creature is heard from the row's next note. `strike` now records the three in the track (`env`, `low`, `wobble`), and `settle` takes no `Inst`. `Track` is 25 bytes, was 20, and the music app's clock and tracks 113, was 93 (▸ Cost).
>
> Tests: review rv88b's probes run in the suite (`crates/ldh-std/tests/rv88b_probes.ldh`); C6 now walks the clock from step 14 to 15 and round, since setting the step to 15 passed with a bar of 0 read as 15; C7 to C13 cover the 6-back echo round a short bar, a late tap on a short bar's last step, a part brought in mid-note leaving its waver still, `hush` clearing a landing, a shrunk bar, a step past the bar, and a waver kept through a change of creature. Two app words left the kernel's comments.

Records hold the music and the engine's state, procs step and edit; the kernel owns no state and no loop (05 ▸ Kernels). **The program shapes the music** (05-runtime-kernels.md ▸ Kernels; Revision 39): it declares the parts it plays, in whatever patterns, songs and order it likes, the instruments, a key, a `Clock`, and a `Track` for each voice it plays, and calls `step` and then `perform` for each track from its own `every frame`. **The kernel draws nothing and reads no button**: the screens and the buttons are the program's, and the kernel answers what they need to know (whether a track sounds, a place's semitone and its name).

**The pieces.** A **part** is one voice's notes for a bar: up to sixteen **steps**, its timbre, its trick and whether it sits out. A step is empty or starts a note, and a note has a length in steps. A **clock** keeps time: the tempo in 256ths of a tick a step, the bar's size (1 to 16 steps; after the last comes the first), whether it plays, and the step it stands on. A **track** is one voice's engine: what it sounds, its trick's state, and a held key's writing. An **instrument** (`Inst`) is how a voice sounds, and a **key** the root and the scale. A tune declares one part, one clock and one track (▸ Two programs, the beeper); the music app declares eight patterns of four parts and four tracks (▸ What it looks like in a program; **Revision 1950:** twelve, eight in `piece` and four in `later`; **Revision 1980:** sixteen, all in `piece`); a song chained from bars is the program's list of which part plays when (▸ Two programs, the waltz).

**A note is a place in the scale, not a pitch.** A step holds a place 0 to 31 (`TOP`), counted up the key's scale from the instrument's `low`; how many rows a screen offers is the program's (the music app's piano roll has fourteen). The key has a root and a scale; changing either re-voices every note and breaks none (rulings ▸ Thirty-sixth round 15). Seven-note scales span two octaves in fourteen places, the five-note one nearly three. On the noise voice a place is a drum: 0 the kick, 1 the snare, 2 the closed hat, 3 the open hat, 4 the tom, 5 the crash (**Revision 1965:** was three).

**Three things make a part's sound, and each has one home** (the interface's proposal 1):

| what | where it lives | what it is |
|---|---|---|
| the instrument | an `Inst` the program passes to `perform` | how a note starts and fades (an envelope and a length), a waver, how low place 0 sits, and its family's own handle: a slide-in on pulse one, a stepped level on the wave, a drum kit on noise (Revision 35). The music app keeps one a row in its song and copies a creature's in from its cast |
| the timbre | `Part.timbre` | on a pulse voice the duty (0 a half, 1 a quarter, 2 an eighth); on the wave 0 a triangle, 1 the creature's own `Inst.shape`, then a saw, a round and a square (2 to 4); on noise the kind (0 hiss, 1 buzz). The music app calls it a hat. *(Changed 2026-12-01, leaf QGYf0R, for Stuffie Shuffle: the pulse order was eighth, quarter, half and the wave's four shapes were 0 to 3.)* |
| the trick | `Part.trick` | one behavior over the part's notes, below |

**One voice, one track.** `perform` plays a part on the voice it is given, and the voice picks the family: `.pulse1` and `.pulse2` take a duty, pulse one alone a slide-in; `.wave` a shape and a stepped level; `.noise` a kit. A program gives each voice it plays a track of its own (the wave's track remembers which shape is loaded), and declares those voices in each scene that plays them (04 §7a).

```ldh
// std.sequencer. Notes in a scale, played on the voices step by step, a step kept to 256ths of a tick.
// The program shapes the music: it holds the parts, in whatever patterns, songs and order it likes.
use std.sound

enum Scale { major, minor, penta, blues, dorian, phrygian, lydian, mixolydian, aeolian, locrian, harmonic_minor }
enum Trick { plain, arp, echo, swing, bend, sync }

record Step { note: u8 = 0, len: u8 = 0 }    // note: a place plus 1 (a drum, 1 to 6), 0 empty. len: steps it lasts
record Part {                                // one voice's notes for a bar of up to sixteen steps
  steps: Step[16],
  timbre: u8 = 0,                            // pulse: 0 half duty, 1 a quarter, 2 an eighth; wave: 0 triangle, 1 the creature's own `Inst.shape`, 2 saw, 3 round, 4 square; noise: 0 long hiss, 1 short buzz (more stays at the last)
  trick: Trick = .plain,
  resting: bool = false,                     // sitting out: silent, its notes kept
}
record Drum { rate: u8 = 32, pace: u8 = 2, length: u8 = 0 }   // `sound.noise`'s rate (32 or more), its fade, its length
record Inst {                                // how a voice sounds: one family's handles, the rest unused
  env: sound.Env = sound.Env(),              // how a note starts and fades; the wave steps its level so (`settle`)
  length: u8 = 0,                            // 0 rings for the note's steps; else the note ends itself, in 256ths of a second
  wobble: u8 = 0,                            // 0 steady; 1 to 3, a deeper waver
  low: u8 = 36,                              // the semitone of place 0 in the key of C; 36 is C4
  shape: u8 = 0,                             // wave only: the creature's own shape, a part's timbre 1: 0 organ, 1 reed, 2 bell, 3 warm, 4 narrow (more stays at narrow)
  slide: sound.Sweep = sound.Sweep(),        // pulse one only: the sweep each note slides in on; pace 0, none
  land: u8 = 0,                              // ticks the slide runs before the note's own pitch takes over, at most 15
  kit: Drum[6] = KIT,                        // noise only: the kick, the snare, the closed hat, the open hat, the tom and the crash
}
record Key { root: u8 = 0, scale: Scale = .major }   // root: semitones above C, 0 to 11
record Clock {                               // a tick clock: tempo in 256ths of a tick a step
  tempo: u16 = 0,                            // 256ths of a tick a step, 256 or more; 0 is 120 beats a minute: clk.tempo = TICKS[i] is 60 + 10 * i bpm
  size: u8 = 0,                              // steps in a bar, 1 to 16, 0 for 16: after the last, the first
  playing: bool = false,
  fresh: bool = false,                       // this tick began a step
  at: u8 = 0,                                // the step this tick played
  step: u8 = 0, left: u8 = 0, span: u8 = 0, frac: u8 = 0,   // step: played, or begun next once its last tick has passed; left: ticks still to come in it; span: its ticks; frac: 256ths carried on
}

record Track {                               // one voice's engine: the program keeps one for each voice it plays
  note: u8 = 0,                              // the place sounding, plus 1; 0: nothing
  next: u8 = 0,                              // the place about to be struck, plus 1
  left: u8 = 0,                              // steps the note still lasts
  soft: u8 = 0,                              // an echo: 1 at half the level, 2 at a quarter
  age: u8 = 0, delay: u8 = 0,                // ticks into the step; the tick a held-back note starts on
  phase: u8 = 0, turn: u8 = 0,               // the arp's member; the waver's angle
  pitch: u16 = 0, bend: u16 = 0, under: bool = false,   // the note's pitch; how far a bend has to go, and from which side
  rec: u8 = 0, skip: bool = false,           // the step a held key is writing, plus 1; a tapped note its step must not strike twice
  loaded: u8 = 0,                            // the wave's shape in the voice (`wave_shape`), plus 1
  since: u8 = 0,                             // ticks since the note was struck
  land: u8 = 0, way: sound.Way = .up,        // the tick its slide lands on, 0 none, and the sweep's way
  heard: bool = false,                       // the voice was struck for this note, so `settle` and `carry` may move it
  env: sound.Env = sound.Env(), low: u8 = 36, wobble: u8 = 0,   // the instrument's, as the note was struck: a new one is heard from the next
}

let MAJOR: u8[7] = [0, 2, 4, 5, 7, 9, 11]
let MINOR: u8[7] = [0, 2, 3, 5, 7, 8, 10]         // natural minor, the mode called aeolian too
let PENTA: u8[5] = [0, 2, 4, 7, 9]
let BLUES: u8[6] = [0, 3, 5, 6, 7, 10]
let DORIAN: u8[7] = [0, 2, 3, 5, 7, 9, 10]
let PHRYGIAN: u8[7] = [0, 1, 3, 5, 7, 8, 10]
let LYDIAN: u8[7] = [0, 2, 4, 6, 7, 9, 11]
let MIXOLYDIAN: u8[7] = [0, 2, 4, 5, 7, 9, 10]
let LOCRIAN: u8[7] = [0, 1, 3, 5, 6, 8, 10]
let HARMONIC: u8[7] = [0, 2, 3, 5, 7, 8, 11]     // the harmonic minor: a natural minor with a raised seventh
let TOP: u8 = 31                             // the highest place: six octaves of the five-note scale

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

// The creatures' own shapes, an `Inst.shape` of 0 to 4, each a sum of sines round(15 * (v - min) / (max - min))
// over the 32 samples at (i + 0.5) / 32 of a turn, but the narrow pulse, which is hand-made.
let ORGAN: u8[32] = [                        // a thin organ: the first, second and fourth harmonics at 1, 1/2, 1/4
  9, 12, 14, 15, 15, 14, 14, 14, 14, 13, 12, 10, 8, 6, 6, 7,
  8, 9, 9, 7, 5, 3, 2, 1, 1, 1, 1, 0, 0, 1, 3, 6,
]
let REED: u8[32] = [                         // a clarinet: the odd harmonics 1, 3, 5, 7 at 1/n, so a squared-off, hollow wave
  11, 15, 15, 14, 14, 15, 15, 14, 14, 15, 15, 14, 14, 15, 15, 11,
  4, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 4,
]
let BELL: u8[32] = [                         // bell-ish: the second harmonic strongest, with the fourth and sixth over the first (0.6, 1, 0.6, 0.4)
  11, 15, 15, 13, 11, 11, 12, 11, 9, 8, 8, 8, 5, 2, 2, 5,
  10, 13, 13, 10, 7, 7, 7, 6, 4, 3, 4, 4, 2, 0, 0, 4,
]
let WARM: u8[32] = [                         // a mellow saw: the first four harmonics at 1/n, alternating, so it has none of the saw's buzz
  8, 8, 8, 9, 10, 11, 11, 11, 11, 11, 13, 14, 15, 15, 13, 9,
  6, 2, 0, 0, 1, 2, 4, 4, 4, 4, 4, 5, 6, 7, 7, 7,
]
let NARROW: u8[32] = [                       // a pulse a sixth of a cycle wide, a half step on each edge: thin and nasal
  0, 0, 0, 8, 15, 15, 15, 15, 15, 15, 8, 0, 0, 0, 0, 0,
  0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
]
let SHAPES: u8[9][32] = [TRIANGLE, SAW, ROUND, SQUARE, ORGAN, REED, BELL, WARM, NARROW]   // `wave_shape`'s numbering

// A kit: kick, snare, closed hat, open hat, tom, crash. The last three are the three the kernel
// used to hold from the first (Revision 1965): the open hat is the closed hat's rate and pace held
// 24 ticks longer, the tom the snare's rate five lower with 12 longer, and the crash the closed
// hat's rate with the fastest fade and 42 longer, so the default kit sounds as it did. A noise
// strike sounds after 15 beats of its clock, so a rate below 32 waits longer than a short hit lasts
// (rate 14 waits 290 ms) and is raised to 32.
let KIT: Drum[6] = [
  Drum(rate: 32, pace: 2, length: 40), Drum(rate: 38, pace: 2, length: 28),
  Drum(rate: 56, pace: 1, length: 8), Drum(rate: 56, pace: 1, length: 32),
  Drum(rate: 33, pace: 2, length: 34), Drum(rate: 56, pace: 1, length: 50),
]
let SLOWEST: u8 = 32
let WAVER: u8[8] = [4, 6, 8, 6, 4, 2, 0, 2]  // a triangle around 4, in 64ths of a semitone << wobble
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
// ---- starting and stopping -----------------------------------------------------------------

proc resume(inout c: Clock) {                // play on from the start of the step the clock is at
  c.left = 0
  c.playing = true
}

proc halt(inout c: Clock) {                  // pause, keeping the place; the program hushes its tracks
  c.playing = false
}

proc blank(inout pt: Part) {                 // an empty part, plain and playing
  for k in 0..16 { pt.steps[k] = Step() }
  pt.timbre = 0
  pt.trick = .plain
  pt.resting = false
}

proc hush(inout t: Track, v: sound.Voice) {  // end a track's note and silence its voice
  t.note = 0
  t.left = 0
  t.delay = 0
  t.bend = 0
  t.rec = 0                                  // a key still down plays nothing more until it is pressed again
  t.skip = false
  t.land = 0
  t.heard = false
  sound.stop(v)
}

fn bar(size: u8) -> u8 {                     // the steps in a bar of `size`: 1 to 16, and 0 is 16
  if size == 0 { return 16 }
  return min(size, 16)
}

fn within(k: u8, size: u8) -> u8 {           // step k in a bar of `size`: past its last, the first
  if k >= bar(size) { return 0 }
  return k
}

fn ahead(k: u8, n: u8, size: u8) -> u8 {     // the step n after step k, round a bar of size steps
  let m = bar(size)
  return ((k % m) + (n % m)) % m
}

fn behind(k: u8, n: u8, size: u8) -> u8 {    // the step n before step k, round the bar
  let m = bar(size)
  return (((k % m) + m) -| (n % m)) % m
}

// ---- the engine: once a tick -------------------------------------------------------------

proc step(inout c: Clock) {                  // first, each tick: a step begins when the last has ended
  c.fresh = false
  if !c.playing { return }
  if c.left == 0 {
    c.fresh = true                           // a step's first tick: every track reads it
    c.step = within(c.step, c.size)          // a bar made smaller goes on from its first step
    let tempo = if c.tempo == 0 { TICKS[6] } else { clamp(c.tempo, 256, 65024) }
    let total = tempo + (c.frac as u16)
    c.span = (total >> 8) as u8              // the whole ticks; the 256ths are carried to the next step
    c.frac = (total & 255) as u8
    c.left = c.span
  }
  c.at = c.step
  c.left -= 1
  if c.left == 0 { c.step = within(c.step +| 1, c.size) }   // the bar loops
}

proc perform(inout t: Track, c: Clock, key: Key, inst: Inst, part: Part, v: sound.Voice) {   // then each track
  settle(&t, part, v)                        // paused too: a previewed note lands
  if !c.playing { return }
  if c.fresh {
    begin(&t, c, key, inst, part, v)
  } else {
    carry(&t, key, inst, part, v)
  }
}

proc begin(inout t: Track, c: Clock, key: Key, inst: Inst, part: Part, v: sound.Voice) {   // a step's first tick
  let k = c.at & 15
  t.age = 0
  t.delay = 0
  if t.rec != 0 {                            // a key is held: the track listens to the key alone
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
    if t.left == 0 && t.note != 0 { hush(&t, v) }   // its note has run its steps
  }
  var st = part.steps[k]
  var soft: u8 = 0
  if part.trick == .sync {
    if (k & 3) == 0 && st.note != 0 && part.steps[ahead(k, 1, c.size)].note == 0 { return }   // held back a step
    let j = behind(k, 1, c.size)
    if (j & 3) == 0 && st.note == 0 && part.steps[j].note != 0 { st = part.steps[j] }   // the beat's note, one late
  }
  if part.trick == .echo && st.note == 0 && t.note == 0 {
    st = part.steps[behind(k, 3, c.size)]    // the step 3 back, round the bar
    soft = 1
    if st.note == 0 {
      st = part.steps[behind(k, 6, c.size)]  // 6 back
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
  strike(&t, key, inst, part, v)
}

proc strike(inout t: Track, key: Key, inst: Inst, part: Part, v: sound.Voice) {   // start the track's next note
  let was = t.pitch
  t.note = t.next
  t.phase = 0
  t.bend = 0
  t.since = 0
  t.land = 0
  t.heard = false                            // `sing` strikes it; a part sitting out leaves it unheard
  t.env = inst.env
  t.low = inst.low
  t.wobble = inst.wobble
  if v != .noise {
    t.pitch = sound.pitch(tone(key, inst.low, t.note -| 1))
    if part.trick == .bend && was != 0 {
      t.under = was < t.pitch
      t.bend = if t.under { t.pitch -| was } else { was -| t.pitch }
    }
  }
  if part.resting { return }
  sing(&t, inst, part, v)
}

proc sing(inout t: Track, inst: Inst, part: Part, v: sound.Voice) {   // strike the voice: its sound, timbre and level
  t.heard = true
  var e = inst.env
  e.level = softened(e.level, t.soft)
  let p = bent(t.pitch, t.bend, t.under)
  if v == .pulse1 || v == .pulse2 {
    let tone = sound.Tone(duty: (2 -| min(part.timbre, 2)) as sound.Duty, env: e, length: inst.length)
    if v == .pulse2 {
      sound.pulse(.two, tone, p)             // pulse two has no sweep, so no slide-in
    } else if inst.slide.pace != 0 && inst.slide.shift != 0 && inst.land != 0 {
      let land = min(inst.land, 15)          // `sound.glide` measures the start from at most 15 ticks
      sound.glide(tone, p, inst.slide, land)
      t.land = land                          // `settle` stops it
      t.way = inst.slide.way
    } else {
      sound.sweep(sound.Sweep())
      sound.pulse(.one, tone, p)
    }
  }
  if v == .wave {
    let w = wave_shape(part.timbre, inst.shape)
    if t.loaded != w + 1 {                   // the wave's samples are reloaded only when its shape changes
      load(w)
      t.loaded = w + 1
    }
    sound.wave(wave_level(e.level), p, inst.length)
  }
  if v == .noise {
    let d = inst.kit[clamp(t.note, 1, 6) -| 1]
    sound.noise(min(part.timbre, 1) as sound.Hiss, sound.Env(level: e.level, way: .down, pace: d.pace), max(d.rate, SLOWEST), d.length)
  }
}

fn softened(level: u8, soft: u8) -> u8 {     // an echo: half the level, then a quarter
  if soft == 1 { return level >> 1 }
  if soft == 2 { return level >> 2 }
  return level
}

proc settle(inout t: Track, part: Part, v: sound.Voice) {   // every tick after a strike: the slide lands, the wave's level steps
  if t.note == 0 || v == .noise { return }
  t.since +|= 1
  if t.land != 0 && t.since >= t.land {      // where the part now sits out too: the sweep must not run on
    t.land = 0
    sound.sweep(sound.Sweep(way: t.way))     // stopped with its way kept: clearing it after a downward step turns pulse one off
    sound.tune(.pulse1, bent(t.pitch, t.bend, t.under))
  }
  if v != .wave || part.resting || !t.heard { return }
  let pace = t.env.pace
  if pace == 0 { return }
  var n: u8 = 0                              // full, half and a quarter are 1, 2, 3: down is louder to softer
  if t.since == pace {
    n = 1                                    // the first pace, then the second: no division on a tick that has none to find
  } else if t.since >= pace && t.since - pace == pace {
    n = 2
  }
  if n == 0 { return }
  let first = wave_level(softened(t.env.level, t.soft)) as u8
  if first == 0 { return }
  let lv = if t.env.way == .down { min(first + n, 3) } else { max(first -| n, 1) }
  sound.volume(lv as sound.Level)
}

fn wave_shape(timbre: u8, shape: u8) -> u8 {   // the shape a wave strike needs, 0 to 8: the four plain ones, then the five creatures'
  if timbre == 1 { return 4 + min(shape, 4) }
  if timbre == 0 { return 0 }
  return min(timbre, 4) - 1                  // 2 saw, 3 round, 4 square
}

proc load(w: u8) {                           // put one of the nine shapes in the wave voice: `wave_shape`'s numbering
  let samples: u8[32] = SHAPES[w]            // a copy, so no shape is a constant argument: those share one 256-byte page
  sound.shape(samples)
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

proc carry(inout t: Track, key: Key, inst: Inst, part: Part, v: sound.Voice) {   // a step's later ticks
  t.age +|= 1
  if t.delay != 0 && t.age == t.delay {
    t.delay = 0
    strike(&t, key, inst, part, v)
    return
  }
  if t.note == 0 || !t.heard || part.resting || v == .noise || t.land != 0 { return }   // a tune would fight the sliding sweep
  if part.trick == .arp {
    t.phase = if t.phase >= 5 { 0 } else { t.phase + 1 }   // six ticks round: two for each member
    if (t.phase & 1) == 0 {
      sound.tune(v, sound.pitch(tone(key, t.low, (t.note -| 1) + (t.phase & 6))))
    }
    return
  }
  if t.bend != 0 {
    t.bend = t.bend >> 1
    sound.tune(v, bent(t.pitch, t.bend, t.under))
    return
  }
  let w = min(t.wobble, 3)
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

fn semis(sc: Scale, n: u8) -> u8 {           // semitones above the root, for n below size_of(sc)
  if sc == .minor || sc == .aeolian { return MINOR[n] }
  if sc == .penta { return PENTA[n] }
  if sc == .blues { return BLUES[n] }
  if sc == .dorian { return DORIAN[n] }
  if sc == .phrygian { return PHRYGIAN[n] }
  if sc == .lydian { return LYDIAN[n] }
  if sc == .mixolydian { return MIXOLYDIAN[n] }
  if sc == .locrian { return LOCRIAN[n] }
  if sc == .harmonic_minor { return HARMONIC[n] }
  return MAJOR[n]
}

fn tone(key: Key, low: u8, place: u8) -> u8 {   // the semitone of a place: 0 is C1, as `sound.pitch` counts
  let n = size_of(key.scale)
  var at = min(place, TOP + 4)               // an arp's top member is 4 places up
  var up: u8 = 0
  while at >= n max 8 {
    at -= n
    up += 12
  }
  return min(low, 84) + min(key.root, 11) + up + semis(key.scale, at)   // 84 is C8
}
```

**Playing it in** (rulings ▸ Thirty-fifth round 5, Thirty-sixth round 1). The program calls `tap` when the key goes down, `hold` every tick it stays down, and `lift` when it comes up, each with the part being written and the voice's track. `tap` sounds the note at once and stores it on the **nearest step**: the step being played if less than half of it has gone, otherwise the next one. While the key is down the track plays the key and not its written notes, and each new step that begins makes the stored note one step longer, unless that step holds a note, which a note never grows over (the 2026-11-26 note below). Paused, the same `tap` stores the note on the step the clock stands on; `put` writes a note of any length. **Editing a note in place** (2026-11-26, leaf `BodBhJ`): `room` is how long the note on a step may be (up to the next note or the bar's last step, never round the bar), `resize` sets its length within that (a note already longer than its room, grown by a key held round the bar, may only shorten), `repitch` moves it to another place keeping its step and length, and `touch` sounds a note already on a step and holds the key there, as `tap` does for a new one; the music app's held-A arrows are these four (`stretch`, `slide`, `play_in`). **A part holds one note at a time:** a note written inside a longer one ends the longer one there (`vacate`), so a roll drawn through `cover` and the engine never disagree, round a bar of any size. (A long note written by `put` over later notes leaves them in place; each cuts it short when it starts, in the engine and in `cover` alike.) Tapping a part that is sitting out wakes it. Which part a key writes, and what a turn of pattern does to a key held across it, are the program's: the music app ends the recording at a turn (`turn_to`).

```ldh
// ---- writing notes -----------------------------------------------------------------------

fn top(v: sound.Voice) -> u8 {               // the highest place a voice takes: six drums, or TOP
  if v == .noise { return 5 }
  return TOP
}

fn cover(part: Part, k: u8, size: u8) -> u8 {   // the step whose note sounds at step k, plus 1; 0 if none does
  let m = bar(size)
  var ago: u8 = 0
  while ago < m max 16 {
    let j = behind(k, ago, m)
    if part.steps[j].note != 0 {
      if part.steps[j].len > ago { return j + 1 }
      return 0
    }
    ago += 1
  }
  return 0
}

proc vacate(inout pt: Part, k: u8, size: u8) {   // empty step k, or end the longer note that reaches it
  let j = cover(pt, k, size)
  if j == 0 { return }
  if j -| 1 == k {
    pt.steps[k] = Step()
  } else {
    pt.steps[j -| 1].len = behind(k, j -| 1, size)   // the steps from its start to k
  }
}

proc put(inout pt: Part, size: u8, v: sound.Voice, k: u8, place: u8, len: u8) {   // write a note at step k, clamped to the bar, the voice's top place and 1 to 16 steps; a note reaching k ends first
  let at = min(k, bar(size) -| 1)            // a step past the bar's last is its last
  vacate(&pt, at, size)                      // one note at a time: a note it lands inside ends here
  pt.steps[at] = Step(note: min(place, top(v)) + 1, len: clamp(len, 1, 16))
}

proc clear(inout pt: Part, size: u8, k: u8) {   // empty a step, or end the longer note that reaches it
  vacate(&pt, min(k, bar(size) -| 1), size)
}

fn room(part: Part, k: u8, size: u8) -> u8 {   // the most steps the note at step k may last: up to the next note or the bar's last step, never round the bar
  let m = bar(size)
  let at = min(k, m -| 1)
  var n: u8 = 1
  while at + n < m max 16 {
    if part.steps[at + n].note != 0 { return n }
    n += 1
  }
  return n
}

proc resize(inout pt: Part, size: u8, k: u8, len: u8) {   // set the length of the note at step k: one step at least, its room at most; a note already longer may only shorten
  let at = min(k, bar(size) -| 1)
  if pt.steps[at].note == 0 { return }
  pt.steps[at].len = clamp(len, 1, max(room(pt, at, size), pt.steps[at].len))
}

proc repitch(inout pt: Part, size: u8, v: sound.Voice, k: u8, place: u8) {   // move the note at step k to a place, keeping its step and length
  let at = min(k, bar(size) -| 1)
  if pt.steps[at].note == 0 { return }
  pt.steps[at].note = min(place, top(v)) + 1
}

proc tap(inout pt: Part, inout t: Track, c: Clock, key: Key, inst: Inst, v: sound.Voice, place: u8) {   // sound a note now, and keep it on the nearest step
  var k = within(c.step, c.size)
  var later = false
  if c.playing {
    if c.left == 0 {
      later = true                           // that step is about to begin
    } else if c.left <= (c.span >> 1) {
      k = ahead(k, 1, c.size)                // nearer the next step than this one
      later = true
    }
  }
  let n = min(place, top(v)) + 1
  vacate(&pt, k, c.size)
  pt.steps[k] = Step(note: n, len: 1)
  pt.resting = false                         // a note played in brings the part in
  t.rec = k + 1
  t.skip = later
  t.next = n
  t.soft = 0
  t.delay = 0
  strike(&t, key, inst, pt, v)
}

proc touch(inout pt: Part, inout t: Track, key: Key, inst: Inst, v: sound.Voice, k: u8) {   // paused: sound the note already on step k and hold the key there, keeping its length
  let at = k & 15
  let n = pt.steps[at].note
  if n == 0 { return }
  pt.resting = false                         // as a tap, a note played in brings the part in
  t.rec = at + 1
  t.skip = false
  t.next = n
  t.soft = 0
  t.delay = 0
  strike(&t, key, inst, pt, v)
}

proc hold(inout pt: Part, t: Track, c: Clock) {   // every tick the key stays down: the note grows a step at a time
  let r = t.rec
  if r == 0 || (c.playing && !c.fresh) { return }
  let here = if c.playing { c.at & 15 } else { within(c.step, c.size) }
  let n = pt.steps[r -| 1].len
  if pt.steps[r -| 1].note == 0 { return }   // the note was taken out under the key
  if n >= bar(c.size) || here != ahead(r -| 1, n, c.size) { return }   // only on the step after the note's last
  if pt.steps[here].note != 0 { return }     // never over the next note
  pt.steps[r -| 1].len = n + 1
}

proc lift(inout t: Track, c: Clock, v: sound.Voice) {   // the key is up: the note ends with its step
  if t.rec == 0 { return }
  t.rec = 0
  t.left = 1
  if !c.playing { hush(&t, v) }
}

proc preview(inout t: Track, key: Key, inst: Inst, part: Part, v: sound.Voice, place: u8) {   // sound a note and keep nothing
  t.next = min(place, top(v)) + 1
  t.soft = 0
  t.left = 1
  strike(&t, key, inst, part, v)
}

proc sit(inout pt: Part, inout t: Track, v: sound.Voice, resting: bool) {   // sit a part out, or bring it in
  if pt.resting == resting { return }
  pt.resting = resting
  if resting {
    sound.stop(v)
    t.heard = false                          // its note runs on unheard: bringing the part in mid-note must not sound it
  }
}
```

**What the screens ask.** A screen draws each part and animates what plays it; these answer without drawing (a place's semitone is `tone`, above):

```ldh
// ---- what a screen needs to know -------------------------------------------------------------

fn sounding(t: Track) -> bool { return t.note != 0 }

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
  while n >= 12 max 16 { n -= 12 }
  return n
}

fn octave_of(note: u8) -> u8 {               // note 0 is C1
  var n = note
  var o: u8 = 1
  while n >= 12 max 16 {
    n -= 12
    o += 1
  }
  return o
}
```

**What the kernel does not do.** It installs no handlers and reads no button. It draws nothing: no roll, no creature, no label. It knows no creature, no screen and no song's shape: patterns, which pattern is heard, the music app's untouched-pattern rule, the beat a row bops on, a cursor, and how many patterns, parts or rows there are, are the program's (Revision 39). It does not chain parts into a song; a program does, by choosing at each bar the part it passes to `perform` (▸ Two programs, the waltz). It names no songs and has no copy, paste or undo.

### Typing notes

- *The music is read by the engine and written by the editing procs.* `perform` and `preview` take the part, the instrument and the key by value, read in place without a copy (03 ▸ Parameters); `put`, `clear`, `resize`, `repitch`, `tap`, `touch`, `hold`, `sit` and `blank` take the part `inout`; `step`, `resume` and `halt` take the clock `inout`, and `perform`, `tap`, `lift`, `preview`, `hush` and `sit` the track.
- *No argument reads what the call lends.* A call lends one part or one track and reads the rest, so a program that keeps its parts and instruments in one record reads what it passes into a `let` first: the music app's `tap_in` reads `piece.key` and `piece.insts[r]` into `key` and `who` before it lends `&piece.patterns[shown].parts[r]`. Its `run` lends `&tracks[i]` and reads `piece`, two variables.
- *Passing a track on.* `begin(&t, …)` and `carry(&t, …)` pass an `inout` parameter on, and so do `strike` and `sing`. A `Part` passed by value is 35 bytes read in place.
- *Nothing in the kernel is a task* (rulings ▸ Thirty-third round, question 66: a task copies its by-value arguments), so no part is ever copied by a call.
- *Zero is empty, or the default.* A step's note 0, `Track.note` 0, `Track.rec` 0, `Track.loaded` 0 and `Track.land` 0 all mean "none". A clock's tempo 0 is 120 beats a minute (`TICKS[6]`) and its size 0 is 16 steps, so an all-zero `Clock` is a stopped clock on step 1, and the bodies are right whether a record `var` starts as zeros or as its defaults (TG-2). (**Revision 48 (2026-11-15, rulings ▸ Eighty-eighth round 10, leaf `gmzbwX`):** this went on "the interpreter today starts a top-level record `var` written without an initializer as zeros, defaults or not"; such a `var` now starts at its defaults (03 ▸ Records), which for a `Clock` are its zeros, so a `var clock: sequencer.Clock` is unchanged, and these two rules stay.)
- *Everything is unsigned.* Subtractions are `-|`, which keeps its operands' type and stops at 0 (04 §6), since `-` on two unsigned operands would overflow below 0 and stop the interpreter: `t.pitch -| was`, and `behind`'s `((k % m) + m) -| (n % m)`, which is never below 0. A bend is a distance and a side (`bend`, `under`), and the waver is a triangle around 4 with the 4 taken back off, so no pitch is ever signed. The arp's member is `t.phase & 6`, places 0, 2 and 4, with no multiplication to overflow.
- *Ranges.* A place is at most 31 (`TOP`), and 35 with an arp, which `tone` caps, so its loop runs at most 7 times for the five-note scale; `max 8` is its bound. `tone` keeps `low` at most 84 (C8), so the highest semitone it gives is 84 + 11 + 84 + 9 = 188, inside a `u8`, and `std.sound` gives a pitch outside a voice's range the nearest it has. `total` is at most 65,024 + 255, so a step is 1 to 254 ticks; at 120 beats a minute it is 7 or 8.
- *Enums from numbers.* `min(part.timbre, 2) as sound.Duty` and `min(part.timbre, 1) as sound.Hiss` are an integer to an enum, interpreter-checked, clamped first so the check cannot fail; the three duties and the two kinds are the first members of each enum, in the hardware's order. A voice is a `sound.Voice` the program passes; the music app's `i as sound.Voice` has `i` from `0..4` or masked with `& 3`.
- *Wrapping on purpose.* The waver's angle goes round a `u8` circle, written in `u16` and masked before it is narrowed.
- *Loops.* `for` over a range is bounded by construction; `cover` looks back at most a bar; `key_of` and `octave_of` loop at most 15 times for a semitone up to 188 (`max 16`).
- *Preconditions, not checked:* one track plays one voice. A clock's step past its bar's last is read as the first (`within`), when a step begins and in `tap` and a paused `hold`, so a program may move the clock or shrink the bar at any tick; a step given to `put` or `clear` past the bar's last is its last; every index into a part's steps is below 16 (Revision 42; was a precondition that the program kept the step inside the bar).

**Bit-determinism.** Integers only. Both executors run the same `std.sound` and `std.sequencer` source; the tables are ROM constants; the engine reads no `rand`, and a step's length comes from an integer sum whose remainder is carried; and the sound step is defined write by write, so the trace's `sound` list is a function of the image and the marks.

### Cost

**Memory** [I: the sums of the records' fields, one byte for a `u8`, a `bool` and an enum, two for a `u16`]:

| what | bytes | where |
|---|---|---|
| a `Step` | 2 | |
| a `Part`: 16 steps (32), timbre, trick, resting | 35 | |
| a `Key`, root and scale; a `Clock`, tempo (2) and 8 | 2; 10 | the program's `var`s |
| a `Track` | 25 | one a voice the program plays; 20 until Revision 42, 18 until Revision 38 |
| the music app's `Pattern`: 4 parts (140) and `own` | 141 | the program's record since Revision 39 |
| an `Inst`: envelope (3), length, wobble, low, slide (3), land, kit of six drums (18) | 28 | was 6 until Revision 35, 19 until Revision 1969 |
| the music app's `Song`: key (2), tempo, lineup (4), 4 instruments of 28 (112), 8 patterns (1,128), `ver` | **1,248** | the program's `var`; 1,159 until Revision 35, 1,211 until Revision 1969; **Revision 1950:** twelve patterns now, `piece`'s 1,248 and `later`'s 564, 1,812 together; **Revision 1980:** sixteen patterns in the one `Song`, 2,376 |
| the music app's clock, 4 tracks of 25, `shown`, `source`, `asked` | 113 | the program's `var`s; 93 until Revision 42; its `Player` was 81 until Revision 38, 89 until Revision 39 |
| the beeper; the waltz (▸ Two programs) | 70; 404 | the programs' `var`s [I: a part, a clock and a track, 35 + 10 + 25; 3 bars of 3 parts, a clock, a key, 3 tracks and 2 bytes, 315 + 10 + 2 + 75 + 2]; 65 and 389 until Revision 42 |
| `std.sound`: the image 18, the samples 16, the marks 4, three more | 41 | the service's `var`s, plus a 5-byte latch in the hardware layer |
| the period table; the scales, tempos, shapes, default kit and waver; the note names | 146; 205; about 40 | ROM [I: 73 × 2; 25 + 26 + 128 + 18 + 8; 12 names of one or two letters with a pointer each] |

**Saving.** The author marks the song `saved`, so `save(slot)` copies it to the cartridge with the record's header (05 ▸ Save/SRAM). The app's four song slots are 4,992 bytes and their headers, of an 8 KB cartridge's 8,192 [I: 4 × 1,248]. (**Corrected 2026-11-26, leaf `0pGDRz`:** `save(slot)` writes every `saved` var, so a slot is the whole record, 1,222 bytes with the app's second `saved` var and the end tag, and there are five of them, 1,634 bytes apart under `save_slots: 5`; see the note of that date below.) (**Revision 1950 (2026-11-29, leaf `SvdQuG`):** three song slots and the memory, `save_slots: 4`: a slot's records are `piece` (1,248), `later` (564) and `slot` (1), 1,827 bytes with their heads and the end tag, still 2,044 apart (**Revision 1969:** `piece` grew a format byte and the record set, and the stride had room). Sixteen patterns would be 2,354 a slot and do not fit four slots in the format's first 8 KiB bank; the playtest's twelve-pattern fallback is built, and sixteen waits on question 771 (b), the save code switching RAM banks across a slot.) (**Revision 1973 (2026-11-29, leaf `EMRlIt`):** sixteen patterns, with question 771 (b) applied: `sram: 32768` and four slots of (32,768 − 16) / 4 = 8,188 bytes, 2,391 used by `piece` (1,248), `later` (1,112: patterns 9 to 16 in one `Pattern[8]`) and `slot` (1) with their heads and the end tag. The `piece` record keeps the eight-pattern type and tag a save from before the twelve-pattern song holds, so that save still opens with its key, scale, notes and lineup; a slot saved by the twelve-pattern build restores `piece` and its `later: Pattern[4]` record no longer matches `later: Pattern[8]`, so its patterns 9 to 12 open untouched — the price of one array in place of two and of the 564-byte WRAM the old `later` plus a third array did not leave room for. `sram: 32768` costs the save code ~120 bytes, and this app's bank 0 had 21 bytes of plan room: the routines now run in a bank of their own with a ROM0 trampoline at each entry point (`saves.asm`'s section is `Unit::Saves`; the three trampolines are 90 bytes), while a game whose ROM0 has room keeps the routines there and its plan unchanged. Bank 0 links at 15,907 of 16,384 (477 free).) (**Revision 1980 (2026-11-30, issue `IWYXhR`): superseded for what a slot holds.** A slot's records are `piece` (2,376, all sixteen patterns) and `slot` (1); there is no `later`, and no save from before this build opens, ▸ Revision 1980 below.) The program's cast is ROM, 420 bytes [I: 15 × 28].

**Time** [I: instruction counts for code that is not yet compiled, in the manner of 05 ▸ `props_at`, and carried from this part's first version where the work is the same; not measured; ±50%]. A frame is 17,556 M-cycles.

| piece | cost | from |
|---|---|---|
| the sound step, the most it can do | ≈ 280 M, 38 register bytes | as before: pulse 5 + 4 bytes, wave 1 + 16 + 1 + 5, noise 4, mix 2; a tune is 2 bytes, 3 on pulse one and the wave, and a stop 2, 3 on the wave (Revision 47: the length stop; was 1); a heal is 16 bytes, never in the tick of a load, so with a strike 21 (Revision 36; Revision 41: said 37 bytes and wave 1 + 16 + 5, before [question 466](11-open-questions.md) (a) built the turn-on after the samples, and a stop 2 on every voice; review rv88a) |
| `step` and four `perform`s, a step's first tick, four parts striking | ≈ 2,600 M | per part: the step's address, the scale walk in `tone`, the instrument, a `Tone`, the strike, about 650 M |
| `step` and four `perform`s, a later tick, four tricks running | ≈ 1,800 M | `carry`, `tone` and `tune`, about 450 M a part; about 40 M for a part with none |
| the music app's `claim`, the first change to an untouched pattern | ≈ 900 M, once | a 141-byte copy at about 6 M a byte |
| `tap` | ≈ 800 M, plus the app's `claim` when it copies | `vacate`'s look back, one store and a strike |

So a playing tick is at most about 2,900 M with the sound step, 17% of a frame, and about 4,600 M, 26%, on the one tick where a tap also makes a pattern its own. There is no music driver in the program to add to it. What the screens cost (the roll's tiles, the creatures' poses) is the program's, and spike S12 measures it for the band view.

### Checked against what it must do

There is no bake-off spec for the music app. These are the behaviors the example should show, with how the bodies meet them, by reading [I: no model has been run; the kernel's `test` blocks are the check when it is built]:

- **K1. A step lasts its tempo's ticks, and no beat drifts.** At 120, `TICKS` gives 1,911 256ths: steps of 7, 7, 8, 7, 8, 7, 8, 7 … ticks, 7.46 on average, as `step` carries `frac`.
- **K2. A note starts on its step's first tick, on its part's voice, and ends after its steps.** `begin` strikes it; each later call of `begin` for the part counts `left` down, and the one that reaches 0 calls `hush`.
- **K3. The bar loops, and a pattern asked for starts at the next bar.** `step` wraps the clock at its bar's size, and a clock standing past a bar made smaller goes on from its first step (Revision 42); the music app's `run` turns to the pattern asked for on the next bar's first tick, and its `shift` only asks while playing (Revision 39).
- **K4. An untouched pattern plays the one you came from, and its first change makes it its own.** The music app's: `turn_to` leaves `source` alone for a pattern that is not own; `tap_in`, `take_out`, `sit_out` and `dress` call `claim` before they write; `hold` writes only the pattern its tap claimed, since a turn ends the recording; `take_out` and `sit_out` change nothing, and so claim nothing, when there is nothing to change.
- **K5. A tapped note sounds at once, lands on the nearest step, and is not struck twice.** `tap` strikes and stores; `skip` covers the case where the stored step is still to come.
- **K6. A held key makes a longer note, in the pattern and on the step where it was tapped, and never over the next note.** `hold` adds a step each time the clock reaches the step after the note's last, playing or walked to while paused; `lift` ends it, and so do the music app's pause and turn of pattern.
- **K7. A part sitting out makes no sound and keeps its notes.** `strike` records the note and returns before `sing`; `carry` returns at once; `sit` stops the voice and marks its note unheard, so waking the part mid-note sounds nothing until the next strike (Revision 38).
- **K8. A new key or scale re-voices the song.** Nothing stores a pitch: `strike` asks `tone` every time.
- **K9. Each trick does what its row says.** `begin` (echo, swing, sync) and `carry` (arp, bend, swing's late strike).
- **K10. A saved song comes back.** The music app's song is one `saved` `var`; 04 §8.
- **K12. A program chooses the shape.** A bar of 1 to 16 steps loops at its size, an echo, a sync, a tap and a held key and a note's reach wrap round it, a step past the bar's last given to `put` or `clear` is its last, and the tempo is any number of 256ths of a tick from 256 to 65,024 (`sequencer_sound.ldh` C1 to C13, `rv88b_probes.ldh`; Revision 42); the beeper and the waltz below check, and their tests pass on the interpreter (Revision 39).
- **K11. The program's voices are written by the sound step alone.** No `song` is declared, so no driver is linked; `gbcli run --audio-summary` names every writer.

### What was checked

The bodies were taken from this part's code blocks by a scratch script and run through the toolchain's checker, `cargo run -q -p ldh -- check FILE`, on 2026-11-10:

- **`std.sound` as printed**, with a `game` line and a scene added, since `ldh check` takes a program: clean.
- **`std.sequencer` and the example as printed**, in one file after `std.sound`, with the `use` lines removed and the prefixes `sound.` and `sequencer.` taken off, since `ldh-std` does not embed the two modules, and with the example's two declarations (`game`, `sprite froggy`) added: clean.
- **Both files through the executable grammar**, `uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 scripts/ldh_grammar_check.py FILE FILE`: 2 parsed, 0 failed.

> **Revision 5 (2026-11-10, leaf `WjOBei`).** The four-scene example was checked the same way, every `ldh` block of this part in one file (`std.sound`, `std.sequencer`, the example; `use` lines removed, the two prefixes taken off, a `game` line added; it declares its sprites itself now): `cargo run -q -p ldh -- check FILE` printed no diagnostic, and two seeded errors (`lead.hat = .tall`, `drums.who = 3`) were both reported, D-UNKNOWN-NAME and D-TYPE-MISMATCH, so the part fields are typed. `ldh_grammar_check.py project/design/05-kernel-sequencer.md FILE`: 9 blocks, 9 parsed, 0 failed. Unchanged: the checker does not type the bodies beyond names, the part fields, `loading` and `pending`.

> **Revision 6 (2026-11-10, leaf `loCO0j`).** The rewritten example (each part on its own line, `as` to a part's enum) was checked the same way: `ldh check` printed no diagnostic, and four seeded errors in a proc added to the file were all reported: `lead.hat = min(pt.hat, 2) as harmony.Hat` and `lead.who = min(who, 2) as lead.Hat` (D-TYPE-MISMATCH, each naming both enums), `as drums.Nope` (D-UNKNOWN-NAME) and `var t: Trick = 3` (D-TYPE-MISMATCH). `uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 scripts/ldh_grammar_check.py project/design/05-kernel-sequencer.md`: 8 blocks, 8 parsed, 0 failed.

> **Revision 7 (2026-11-10, leaf `5vUXyz`).** ldh-std now embeds both modules, `std/sound.ldh` and `std/sequencer.ldh`, which are this part's blocks byte for byte (`crates/ldh-std/tests/design_blocks.rs` compares them, so an edit to either side alone fails), and each checks clean on its own (`crates/ldh-std/tests/check.rs`). The example is checked as printed, `use` lines and prefixes kept, by `crates/ldh-check/tests/sound.rs` ▸ `the_parts_music_example_checks_clean`: no diagnostic, with `voices all` in each scene. Members resolve: seeded `sound.strum`, `sound.Env(lvl: 3)` and `sequencer.strum` are D-UNKNOWN-NAME, `sound.stop(.wave, 1)` is D-ARG-COUNT, and a `sound.Tone` or a `sequencer.Trick` stored in a `u8` is D-TYPE-MISMATCH. `uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 scripts/ldh_grammar_check.py project/design/05-kernel-sequencer.md`: 8 blocks, 8 parsed, 0 failed.

> **Revision 39 (2026-11-14, leaf `V0CEwC`).** The music app's program, the beeper and the waltz each check clean as printed (`ldh check`), and the two small programs' tests pass under `ldh test` as printed, `voices` lines and all: `crates/ldh/tests/it/std_sequencer.rs` ▸ `the_two_programs_check_and_their_tests_pass`. The kernel's own tests run in the suite as before.
>
> *Corrected in Revision 42 (review rv88b):* this said the two programs' tests ran with their `voices` lines taken out, since the interpreter did not run a scene setting; the test runs them as printed, and did when this was written.

> **Note (2026-11-26, leaf `BodBhJ`; Ben's hold-A note editing, [the music app's interface](../2026-11-10-music-app-interface.md) ▸ The buttons).** Paused in the creature view, A on an empty step drops a note there on the keydown and A on a step that has one keeps it (its length too) and sounds it, at the row picked; while A is held the arrows edit that note and the cursor does not walk: right a step longer, left a step shorter to one, up and down a degree of the scale with `place` going with it. Four general members join the kernel for it: `room`, `resize`, `repitch` and `touch`. `hold` changed two ways for every caller: a note never grows over the next note (it used to empty the step it grew over, so a held key erased a later note), and a note taken out under the key stops growing (it used to leave a length on an empty step). **Decisions:** (a) paused, a note stops at the bar's last step (`room` does not wrap round the bar), where a note grown while playing still runs on past it into the next loop, as `hold` always did; (b) A on a step that has a note at another place than the cursor's moves the note there (`repitch`), keeping its length, so the cursor and the note agree; (c) at the top and bottom of the view's rows (0 to 13, a drum row 0 to 2, `top`) up and down leave the note and `place` where they are; (d) the cursor stays on the note's step while A is held, so M6 now expects `clock.step == 0` where it expected 1, the cursor having walked right with the note's growth. The app's policy (`editing`, `stretch`, `slide`, `play_in`) is its program's, not the kernel's. Tests: `sequencer_sound.ldh` C14 to C21; the app's M6 and M15 to M27, run on the ROM by `prerelease_the_music_app_passes_on_both`. Not measured: the cost of the new procs (`room` loops at most 15 times).

> **Note (2026-11-26, Ben's clarification, leaf `noteedit2`; the same feature, a covered step).** A on a step that a longer note covers, and that is not the note's first step, does nothing: it drops no note, clips or replaces nothing, moves nothing and sounds nothing (it used to drop a new note there and cut the covering one short, since the app asked whether the step itself held a note). A held there, though, takes hold of the covering note: left and right move its **end** (right a step later, left a step sooner, one step long at the least, never past the next note or the bar's last step) and up and down move it along the scale with `place` going with it, while the cursor's step and the note's start stay where they are; the cursor may end up past a shortened note's last step, and A keeps editing that same note. The app remembers which note A took hold of in a new top-level `grab`, the note's first step plus 1 (0: none), set on the keydown from `cover` (a new note: its own step; a note's first step: that note; a covered step: the covering note's start), cleared when A comes up or the creature view closes, and at a turn of pattern; `editing`, `stretch` and `slide` read it instead of the track's `rec`, which is set only when a note sounds. The pattern is claimed (made the song's own, `claim`) by the first edit through a covered step, not by A alone, so `editing` reads the pattern heard (`source`). The only audible edit is up and down (the note sounds at its new place, as on a first step); right, left and A itself are silent. Because `rec` is now set with the cursor off the note's first step, the app calls `hold` only while playing: paused, `hold` would have grown a note shortened to end at the cursor, and paused it had no other use once the arrows own the length. M18 changed: its note from step 14 covers step 15, so it now takes the note out there with B before dropping a new one. No kernel member changed. Tests: the app's M28 to M35, run on the ROM by `prerelease_the_music_app_passes_on_both`.

> **Note (2026-11-26, leaf `0pGDRz`; [the music app's interface](../2026-11-10-music-app-interface.md) ▸ Starting up, The buttons and The screens).** The app has four song slots and the focused-row buttons of Options, Chooser and Flair. **Slots.** `save(n)` writes every `saved` var as one record in slot `n`, so there is no per-var slot; the app adds a `saved` `slot` (0 to 3, the slot in use) beside `piece`, declares `save_slots: 5` (stride 1,634 bytes; the derived count is 6 and would move every slot but the first if the saved set changed) and uses slots 0 to 3 for songs and slot 4, `MEMORY`, for the memory of the last slot used: only its `slot` is read, at power-on (`Begin`: `restore(MEMORY)`, then `open_slot` of that slot, or of slot 0 where there is no memory). A song's record is 1,222 bytes (`piece` 1,211 with its tag and length, `slot` 5, the end tag 2), well under the stride. `open_slot(n)` restores slot `n` or, where it holds no save, builds the default song (`defaults`: empty, C major, 120, Froggy leading and Big Miss Amelia in harmony; it sets every row's creature, not just the harmony's, which `Begin`'s first-start code had left to the zeros) and then rewinds to pattern 1, step 1, keeping the clock stopped. Slot row, right or left: `change_slot` saves the song in hand into its slot, moves `slot` round the four, saves `MEMORY` (which also writes `piece` into slot 4, unread), opens the new slot and resumes the clock if it was playing; Start's pause saves into `slot` where it saved slot 0. An edit not yet saved by a pause or a slot change is lost at power-off, as before. **Buttons.** A top-level `focus` is the row the arrows are on, reset where each scene starts (0 in Options and Flair, the picked row in Chooser). Options: up and down pick among slot, key, scale, tempo (round the four); left and right change that row (the slot, the key round the twelve, the scale round its four, the tempo within the thirteen). Chooser: up and down pick a row (round the four), left and right step its creature back and forward in its family (`prev_of`, `next_of`; the two pulse rows still never share one); `pick` stays, and the scene still shows only the picked row's creature. Flair: up and down pick the who, hat or trick row (round the three), A steps its choice forward and B back, and left and right turn the pattern as in the band view (`shift`). Flair's hat and trick are read from the pattern heard (`source`) and no longer held in scene fields, so a pattern nobody changed steps from what it plays. **A bug fixed on the way:** `wear` read the pattern shown, and an untouched pattern's own part holds defaults, so the band showed a plain hat and trick on a pattern that plays another's flair; it reads `source` now (M53). **Changed tests:** M11 and M14 (Flair's up, right and B-to-leave became down, A and Select), M12 (Options' arrows now need the row picked first). New: M41 to M53, on both executors by `prerelease_the_music_app_passes_on_both` (three read `has_save`, which runs on the interpreter alone, so they were rewritten to check what a slot restores). The save's reach is unmeasured: `change_slot` runs `save`, `save` and `restore` in one tick, each over 1.2 KB. Not built: the slot and scale rows' drawing, the focus cursor and the chooser's four rows (the screens leaf); Options still draws only the key and the tempo. **Corrected 2026-11-29 (leaf `zf5I2a`):** the button map above was the tabbed screens' former one. Chooser and Options now start with the tab bar focused (their rows start at 0 below it); A on a Band row opens Flair, whose rows are hat and trick with left/right changing them, A stepping forward and B leaving for the Band tab; left and right in Flair no longer turn the pattern.

> **Revision 1950 (2026-11-29, leaf `SvdQuG`; [the second playtest](../2026-11-28-music-app-playtest-2.md) ▸ Decisions 2).** The app plays a song as well as a pattern, and its song is twelve patterns rather than eight. **The mode.** A top-level `mode` is 0 pattern loop or 1 song loop, and a top-level `play_mark` is the band view's focus on the Play mark: Up from the first row and Down from the last pick it, and A on it toggles `mode` (M62). In song mode `run` compares the tick before's step with the bar's last (`last + 1 == sequencer.bar(clock.size)`, since `Clock.size` 0 is sixteen) and turns to the next pattern at the bar's first tick, round the twelve; a pattern left or right asked for still plays that bar, and the next bar goes on from it (M63, M64). An untouched pattern still plays `source`, the pattern it was arrived at from. **The song and the save.** `Song` stays the eight-pattern record a save from before the change holds, so `piece` kept its type and its save tag, and `later: Pattern[4] saved` holds patterns 9 to 12; an old slot restores its key, tempo, lineup, instruments and first eight patterns, and the patterns past the eighth open untouched (M66; `a_save_from_before_twelve_patterns_restores_its_scale_and_notes` runs an eight-pattern program's save through the app). Every edit branches on `shown < 8` so a part is read and written in the half that holds it. `save_slots: 4` is three songs (slots 0 to 2) and the memory (3); a slot's records are 1,790 bytes, 2,044 apart in the first bank. **Sixteen patterns do not fit.** A 16-pattern song is 2,339 bytes, its record with `slot` 2,354, and four slots in the first 8 KiB bank are 2,044 apart; `sram: 32768` does not help, since question 771's ruling (a) lays every slot in the first bank. The playtest's fallback, twelve patterns with three songs in 8 KB, is what is built; sixteen wants question 771 (b), the save code switching RAM banks across a slot, which is `ldh-gb saves.asm` and `ldh-ir sav.rs` and a leaf of its own (**Corrected 2026-11-30, Revision 1979 (issue `xZ5nhk`):** no longer so: leaf `EMRlIt` applied (b), and sixteen patterns are built, ▸ Revision 1973 above). **The banner.** Twelve dots in two rows of six (x 7 to 12; patterns 1 to 6 above and 7 to 12 below; the shown dot large, an own one medium, an untouched one small), the Play mark at x 16 (dim in pattern loop, plain in song mode) with the focus cursor at x 15, and the pattern number at x 18 and 19: each digit one 8-pixel column in the 20 px Jersey face (`numerals-20`, cut to one column and shifted by its bearing), tens at 18 and units at 19, blank under ten, in both views. (**Revision 1972:** each digit is set flush right in its column, so the string ends at the screen's right edge.) The scene's tiles are 220 of its 230: the numerals cost 18 (was 27), three single-row dots replace the six half-dots, and the dim mark and its cursor are 3; Flair's banner numeral is the same face, 230 of its 255. `music_ui.py`, `music_screens.py`, `ui.ldh` and `flair.ldh` carry it. **Tests.** M3, M9, M14, M22, M36, M40, M50, M55 and M61 changed where the mark or the twelve patterns moved their expectations; new M62 to M66. The app is 66 tests on both executors.

> **Revision 1973 (2026-11-29, leaf `EMRlIt`).** The song is sixteen patterns. `piece` stays the eight-pattern record (its save tag unchanged); `later` is one `Pattern[8]` holding patterns 9 to 16, so every edit's `shown < 8` branch, `own_of`, `copy_pattern` and `run` stay two-way. `shown` runs 0 to 15, `worn` and `shown_seen` (draw.ldh) and `seen_shown`/`seen_source` (screens.ldh) use 16 for "none", `turn_to` clamps at 15, and `shift`, `run`'s song mode and `reset`'s `later` loop use sixteen. **The banner.** Sixteen dots in two rows of eight (x 7 to 14; patterns 1 to 8 above, 9 to 16 below), the Play mark still at 16 with its focus cursor at 15, and the pattern number at 18 and 19: `number_at` blanks the tens cell under ten and always draws the units, so 10 shows its zero (issue GLgK2X) and 13 to 16 draw with the resident 0-9 numerals; Flair's banner number is fixed the same way. No tile is added. **The save.** `sram: 32768`, `save_slots: 4`, stride 8,188, four slots at 16, 8,204, 16,392 and 24,580; a slot begins in a later bank, and the save code pages across. **Tests.** M9's left turn goes to pattern 16, M36, M63 and M65 move to the sixteenth dot and 13 to 16, and M66 saves patterns 9 to 16 (`later[4]` and `[5]`). A new interpreter test, `a_save_from_before_sixteen_patterns_restores_its_scale_and_notes`, runs an eight-pattern program's save through the app and checks its root, scale, tempo, lineup, a note in pattern 6, and that `later` opens untouched. The app checks clean and its ten warm interpreter tests pass; `ldh test --on both` passes 77 of its 79 blocks (M58 and M75 skipped, which call `refresh`), 0 diverged, and `ldh budget --rom` reads bank 0 at 15,907 of 16,384 (477 free). The save routines are in a bank of their own, with three ROM0 trampolines (90 bytes), because the banked paging costs 948 bytes and bank 0 had 21 of plan room; a game with room keeps them in ROM0 and its plan unchanged — see the Saving paragraph's Revision 1973 note.
>
> **Revision 1980 (2026-11-30, issues `IWYXhR`, `BWv5jv`, `v5E2AI`).** **One record.** `Song.patterns` is `Pattern[16]` and `later` is gone, so Revision 1973's "`piece` stays the eight-pattern record" and its two-way `shown < 8` branches no longer hold, nor does its account of which old saves open. The split left a slot able to open half: `piece` still matched an older record while `later: Pattern[8]` skipped a `later: Pattern[4]` one, so patterns 9 to 16 stayed from the slot before. The user accepted on 2026-11-30 that old saves need not open: `VERSION` is 2, and a slot of an older build or format opens as the default song, whole (`a_save_from_before_the_one_sixteen_pattern_record_opens_as_the_default_song`, `an_old_slot_opened_over_a_new_song_keeps_none_of_its_patterns`, `a_song_of_an_older_format_byte_opens_as_the_default_song`). **The start-up.** `var piece: Song saved` takes the plain default: Revision 1969's `NO_DRUMS` workaround is gone. **WRAM.** The four routines that copy the heard part (`refresh_start`, `refresh_run`, `wear`, `flair`) declare it from a constant index and then assign it: a declaration from a computed index copies through temporaries, a 27-byte spill area each, and the four together push the write queue and the shadow OAM past $DFFF. **Figures** (`ldh budget --rom` and `--wram` on the app): ROM 123,745 bytes in 8 banks (was 132,440 in 9); bank 0 16,094 of 16,384 (was 15,907; 16,020 with the workaround kept); WRAM 7,631 of 8,192 (was 7,641). **Tests.** M58 and M75 draw the notes by a scene round trip, as M77 does, instead of calling `refresh`, so all 79 blocks run on the ROM.

> **Corrected (2026-11-30, Revision 2012, leaves `eG1xAn` and `2xlkxd`):** the **WRAM** paragraph above no longer holds. A declaration from a computed index copies straight into the local now (patterns.md Errata 465), and the four routines declare it in one step again. `start_drawing`'s copy of the starting map is one block copy (Errata 466). **Figures** (`ldh budget` on the app): WRAM 7,573 of 8,192 (was 7,631; the two-step form under the same toolchain is 7,573 too), bank 0 16,124 of 16,384 (was 16,094; `FarCopy` is 30 bytes), ROM 123,465 bytes (was 123,745). `ldh measure --logic-ticks 1200` on Stage: tick 2, `start_drawing`'s, 27,838 M-cycles (was 42,463), `start_drawing` own 11,168 (was 22,230).
>
> **Revision 1964 (2026-11-29, leaf `L8OQkl`; [the second playtest](../2026-11-28-music-app-playtest-2.md) ▸ Decisions 6).** The pattern editor's polish. The note names' A-G glyphs are cut at x = 3, so a letter leaves a pixel before the next glyph. The creature view's fourteen rows are a window on the voice's whole range: `base` is the place its bottom row shows, Up at the top row and Down at the bottom page the window one octave (`sequencer.size_of`) with the cursor at the other edge, `sequencer.top(voice)` is the top place (31 on the pulse and wave rows, 2 on the drums), and the header's fourth row shows `OCT` and the base octave's digit. Notes are 4-pixel pills — a start, body, end or one-step cell, its ends rounded and one highlight inside a start's left end — in the creature view and the band view; the band view's pitch has eight 4-pixel levels, so a pill always fits one tile row, and its cells come from `bc` as before. The portrait sits on paper, the name and the role start one tile right of it, and the band and creature rolls have no horizontal row rules. The scene's tiles are 223 of its 230 (was 220), Flair's 223 of its 255 (was 230) and Options' 115 (was 117): dropping the rules paid most of what the pills and the octave's word and digits cost. `music_ui.py`, `music_screens.py`, `ui.ldh`, `flair.ldh` and `draw.ldh` carry it. **Tests.** M21 now stops at the voice's top place and at 0; new M67 (the page), M68 (a note past the thirteenth), M69 (the base octave's digit), M70 (the margin and the paper portrait), M71 (the labels follow the page), M72 (the drums' three places after a pulse page) and M73 (a note above the window scrolls it a row). The app is 73 tests on both executors. The drawing's cost per cell is no more than a bar's was and no tick looks at more cells than it did; `ldh measure` puts the Stage's worst tick at 38,025 M-cycles at start-up, over the frame as it was (39,970 before).

> **Revision 1965 (2026-11-29, leaf `drums6`; [the second playtest](../2026-11-28-music-app-playtest-2.md) ▸ Decisions 5).** The band's noise voice has six drums: the kick, the snare, the closed hat, the open hat, the tom and the crash, at places 0 to 5 (`top(.noise)` is 5, and a place past the sixth is the sixth). **A kit stays three `Drum`s**, and `sing` holds the last three from the first: the open hat is the closed hat's rate and pace with its length 24 longer (60 at most), the tom the snare's rate five lower (32 at the least) with its length 12 longer (34 at most), and the crash the closed hat's rate with pace 1 and its length 42 longer (60 at most). **Why not six `Drum`s in `Inst`:** a `Drum` is three bytes, so six make an `Inst` nine longer, and the app's ROM0 plan cannot hold that. Measured with `ldh budget` on the same app: with a six-drum `Inst` the plan holds 16,674 of ROM0's 16,384 (310 over), of which +135 is the cast's fifteen `Inst`s and +180 the start-up's initialisation of the bigger `piece`; the app as it was has 66 bytes free (16,318, the 256 headroom included). A six-drum `Inst` would also give `piece` another save tag — the tagged format hashes a type's form, and `Inst`'s kit is in it — so every song saved before this leaf would be skipped as a record of a type the build does not know. Both walls point the same way: the kit a program stores is three drums, and the sound of the three above them is the kernel's. **The app.** The drums' creature view is a drum mode: six lanes of two tile rows, the crash's at the top and the kick's at the bottom, each lane an icon row (the icon from `examples/music/art/drums.png`, a rule across the steps, the picked lane's arrow) over a step row (a hit is a one-step pill), rows 16 and 17 left as paper. Up and down move the lane, left and right the step, A toggles the hit there (a hit of another drum gives way), B takes it out, and no drum note grows: the drums keep one step a hit. The band view's drum row draws the same six lanes, four pixels apart as one-step pills; the row's voice glyph shares its first tile row with the kick's lane, so a kick at step 1 draws over it. **Tiles and ROM0.** The six icons and the lane rule are 7 tiles, less the 4 the band's square drum hits took: Stage is 226 of its 230 (was 223) and Flair 221 of its 255 (was 223). The app's ROM0 is 16,098 of 16,384 (286 free) and the plan 16,359 with its headroom; the kernel's three extra comparisons are in `sing`. **Tests.** `sequencer_sound.ldh` N5 (the open hat is the closed hat's rate held longer) and N6 (the tom and the crash), and N7 (the top place is five and a seventh clamps to it); the app's M22 (A toggles a hit and the arrows move the lane), M72 (the drums' view fits six lanes), M74 (the editor's icons, rule, arrow and hit), M75 (the band's roll's six lanes) and M76 (notes 4 to 6 save and come back); the app is 76 tests on both executors, `ldh test fixtures/band --on both`. `scripts/creature_art.py check` validates the drum sheet and `scripts/music_ui.py` reads it; both Python suites cover them.

> **Revision 1966 (2026-11-29, leaf `XWIRnk`; Ben's third look at the screens).** The drum mode's icons are 16 x 16: `drums.png` is six cells of 16 x 16 (each icon four tiles, 24 in all), an icon spanning a lane's two rows and its first two columns, with the picked lane's arrow still in the fourth. The lane's horizontal rule goes, so the beat bars run unbroken through both of its rows; the bars are the creature cells' beat background (a 1 px DARK column), and a pill is painted first and the bar after it, so a hit on a beat does not break it. The playhead has a strip of its own above the top lane: map row 4 is paper with a 2 px bar at its foot (`DBAR`), the six lanes are rows 5 to 16, and row 17 is paper. The pattern view's notes and the drum mode's hits are 6-pixel pills in their 8-pixel rows, leaving a pixel above and below; the band view's stay 4 pixels, since its eight pitch levels and six drum lanes are four pixels apart and a taller pill would merge them. The tileset's budget is the 247 tiles its first id leaves (256 less the 9 the tileset starts at, not the stale 230 reserve for a `text` the app no longer has): Stage is 244 of the 247, and the build's scene line prints it. M74 checks the icon's four tiles, a beat's bar on both rows of a lane, the dedicated playhead strip and its tile, and row 17's paper; `scripts/test_music_ui.py` checks the 6-pixel pill, the beat through a note, the 24 icon tiles and the strip's bar. `examples/music/art/drums.png` is the 8 x 8 sheet doubled for now: the PNG is the source, and Ben may retouch it at 16 x 16.

> **Revision 1967 (2026-11-29, leaf `wtyrhz`; Ben's ruling).** The kit stores six `Drum`s: `Inst.kit` is `Drum[6]` and `sing` no longer derives the open hat, the tom and the crash. This reverses Revision 1965's three-drum choice: the six sounds are tunable per creature and saved with the song. Two consequences. **ROM0:** about 450 bytes must be freed — the cast's fifteen `Inst`s grow 135 and the start-up's initialisation of the bigger `piece` 180, against a plan of 16,359 of 16,384 — measured with `ldh budget` and cut after the navigation change (`zf5I2a`). **Old saves:** `piece`'s tag changes with `Inst`'s form, so an old slot's record is skipped, and `RestoreSlot` answers true for any slot holding records, matched or not; the app therefore writes a saved version record beside the song and, when `restore` does not find it, calls `defaults()`, so an old slot opens as the default song rather than a half-restored one. **Revision 1969 (2026-11-29, leaf `wtyrhz`):** built after the tabs (`zf5I2a`). `Inst.kit` is `Drum[6]` and `sing` plays the drum's own, so Revision 1965's three held sounds are stored: the cast's five noise creatures each gained their held three at the values the kernel derived (Stripey 56/1/30, 41/2/12, 56/1/48 and so on; `cast_s15.rs` checks them as Revision 1965's rule, and the default `KIT` sounds as it did). **ROM0:** the six drums put the plan 273 over. The start-up wrote four copies of the default kit as 72 stores, 360 bytes; `piece` now starts with `NO_DRUMS` (six zero `Drum`s) and blank patterns (its tempo, envelopes and `low` still store), so those 360 bytes are gone; `keep`'s new routine reserves 24, and the plan is 16,317 of 16,384, 67 free; bank 0 links at 16,053 and the bank plan reserves its 256 headroom. **Old saves:** `Song.ver` is a field inside the song's own record, so it shares `piece`'s save tag (a separate `saved` var would say nothing about whether the song came back: `restore` copies each var on its own); `keep(n)` sets it to `VERSION` (1) and saves, `open_slot` clears it before `restore` and calls `defaults()` when the record did not come back, and `defaults()` blanks all twelve patterns, so `later`'s record (whose type did not change) cannot leave an old song's patterns behind. Every song saved before this build opens as the default song, the twelve-pattern ones included; `a_save_from_before_the_version_record_opens_as_the_default_song` holds it. **Tests:** `sequencer_sound.ldh` N5 and N6 now read the stored four to six (N2 and N3 use a six-drum Stripey), the app is 78 test blocks (M78 waits out the note-start tick before a held B clears a note, a fix the filled roll made visible) and the instrument rows of the Cost table above sit at 28 and 1,248. Not the ROM's: `ldh test … --on both`, the transition sweeps and the plan's figures are the pre-release run's.

> **Revision 1970 (2026-11-29, leaf `Ds2ieE`; [the second playtest](../2026-11-28-music-app-playtest-2.md) ▸ Decisions 4).** The Song tab's hero column, and more scales. **The scales.** `Scale` gains `dorian`, `phrygian`, `lydian`, `mixolydian`, `aeolian`, `locrian` and `harmonic_minor`, appended after `blues`, so a saved song's tag keeps its meaning; `aeolian` is the natural minor and shares `MINOR`, and `size_of` and `semis` answer all eleven. The app cycles them (`around(piece.key.scale as u8, 11, forward)`) and the row names one in full: the longest, `HARMONIC MINOR`, is eight tiles at the row's left edge, so none is abbreviated. **The heroes.** Options draws the slot's number, the key's letter, the scale's size and the tempo in its left column, in the pattern number's 20 px Jersey face: the slot and the size are digits, the key its letter (the sharp is named beside it from the picker's own cells, so the name costs no tile), and the tempo three digits, its first column clear under a hundred. The focused row's cursor is the divider thickened (x 4), so the heroes own x 0 to 3 and the row's content stays at x 5. **32 px does not fit.** A 32 px set — the numerals-32 face for the slot, key and size, the 20 px face for the tempo, as the mockup sets it — is 210 tiles, and the ROM0 plan read 16,432 of 16,384, 48 over; the playtest's fallback, the 16 px set, is what is built, at 163 tiles of 255, and its plan is 16,123 of 16,384, 261 free. The boundary matters: at 164 tiles the plan jumps 264 bytes to 16,387, as the tileset crosses a ROMX bank. **Tests.** `sequencer_sound.ldh` K1 to K3 (the sizes, every semitone of the eleven, and an octave over each scale's own places); the app's M42 (the eleven in order, and each name's tiles), M56 (the four heroes, the cursor at the divider, the full name) and M79 (the heroes follow the slot, the key and a two-digit tempo); `a_song_saved_before_the_new_scales_keeps_blues` runs a battery whose scale tag is 3 through the app and finds blues. The app is 79 test blocks (was 78). Not the ROM's: `ldh test … --on both` and the plan's figures are the pre-release run's.

> **Revision 1972 (2026-11-29, leaf `0XQYsM`).** The fonts' run layout and their metrics. **Metrics.** Each tall sheet's `.chars.txt` now ends with one metric line a glyph, its advance in pixels and the cell column its pen sits at (0 in every sheet; more would shift a negative bearing in rather than clip it). `scripts/music_fonts.py` writes them from the raster and `scripts/music_ui.py` reads them: `Face` composes a word at the face's pen positions, each glyph at the running advance rounded to the pixel, and cuts the run into 8-pixel columns. **Where it is drawn.** The tab bar's words (SONG, BAND and Flair's BACK) are runs now, five columns where a whole cell a glyph took six; their tilesets do not change count (Chooser 185, Flair 173, Options 163). The pattern number's digits are set flush right in their 8-pixel columns instead of shifted by their bearing, so the string ends at the screen's right edge. **The Stage title is not a run.** `SONG 1` at names-14's pen positions is six columns but five tiles over its shared cells, and Stage's tileset crosses its bank at 246 tiles: 245 links, 244 is the table's, and the run would put Stage at 249 and the plan over. So the title keeps its six cells; its bearings stay the cell's, as the small text's do. **A name is not a run.** The Stage scene holds the 247 app tiles the 256 background ids leave: 202 without the name table, and 45 for it. The fifteen names at pen positions are 178 tiles (188 with a title run), and even the 16 px face's shared cells are 55, so the names keep the 14 px face's shared cells (42 tiles, Stage 244 of 247); a run of names wants a scene of its own or names on sprites, neither of which this leaf builds. **Licence.** `examples/music/fonts/OFL.txt` carries the SIL OFL 1.1 text and the three copyright lines, and the folder's README links it and says the `.yaff` and the sheets with their `.chars.txt` metrics are the source after generation. Counts and ROM0 are unchanged: Stage 244, Chooser 185, Flair 173, Options 163, bank 0 16,123 of 16,384.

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
- **TG-2. What an array field of a record starts as: ruled, each element's defaults** (Revision 48). (`tracks: Track[4]`, `var piece: Song`) was not stated: zeros, or each element's defaults. The bodies are right either way; the interpreter today starts a top-level record `var` without an initializer as zeros, so a `Clock`'s 0 tempo and 0 size mean its defaults (Revision 39). *Recommend:* each element's defaults, as a spawn gives an actor's fields; it needs a line in 03 ▸ Arrays, and no question unless the integrator finds the two readings differ somewhere. (**2026-11-14, leaf `akZoce`:** they differ, though not in `Clock`, whose defaults are its zeros: `Track.low` and `Inst.low` default to 36 and `Inst.kit` to `KIT`, which a `Track[4]` or `Inst[4]` with no initializer starts at 0 today; 03 is silent, so it is [question 545](11-answered-questions.md#545-what-a-record-place-with-no-initializer-starts-as-zeros-or-its-fields-defaults-found-2026-11-14-leaf-akzoce-from-tg-2--ruled-2026-11-15-rulings--eighty-eighth-round-10-b-the-defaults).) (**Revision 48 (2026-11-15, rulings ▸ Eighty-eighth round 10, leaf `gmzbwX`):** ruled as recommended, for every place with no initializer (03 ▸ Records and Unions, 04 ▸ Power-on), and built (crates/ldh-interp/src/start.rs): the ROM copies each such place's image from ROM at power-on, as an initializer's. A `Track` with no initializer now starts with `low` 36 and `env` at `sound.Env()` (level 15, way down), an `Inst` with `low` 36, `env` at `sound.Env()`, `slide` at `sound.Sweep()` and `kit` at `KIT`, and the music app's `piece` with `tempo` 6. No body reads the difference: `Track.low`, `.env` and `.wobble` are read only while `t.note` is not 0, and `strike`, the one place that sets `t.note` to a note, sets all three from the `Inst` first; `Inst.low` and `Inst.kit` are read only from the `Inst` the program passes, which the music app's `reset` and `cast_in` and the sound tests' `fresh_song` write before any step plays. The bodies, the module and its block are unchanged, and the music app's and std.sequencer's tests pass as before.)
- **TG-3. Hexadecimal in a template: withdrawn.** Question 76.
- **TG-4. What `play` does underneath.** Ruled: question 77, an effect is a tiny song (▸ Effects).
- **TG-5. A test cannot ask what is sounding.** A `test` can read a track (`expect tracks[0].note == 8`) and the oracle compares the writes, but there is no author-level "pulse one is playing C4": the hardware ends a note by its envelope or length without telling the program. *Recommend:* leave it; the audio log is the check.
- **TG-6. A cut stops the program's sequencing.** Above, ▸ Timing. The music app avoids cuts, and its five screens do not fit one scene, so it changes screens with `goto … seamless fade N` (04 §7). *Recommend:* say what a cut does to sequencing in `ldh help sound`.
- **TG-7. A part's sixteen steps are the kernel's.** Since Revision 39 the program declares its patterns, parts and rows, so 16 patterns or 3 parts are its own; but a record's array size is fixed where it is declared, so a part holds 16 steps and a bar plays 1 to 16 of them. A 32-step phrase is two parts played in turn. Whether to give records a size, or parameters arrays of any length, is [question 470](11-open-questions.md). *Recommend:* leave it for edition 1.
- **TG-8. There is no button-release event in the bodies.** The example calls `lift` on every tick the key is not held, which is cheap and correct; if the language has or gains `on release`, that is the tidier place.
- **TG-9. `SWING` and the arp's 2 ticks are numbers chosen by reading, not by ear.** *Recommend:* tune them when the engine first runs. (**Revision 35:** this named the drums' three sounds, `DRUM_RATE`, `DRUM_PACE` and `DRUM_LEN`, too; each drum creature now carries its own kit, ruled by ear (rulings ▸ Eighty-fourth round 7), and the kernel's default `KIT` keeps the old snare and hat with its kick moved from rate 14, which never sounded, to 32.)

## Two programs

The kernel is general: the music app is one shape a program gives it (rulings ▸ Eighty-fourth round 8; Revision 39). Two smaller programs show the range. Both check clean as printed, and their tests pass on the interpreter (▸ The kernel ▸ What was checked).

**The beeper**, the least a program writes: one part on pulse one, a clock left at its defaults (16 steps at 120 beats a minute), the default instrument and key, and two calls a tick.

```ldh
game Beeper { target: dmg, edition: 1 }

use std.sequencer

var tune: sequencer.Part                     // one bar for pulse one: four notes up the scale, a beat apart
var clock: sequencer.Clock                   // sixteen steps at 120 beats a minute, its defaults
var voice: sequencer.Track

scene Main {
  voices pulse1
  every frame {
    sequencer.step(&clock)
    sequencer.perform(&voice, clock, sequencer.Key(), sequencer.Inst(), tune, .pulse1)
  }
  for k in 0..4 { tune.steps[k * 4] = sequencer.Step(note: k * 2 + 1, len: 2) }
  sequencer.resume(&clock)
  loop { yield }
}

start Main

test B1 "the bar's first note sounds at once, and its third on the ninth step" {
  tick 2
  expect voice.note == 1
  tick 60                                    // eight steps of 7.46 ticks at 120 beats a minute
  expect voice.note == 5
}
```

**The waltz**, a song chained from bars: three bars of twelve steps for a lead, a bass and drums, each played on the voice the program picks, an eight-bar order that the program walks at each bar's first tick, and a key change for the middle bars. It is the backlog's "phrases chained into a song" ([backlog.md](../backlog.md) ▸ 2026-11-10, The hex tracker's song model) done by the program with no help from the kernel: `ORDER` is the song and `bars` the phrases.

```ldh
game Waltz { target: dmg, edition: 1 }

use std.sound
use std.sequencer

// A song chained from bars: three bars of twelve steps, three beats of four, for a lead, a bass
// and drums, played in the order of ORDER, the middle three in D, then round again.
record Bar { lead: sequencer.Part, bass: sequencer.Part, drums: sequencer.Part }

let ORDER: u8[8] = [0, 0, 1, 0, 0, 0, 1, 2]  // which bar plays each bar of the song
let ROOT: u8[8] = [9, 9, 9, 9, 2, 2, 2, 9]   // the key's root for each: A, and D for the middle bars
let PLUCK: sequencer.Inst = sequencer.Inst(env: sound.Env(level: 13, way: .down, pace: 2), length: 30, wobble: 1)
let LOW: sequencer.Inst = sequencer.Inst(env: sound.Env(level: 15, way: .down, pace: 3), low: 12)
let KIT: sequencer.Inst = sequencer.Inst(env: sound.Env(level: 12))

var bars: Bar[3]
var clock: sequencer.Clock = sequencer.Clock(size: 12, tempo: sequencer.TICKS[8])   // 140 beats a minute
var key: sequencer.Key = sequencer.Key(root: 9, scale: .minor)
var lead: sequencer.Track
var bass: sequencer.Track
var drums: sequencer.Track
var at: u8 = 0                               // the bar of the song to play next, 0 to 7
var now: u8 = 0                              // which of `bars` is playing

proc write() {                               // the notes, written as an editor would, with `put`
  for b in 0..3 {
    for beat in 0..3 {
      sequencer.put(&bars[b].bass, 12, .wave, beat * 4, if beat == 0 { 0 } else { 4 }, 3)   // a root, then two fifths
      sequencer.put(&bars[b].drums, 12, .noise, beat * 4, if beat == 0 { 0 } else { 2 }, 1)  // a kick, then two hats
    }
  }
  sequencer.put(&bars[0].lead, 12, .pulse1, 0, 7, 4)       // bar 1: a falling line
  sequencer.put(&bars[0].lead, 12, .pulse1, 4, 6, 2)
  sequencer.put(&bars[0].lead, 12, .pulse1, 6, 4, 6)
  sequencer.put(&bars[1].lead, 12, .pulse1, 0, 4, 2)       // bar 2: an answer, its notes in an arp
  sequencer.put(&bars[1].lead, 12, .pulse1, 2, 5, 2)
  sequencer.put(&bars[1].lead, 12, .pulse1, 4, 2, 8)
  bars[1].lead.trick = .arp
  sequencer.put(&bars[2].lead, 12, .pulse1, 0, 0, 12)      // bar 3: the home note, held, swinging the bass
  bars[2].bass.trick = .swing
  bars[2].drums.resting = true                             // and the drums sit it out
}

proc play_on() {                             // every tick: the song's next bar at each bar's start
  sequencer.step(&clock)
  if clock.fresh && clock.at == 0 {
    now = ORDER[at]
    key.root = ROOT[at]
    at = (at + 1) % 8
  }
  let b = now
  sequencer.perform(&lead, clock, key, PLUCK, bars[b].lead, .pulse1)
  sequencer.perform(&bass, clock, key, LOW, bars[b].bass, .wave)
  sequencer.perform(&drums, clock, key, KIT, bars[b].drums, .noise)
}

scene Song {
  voices pulse1, wave, noise
  every frame { play_on() }
  write()
  sequencer.resume(&clock)
  loop { yield }
}

start Song

test W1 "the song starts on its first bar in A minor" {
  tick 2
  expect now == 0
  expect lead.note == 8
  expect key.root == 9
}

test W2 "after two bars of twelve steps the song plays its second bar" {
  tick 160                                   // a step is 6.4 ticks at 140: two bars are 153.6
  expect now == 1
  expect at == 3
}

test W3 "the fifth bar of the song is in D" {
  tick 310                                   // four bars are 307.2 ticks
  expect at == 5
  expect key.root == 2
}
```

## Questions for Ben

**470** (ruled 2026-11-14, rulings ▸ Eighty-sixth round 2: (a)): a part's sixteen steps stay the kernel's for edition 1 (Revision 39; ▸ Gaps TG-7). **455** (ruled 2026-11-14, rulings ▸ Eighty-sixth round 1: (a)): the sound step keeps the wave's DAC on (Revision 36), accepting that on the DMG a wave note struck over a sounding one can occasionally corrupt the wave's samples until the next change of hat. **455 (d), 477, 487 and 488** (ruled 2026-11-14, rulings ▸ Eighty-sixth round 8, 10, 17 and 16): the wave's stop idles the voice, a strike over a sounding one heals at the next idle tick, and a shape loaded while idle skips the DAC switch (Revision 47). None outstanding. Spike S13 raised two about the app more than the kernel, **91** (how a program changes screens without stopping its song) and **92** (how a sprite's picture changes at run time, which flair needs), and both are ruled and in 04 §7 (rulings ▸ Thirty-seventh round). The program, not the kernel, carries a part's flair to the screen: after `dress` it assigns the row's sprite parts from the pattern's hat and trick. The example (▸ What it looks like in a program) shows both since Revision 5. Questions 74, 75 and 77 are ruled and 76 is withdrawn. Revision 2 raised five, in [11-open-questions.md](11-open-questions.md), all ruled on 2026-11-10 (rulings ▸ Thirty-sixth round 25 to 31):

- **86.** The kernel is `std.sequencer`. Applied in Revision 4.
- **87.** Paused, left and right move a step: `shift` does.
- **88.** Sitting a creature out is stored in the pattern: `Part.resting`.
- **89.** One trick at a time, with the tricks as tabled; echo stays on its own voice. The numbers (`SWING`, the arp's ticks) are still to be tuned by ear; the drums are each creature's kit, ruled by ear (Revision 35).
- **90.** Left and right are time wherever a pattern can be seen, and select options elsewhere. That is the program's to wire; the music app's `shift` is the time half (the kernel's until Revision 39).
