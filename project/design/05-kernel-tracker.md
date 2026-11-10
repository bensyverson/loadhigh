# LoadHigh: the sound service and the tracker kernel, `std.sound` and `std.tracker`

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md), under [05-runtime-kernels.md](05-runtime-kernels.md) ▸ Kernels. Written 2026-11-10 (leaf `5vUXyz`) for the example-games test (leaf `TLRpK3`), on the model of [05-kernel-shmup.md](05-kernel-shmup.md) and, for a surface that is still a proposal, [05-kernel-draw.md](05-kernel-draw.md).

**Status: a proposal with four questions outstanding** (74–77, ▸ Questions for Ben). Ben chose the mini tracker, "a pattern sequencer with direct sound-channel control" (rulings ▸ Twenty-ninth round 13); how a program controls the sound channels, and who owns a channel when music and effects also play, are this part's proposals. Until they are ruled nothing here is in parts 02 to 09; ▸ Where it lands lists what each would gain. The bodies below parse and their names resolve today (▸ What was checked; a clean `ldh check` does not yet prove typing, gotchas 2026-11-10); the one new piece of syntax, the scene declaration `voices`, does not, and is shown in prose and in a comment.

Evidence markers are the design set's: **[V]** verified against a named source, **[I]** inference with the arithmetic shown, **[R]** recollection.

**What this part holds.**

| piece | what it is | new language? |
|---|---|---|
| `std.sound` | the sound service: a program strikes, tunes and stops the machine's four voices in typed terms | no: a `std` module in LoadHigh, with one step in the hardware layer |
| `voices` | a scene declaration naming the voices the program plays itself in that scene; music and effects keep the rest | **yes**: one scene declaration ([question 75](11-open-questions.md)) |
| `std.tracker` | the song data, the play engine, instruments, preview, mute and solo, and the editor's display and cursor helpers | no |
| `{n:x}` | hexadecimal in a text template | optional: a format ([question 76](11-open-questions.md)); the bodies do without it |

The tracker is an original small program in the tradition of hand-held trackers: a song is rows of phrase numbers, a phrase is sixteen steps for one voice, and values are edited in place with the pad. It copies no existing program's screens, names or look.

## The sound service

The Game Boy has four **voices**: two pulse voices (the first with a pitch sweep), a wave voice that plays a 32-sample shape, and a noise voice. Today a program reaches them only through `play` and `music` (05 ▸ Audio glue). `std.sound` lets a program play them itself.

**Three verbs.** A program **strikes** a voice (starts a note with a timbre and a pitch), **tunes** it (moves the pitch of the note that is sounding), and **stops** it. Everything else is a setting that a strike carries.

| call | does |
|---|---|
| `sound.pulse(which, tone, pitch)` | strikes pulse `.one` or `.two` with a `Tone`: duty, envelope, length |
| `sound.sweep(s)` | sets pulse one's pitch sweep; it stays until changed and is heard from the next strike |
| `sound.wave(level, pitch, length)` | strikes the wave voice at one of four volumes |
| `sound.shape(samples)` | loads the wave voice's 32 samples, each 0 to 15; the wave voice is silent until its next strike |
| `sound.noise(kind, env, rate, length)` | strikes the noise voice: `.long` or `.short` sequence, an envelope, and a rate from 0 (a slow crackle) to 59 (a hiss) |
| `sound.tune(voice, pitch)` | moves a sounding note's pitch without restarting it (pulse and wave) |
| `sound.stop(voice)` | silences a voice |
| `sound.pan(voice, to)` | sends a voice `.left`, `.right`, to `.both` or to neither (`.off`) |
| `sound.master(left, right)` | the two output volumes, 0 to 7 |
| `sound.pitch(note, fine)` | a `fn`: the pitch of semitone `note`, raised by `fine` 256ths of a semitone |

**The terms are the author's, not the machine's**, as `raster` targets are `scroll.x` and not `scx` (04 §7 ▸ Raster bands, Revision 4). There is no register name and no magic number in the surface:

- **A pitch is a `u16` in 256ths of a semitone.** 0 is C1 (32.7 Hz); `sound.pitch(36)` is C4, middle C. The same pitch sounds the same note on every voice that has one [I: the wave voice plays an octave below a pulse voice given the same period, `gbcli help music` [V]; the service reads its table twelve semitones apart for the two, ▸ The module]. A pulse voice reaches C2 to C8 and the wave voice C1 to C7; a pitch outside a voice's range takes the nearest it has. A change of volume needs a new strike: the hardware latches the envelope when a note starts [R: Pan Docs ▸ Audio Registers ▸ NR12].
- **An envelope is a record**, `Env(level: 12, way: .down, pace: 3)`: a starting level 0 to 15, a direction, and a pace, one step every pace/64 of a second, with pace 0 holding the level [V `gbcli help music` ▸ envelope].
- **A length is 256ths of a second**, 1 to 64 (the wave voice 1 to 255), after which the hardware silences the note by itself; 0 lets it ring [V `gbcli help music` ▸ length]. It is the one timing finer than a tick the service offers, and it is how a hat or a click is made shorter than a frame.
- **Duty, direction, volume, noise kind and pan are enums.**

A second target keeps the calls and changes the profile: the NES has two pulse voices with duty, envelope and sweep, a triangle with no shape or volume, and noise with a short mode [R], so there `Voice` has other members and `sound.shape` is D-TARGET-ONLY.

**Sound is published with the frame.** A call does not write a sound register. It writes the **image**: 18 bytes holding what each voice's registers should next be, with a mark for each voice saying whether it is to be struck, tuned or stopped. When the tick publishes its frame (04 §7 ▸ Commit groups), the marks are handed to the hardware layer, and the VBlank handler's **sound step** writes the registers of the marked voices and nothing else. This is what the display already does with its register shadows, and it buys the same three things:

1. **One tick, one sound.** However many calls a tick makes on a voice, the last strike, tune or stop wins, so a tick writes each voice at most once: 37 register bytes at the very most (▸ Cost).
2. **Steady time.** Every write lands a few hundred M-cycles into VBlank, whatever the tick's logic cost. A write made at the statement would land anywhere in the frame, and a note's start would wander by up to a frame as the program's load changed.
3. **Something to compare.** The image is ordinary `var`s, so both executors hold it, and the sound step is a few lines whose Rust model lists the writes a tick should make (▸ Timing and the oracle).

**It is a `std` module, not built-ins.** Everything a call does is arithmetic into the image, which LoadHigh already says exactly, and which the interpreter and the ROM then run from one source (rulings ▸ 2: only the hardware layer is written twice). The hardware layer gains one small routine, the sound step, with its model. `std.sound` is a runtime service like the camera, so it holds state; it is not a kernel. The alternatives are in [question 74](11-open-questions.md).

## Who owns a voice

Three things want the voices: the program through `std.sound`, `play` and `music`. hUGEDriver, which plays `music`, writes every voice it has not been told to leave alone, on every tick [V `crates/build/data/hUGEDriver/hUGEDriver.asm` in gbcli, `hUGE_dosound`]. So the rule has to be known before a note sounds.

**The declaration** (proposed), in a scene's body beside `hud` and `sprites cycle`:

`voices pulse2, noise` &nbsp; or &nbsp; `voices all`

**In this scene the program plays these voices itself.** Like `sprites cycle` it is a fixed fact about the scene, so the checker, `ldh budget` and the runtime all know it without running anything.

**The order is program, then effects, then music:**

1. **A voice the scene declares is the program's alone.** The music driver is told to leave it alone, and a `play` of an effect that uses it is silent (lint L-SFX-VOICE-OWNED where the checker can see it; the trace's sound events mark it `dropped`).
2. **An effect borrows its voice from the music** for as long as it lasts, and hands it back. (05 ▸ Audio glue says only that an effect goes "through its routine channel"; [question 77](11-open-questions.md).)
3. **Music has the rest.**

A `std.sound` call on a voice the scene does not own stops the interpreter, naming the voice and the scene; the ROM does not check. A program that calls `std.sound` and declares `voices` in no scene is D-VOICES-UNDECLARED.

**At a scene's start** every voice the new scene owns is stopped, and so is every voice the old scene owned and the new one does not; the music picks such a voice up again at its next note that names an instrument [V the driver skips a muted channel's instrument writes, `hUGEDriver.asm` `checkMute 0, .do_setvol1`, so nothing restores them sooner]. A `goto X seamless` between two scenes that both own a voice leaves it sounding.

**No driver in a program that needs none.** hUGEDriver is linked only when the program declares a `song`. The tracker declares none and owns all four voices, so it carries neither the driver's 100 bytes of RAM [V 06 ▸ Memory layout] nor its tick of 357 to 1,287 M-cycles [V [S3(c)(d)](../2026-11-07-spike-s3cd-stat.md) ▸ audio]. Nothing has to be said to get this.

**How the driver is told** [V, all in `hUGEDriver.asm` at the commit gbcli vendors]. The driver keeps a mask, `_hUGE_mute_mask`, one bit a channel, and its routines that write a channel's registers test the bit first and return: "muted channels are left entirely alone by the driver, so that you can repurpose them". `hUGE_init` zeroes the mask, so the runtime writes it again after every `music NAME`, before the driver's next tick. It writes the byte itself, and does not call `hUGE_mute_channel`, because that routine also cuts the channel's note, which would silence a note the program is sounding. gbcli's rhythm example runs this way, with its effects on a muted channel and the audio log showing that only its own routine writes that channel's registers [V `examples/rhythm/README.md` ▸ "The effects are on channel 2 alone"].

**Two settings are shared, and the last writer wins:** the master volume and the pan. A song's effects 5 and 8 write those whole registers [V `fx_set_master_volume`, `fx_set_pan`], so a song that uses them undoes `sound.master` and `sound.pan`; W-SONG-SETS-MIX says so when a scene with `voices` plays such a song.

**Why a declaration and not a claim at run time.** A claim (`sound.claim(.pulse2)`, later `sound.release`) is more flexible, but then nothing is known statically: the checker cannot say an effect will be silent, `ldh budget` cannot say whether the driver's tick is in a scene's cost, and a claim made on one path and not another is a bug found only by ear. Every use so far is a fixed fact about a screen: a tracker owns everything, a rhythm game keeps one voice for its hit sounds in the play scene, a racer keeps one for its engine, a sound toy owns all four. The options are [question 75](11-open-questions.md).

**What the service does not reach.** Digitized sound (`sample`, in the catalog) feeds the wave voice thousands of times a second from an interrupt of its own. `voices wave` is the ownership it would need; the feeding is hardware-layer work this part does not design.

## Timing and the oracle

**A sound call takes effect at the next frame the tick publishes.** The handler's order gains one step: after it has applied a published frame and enabled interrupts, it runs the sound step, then the music driver's tick (06 ▸ VBlank handler). The step runs only for a tick that published, so:

- **A lag frame delays the program's sound with its picture.** The music does not wait, since the driver ticks every frame.
- **Ticks do not run inside a `cut`**, so a program that sequences sound stalls for the cut's two to four frames (04 §7), though a sounding note rings on. A scene start is a cut unless it is `goto X seamless`. **The tracker is one scene whose screens are modes**, redrawn a few rows a tick under the write budget (▸ `std.tracker`, the editor's helpers), and so never stops the song to change screen.
- **A note starts within about 1.2 ms of the same point in every frame** [I: the handler's work before the sound step varies by at most 1,295 M-cycles, measured for its whole body in [S3(c)(d)](../2026-11-07-spike-s3cd-stat.md) ▸ 5, and an M-cycle is 0.954 µs]. A frame is 16.74 ms.

**A tick-rate tracker is good enough, and this part does not design sub-tick timing.** A tick is 1/59.73 s [I: 4,194,304 ÷ 70,224 = 59.7275 Hz; [V] 06 ▸ The target seam]. With four steps to a beat, s ticks a step is 895.9 ÷ s beats a minute [I: 59.7275 × 60 ÷ 4]:

| ticks a step | 5 | 6 | 7 | 8 |
|---|---|---|---|---|
| beats a minute | 179.2 | 149.3 | 128.0 | 112.0 |

Those jumps are too wide, and the cure is the one trackers have always used: a **groove**, a short list of tick counts taken in turn. `[6, 7]` averages 6.5 ticks, 137.8 beats a minute; `[6, 6, 7, 6, 7]` averages 6.4, 140.0; `[8, 4]` is swing. A groove here has up to 8 entries, so the average moves in eighths of a tick, about 3 beats a minute near 140 [I: 895.9 ÷ 6.375 − 895.9 ÷ 6.5 = 2.7]. The price is that single steps differ by one tick, 16.7 ms. That is the grid every once-a-frame music driver has, hUGEDriver with its timer off included [V `gbcli help music` ▸ `timer off | timer on D`].

Finer timing would mean running the player from the timer interrupt, outside the tick. Then the interpreter, which has no timing model (04 §11), could not say when a note starts, and the oracle would have nothing to compare. **Recommend: stay on the tick.** If a later program needs a tempo the grid cannot give, the place to look is the tick's own rate, not a second clock.

**What is compared.**

1. **The image, as state.** `std.sound`'s `var`s are in the trace's `vars` like any others, read at each tick boundary. The handoff at publication clears the marks on both sides, so the two agree whenever the compiler is right. This is the ordinary oracle; it needs nothing new.
2. **The writes, against gbcli's audio log.** The sound step's Rust model turns a tick's marks and image into the list of register writes it must make, and the trace gains `sound: [[addr, value], …]` for a tick that published any. On the ROM side `gbcli run --audio-log --json` gives every sound-register write with its `frame`, `ly`, writer `pc`, `addr` and `value` [V `crates/gbcli/tests/cli/golden/audio.json.txt`]. The oracle keeps the rows whose writer is the sound step, groups them by frame, and compares the groups in order with the trace's. S3(d) compared the driver's writes the same way, as (frame offset, register, value) over 590 frames [V]. Filtering by writer is what separates the program's writes from the driver's; gbcli's `--audio-summary` already names writers by symbol [V rhythm README].
3. **Not compared: samples.** Whether the registers make the right sound is the emulator's business and gbcli's (`--wav`, `--piano`), as 05 ▸ Audio glue already says of effects and songs.

**The interpreter** runs `std.sound` as it runs any LoadHigh, so it holds the image; it makes no sound. A player that wants to hear a program without building it can feed the trace's `sound` writes to any Game Boy sound model, since they are the real register writes; that is tooling, and not designed here.

## What it looks like in a program

The tracker's phrase screen. `voices all` cannot be parsed yet, so it is a comment here.

```ldh
use std.sound
use std.tracker

var piece: tracker.Song saved                // the song: 2,442 bytes, in the save record
var deck: tracker.Player
var at: u8 = 1                               // the phrase on screen, 1 to 32

actor Caret 8x8 sprite caret {
  cur: tracker.Cursor = tracker.Cursor()
  every frame {
    if !held.a { tracker.steer(&cur, 4, 16) }
    pos = ((cur.col as px) * 24 + 16, (cur.row as px) * 8 + 8)
  }
}

proc edit(c: tracker.Cursor) {               // A held: the pad changes the value under the caret
  let was = piece.phrases[at -| 1].steps[c.row]
  var st = was
  if c.col == 0 { st.note = tracker.nudge(st.note, 1, 84, 1, 12) }
  if c.col == 1 { st.inst = tracker.nudge(st.inst, 0, 15, 1, 4) }
  if c.col == 2 { st.cmd = tracker.nudge(st.cmd as u8, 0, 7, 1, 1) as tracker.Cmd }
  if c.col == 3 { st.arg = tracker.nudge(st.arg, 0, 255, 1, 16) }
  if st != was {
    piece.phrases[at -| 1].steps[c.row] = st
    tracker.show_step(st, 2, 1 + c.row)
    if c.col < 2 { tracker.preview(&deck, piece, 0, st.note, st.inst) }   // hear it as it is entered
  }
}

scene Edit {
  // voices all                              (proposed: this scene plays all four voices itself)
  every frame { tracker.step(&deck, piece) }
  on press start {
    if deck.playing { tracker.halt(&deck) } else { tracker.audition(&deck, at, 0) }
  }
  on press select { tracker.solo(&deck, 0) }
  let loaded = restore(0)
  if !loaded { tracker.reset(&piece) }
  spawn Caret(pos: (16, 8))
  tracker.show_rows(piece.phrases[at -| 1], 2, 1, 0, 8)     // 8 rows a tick stays inside the write budget
  yield
  tracker.show_rows(piece.phrases[at -| 1], 2, 1, 8, 8)
  loop {
    yield
    if held.a { edit(Caret.cur) }
    if pressed.b { save(0) }
  }
}
```

Every effect is visible where it happens: `&deck` is the player that gets stepped, `piece` is read and never written by the kernel, and the only writes to the song are the author's own, in `edit`. The caret is a sprite, so moving it costs no writes.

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
  return a + ((gap * f) >> 8)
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

proc sweep(s: Sweep) {                       // pulse one's; kept until changed, heard from its next strike
  image[P1] = (min(s.pace, 7) << 4) | (((s.way == .down) as u8) << 3) | min(s.shift, 7)
}

proc wave(level: Level, p: u16, length: u8 = 0) {
  let per = wave_period(p)
  image[WV] = 0x80
  image[WV + 1] = (0 - length) as! u8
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

proc stop(v: Voice) { pending[v as u8] = .stop }

proc pan(v: Voice, to: Pan) {
  let n = v as u8
  let right = ((to as u8) & 1) << n
  let left = (((to as u8) >> 1) << 4) << n
  mix_pan = (mix_pan & ~(0x11 << n)) | left | right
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

- **strike:** write the voice's bytes in order, the last with the start bit (bit 7) added. The start bit is never kept in the image, so a later tune cannot restart a note. For the wave voice: turn it off first, load the 16 `cells` bytes if a new shape is waiting, turn it on, then write. The off-and-on is there because starting the wave voice while it reads a sample corrupts its samples on the original Game Boy [V the driver's `play_ch3_note` does the same, with that comment].
- **tune:** write the two period bytes.
- **stop:** write 0 to the envelope byte, or to the wave voice's on byte, which turns the voice's output off [R: Pan Docs ▸ Audio details ▸ DACs].
- then, if the mix changed, the master volume and the pan.

The marks are then idle. The handoff is in two halves so that neither executor sees a half-applied tick: at publication, in main code, the marks and `fresh` move to a latch the hardware layer owns and are cleared in the image; the handler's step works from the latch. The image's bytes cannot change between the two, since the next tick does not start until the handler has run (04 §7).

**The noise scale** [R: the noise clock is 262,144 ÷ (r × 2^s) Hz, r = 0 counting as ½, Pan Docs ▸ NR43]. Rate 0 to 55 walks s from 13 down to 0 and r through 7, 6, 5, 4, which is four even steps to the octave with no rate repeated [I: at one s the clock is in the ratios 1/7, 1/6, 1/5, 1/4, and the next s begins at 2/7, above 1/4]; 56 to 59 are r = 3, 2, 1, 0 at s = 0.

### Typing notes

- *Widths.* `-|` keeps its operands' type (04 §6), so `64 -| min(t.length, 64)`, `59 -| r` and `PERIODS[n + 1] -| a` stay unsigned where `-` would widen to a signed type. `gap * f` is `u8 × u8`, a `u16` that cannot wrap; adding `a` stays `u16`. `(0 - length) as! u8` is 256 − length on purpose, the wave voice's length counter.
- *Enums as numbers.* `t.duty as u8`, `level as u8`, `v as u8` and `which as u8` read a member's tag; the members are declared in the hardware's order, so no table is needed. `(s.way == .down) as u8` is 0 or 1 (04 §6 ▸ `as` from `bool`). The sweep's bit is set for *down* and the envelope's for *up* because that is how the two registers read [R].
- *Fine pitch.* `period_at` reads one table entry when `fine` is 0, which is every note a tracker strikes, and interpolates between two when it is not. The table is a top-level `let`, so it is a constant in ROM (03 ▸ Inference), written out with the formula that makes it. hUGEDriver's own table, taken from an older published list, differs from it in 6 of its 72 entries, by 1 in five and by 2 in one [V: `python3 -B -I scripts/sound_periods_compare.py ../gbcli/crates/build/data/hUGEDriver/hUGE_note_table.inc`; `scripts/sound_periods.py` prints the table].
- *Callables.* Everything that writes the image is a `proc`, so a strike is a statement and never part of an expression. `pitch` and the period helpers are `fn`s.
- *Preconditions.* None stop the program: every argument is clamped to its range (`min(e.level, 15)`, `min(rate, 59)`), since a tracker passes values a user typed.

## The kernel, `std.tracker`

Records hold the song and the player, procs step and draw; the kernel owns no state and no loop (05 ▸ Kernels). The author declares the song and the player, and calls `step` from their own `every frame`.

**The song.** A **step** is one line of a phrase: a note, an instrument, a command and its argument. A **phrase** is 16 steps for one track. A **song row** names a phrase for each of the four tracks, and the song plays its rows in order and starts again. The four tracks are the four voices, in order: pulse one, pulse two, wave, noise.

```ldh
// std.tracker. A note is a semitone above C1, 1 to 84; 0 is an empty step.
use std.sound

let OFF: u8 = 255                            // a step's note that silences the track
let TOP: i16 = 21504                         // note 84, as a pitch

enum Cmd { plain, arp, slide, vib, chop, vol, hop, groove }

record Step { note: u8 = 0, inst: u8 = 0, cmd: Cmd = .plain, arg: u8 = 0 }
record Phrase { steps: Step[16] }
record Row { cells: u8[4] }                  // a phrase number a track, 1 to 32; 0 leaves the track silent
record Inst {
  duty: sound.Duty = .half,                  // the pulse tracks
  env: sound.Env = sound.Env(),              // level, direction, pace
  length: u8 = 0,
  shape: u8 = 0,                             // the wave track: which of the song's four shapes
  hiss: sound.Hiss = .long,                  // the noise track
}
record Shape { samples: u8[32] }
record Groove { ticks: u8[8] }               // ticks a step, taken in turn; a 0 ends the list
record Song {
  rows: Row[32], length: u8 = 1,             // `length` rows play, then the song starts again
  phrases: Phrase[32],
  insts: Inst[15],                           // instrument 1 is insts[0]; 0 in a step keeps the track's last
  waves: Shape[4],
  grooves: Groove[4],
}

record Track {
  phrase: u8 = 0, note: u8 = 0, inst: u8 = 0,          // note 0: nothing sounding
  cmd: Cmd = .plain, arg: u8 = 0,
  age: u8 = 0, phase: u8 = 0, bend: i16 = 0,
  loaded: u8 = 0, muted: bool = false,                 // loaded: the wave shape in the voice, plus 1
}
record Player {
  playing: bool = false, looping: bool = false,
  row: u8 = 0, step: u8 = 0, left: u8 = 0,             // left: ticks left in this step
  groove: u8 = 0, beat: u8 = 0, hop: bool = false,
  tracks: Track[4],
}
```

**The commands.** A step's command works from that step until the track's next step that has one:

| command | argument | does |
|---|---|---|
| `plain` | — | nothing |
| `arp` | two digits, x and y | cycles the note, the note + x and the note + y semitones, one a tick |
| `slide` | signed, 16ths of a semitone | moves the pitch that much every tick |
| `vib` | speed x, depth y | wobbles the pitch: a cycle every 32 ÷ x ticks, 2^y ÷ 64 of a semitone deep |
| `chop` | ticks | silences the note that many ticks into the step; 0 at once |
| `vol` | 0 to 15 | strikes this step's note at that level instead of the instrument's |
| `hop` | — | ends the phrase after this step: every track moves to the next song row |
| `groove` | 0 to 3 | switches the groove, for the whole song |

```ldh
// ---- starting and stopping -------------------------------------------------------------

proc reset(inout s: Song) {                  // usable instruments, a 6-tick groove and a ramp for each shape
  s.length = 1
  for i in 0..15 { s.insts[i] = Inst() }
  for i in 0..4 {
    s.grooves[i].ticks[0] = 6
    s.grooves[i].ticks[1] = 0
    for k in 0..32 { s.waves[i].samples[k] = k >> 1 }
  }
}

proc blank(inout ph: Phrase) {
  for k in 0..16 { ph.steps[k] = Step() }
}

proc begin(inout p: Player, s: Song, row: u8) {          // play the song from `row`
  quiet(&p)
  p.looping = false
  p.row = min(row, rows_of(s) -| 1)
  load_row(&p, s)
  p.playing = true
}

proc audition(inout p: Player, phrase: u8, track: u8) {  // loop one phrase on one track
  quiet(&p)
  p.looping = true
  p.tracks[track & 3].phrase = min(phrase, 32)
  p.playing = true
}

proc halt(inout p: Player) { quiet(&p) }

proc quiet(inout p: Player) {                // stop, and silence all four voices
  p.playing = false
  p.step = 0
  p.left = 0
  p.beat = 0
  p.hop = false
  for i in 0..4 {
    p.tracks[i].phrase = 0
    p.tracks[i].note = 0
    sound.stop(i as sound.Voice)
  }
}

fn rows_of(s: Song) -> u8 { return clamp(s.length, 1, 32) }

proc load_row(inout p: Player, s: Song) {
  for i in 0..4 { p.tracks[i].phrase = min(s.rows[p.row].cells[i], 32) }
}
```

```ldh
// ---- the engine: once a tick -------------------------------------------------------------

proc step(inout p: Player, s: Song) {
  if !p.playing { return }
  if p.left == 0 {
    enter(&p, s)                             // a step's first tick: read it on every track
  } else {
    for i in 0..4 { carry(&p.tracks[i], i) } // its later ticks: the commands in force
  }
  p.left -= 1
  if p.left == 0 { advance(&p, s) }
}

proc enter(inout p: Player, s: Song) {
  for i in 0..4 {
    let n = p.tracks[i].phrase
    if n != 0 {
      let st = s.phrases[n -| 1].steps[p.step]
      if st.cmd == .groove {
        p.groove = st.arg & 3
        p.beat = 0
      }
      if st.cmd == .hop { p.hop = true }
      strike(&p.tracks[i], s, i, st)
    }
  }
  var t = s.grooves[p.groove].ticks[p.beat]
  if t == 0 { t = 6 }                        // an empty groove plays at 6
  p.left = t
  p.beat = (p.beat + 1) & 7
  if s.grooves[p.groove].ticks[p.beat] == 0 { p.beat = 0 }
}

proc advance(inout p: Player, s: Song) {     // after a step's last tick
  p.step += 1
  if p.step < 16 && !p.hop { return }
  p.step = 0
  p.hop = false
  if p.looping { return }
  p.row += 1
  if p.row >= rows_of(s) { p.row = 0 }
  load_row(&p, s)
}

proc strike(inout t: Track, s: Song, i: u8, st: Step) {
  t.cmd = st.cmd
  t.arg = st.arg
  t.age = 0
  if st.inst != 0 { t.inst = min(st.inst, 15) }
  if st.note == OFF || (st.cmd == .chop && st.arg == 0) {
    t.note = 0
    sound.stop(i as sound.Voice)
    return
  }
  if st.note == 0 { return }                 // an empty step: its command works on the note still sounding
  t.note = min(st.note, 84)
  t.phase = 0
  t.bend = 0
  if t.muted || t.inst == 0 { return }
  sing(&t, s, i)
}

proc sing(inout t: Track, s: Song, i: u8) {  // strike the track's note with its instrument
  let k = s.insts[t.inst -| 1]
  var e = k.env
  if t.cmd == .vol { e.level = min(t.arg, 15) }
  let p = sound.pitch(t.note)
  if i == 0 { sound.pulse(.one, sound.Tone(duty: k.duty, env: e, length: k.length), p) }
  if i == 1 { sound.pulse(.two, sound.Tone(duty: k.duty, env: e, length: k.length), p) }
  if i == 2 {
    let w = k.shape & 3
    if t.loaded != w + 1 {
      sound.shape(s.waves[w].samples)
      t.loaded = w + 1
    }
    sound.wave(wave_level(e.level), p, k.length)
  }
  if i == 3 { sound.noise(k.hiss, e, t.note -| 1, k.length) }
}

fn wave_level(v: u8) -> sound.Level {        // the wave voice has four volumes and no envelope
  if v == 0 { return .silent }
  if v < 6 { return .quarter }
  if v < 12 { return .half }
  return .full
}
```

```ldh
// ---- commands, on a step's later ticks --------------------------------------------------

let TRI: i8[8] = [0, 2, 4, 2, 0, -2, -4, -2]

proc carry(inout t: Track, i: u8) {
  if t.note == 0 || t.muted { return }
  t.age +|= 1
  let v = i as sound.Voice
  let base = (t.note as i16) << 8
  match t.cmd {
    .arp => {
      t.phase = if t.phase >= 2 { 0 } else { t.phase + 1 }
      var up: u8 = 0
      if t.phase == 1 { up = t.arg >> 4 }
      if t.phase == 2 { up = t.arg & 15 }
      sound.tune(v, bent(base + ((up as i16) << 8)))
    }
    .slide => {
      t.bend +|= ((t.arg as! i8) as i16) << 4
      sound.tune(v, bent(base + t.bend))
    }
    .vib => {
      t.phase = ((t.phase as u16) + (((t.arg >> 4) as u16) << 3)) as! u8
      sound.tune(v, bent(base + ((TRI[t.phase >> 5] as i16) << (t.arg & 7))))
    }
    .chop => {
      if t.age == t.arg {
        sound.stop(v)
        t.note = 0
      }
    }
    _ => {}
  }
}

fn bent(p: i16) -> u16 { return clamp(p, 0, TOP) as u16 }

// ---- preview, mute and solo ---------------------------------------------------------------

proc preview(inout p: Player, s: Song, track: u8, note: u8, inst: u8) {   // sound one note now
  let i = track & 3
  if note == 0 || note == OFF || inst == 0 { return }
  p.tracks[i].note = min(note, 84)
  p.tracks[i].inst = min(inst, 15)
  p.tracks[i].cmd = .plain
  sing(&p.tracks[i], s, i)
}

proc release(inout p: Player, track: u8) {   // end a previewed note
  p.tracks[track & 3].note = 0
  sound.stop((track & 3) as sound.Voice)
}

proc mute(inout p: Player, track: u8, hushed: bool) {
  let i = track & 3
  p.tracks[i].muted = hushed
  if hushed { sound.stop(i as sound.Voice) }
}

proc solo(inout p: Player, track: u8) {      // mute every track but one
  for i in 0..4 { mute(&p, i, i != (track & 3)) }
}

proc unmute(inout p: Player) {
  for i in 0..4 { p.tracks[i].muted = false }
}
```

**The editor's helpers.** What the language already has does most of the screen: `text … at` in the built-in fixed font draws a row of cells (04 §7), a template shows a number or a table row's text (03 ▸ Templates), the caret is a sprite, and a long list scrolls by drawing it once on the background, which is 32 rows tall, and moving `camera.y` under a `hud` that holds the heading still. Three things are missing, and the kernel adds them: a step drawn as a tracker shows it, a caret that repeats while the pad is held, and a value changed by the pad.

```ldh
// ---- the editor's helpers -------------------------------------------------------------------

record Name { name: text }
table keys: Name (name) {
  "C-"
  "C#"
  "D-"
  "D#"
  "E-"
  "F-"
  "F#"
  "G-"
  "G#"
  "A-"
  "A#"
  "B-"
}
table hex: Name (name) {
  "0"
  "1"
  "2"
  "3"
  "4"
  "5"
  "6"
  "7"
  "8"
  "9"
  "A"
  "B"
  "C"
  "D"
  "E"
  "F"
}
table marks: Name (name) {                   // one letter a command, in Cmd's order
  "-"
  "A"
  "S"
  "V"
  "C"
  "L"
  "H"
  "G"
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

proc show_step(st: Step, col: u8, row: u8) { // ten cells: "C-4 01 A37"
  if st.note == 0 {
    text "---" at (col, row)
  } else if st.note == OFF {
    text "OFF" at (col, row)
  } else {
    text "{keys[key_of(st.note)].name}{octave_of(st.note)}" at (col, row)
  }
  text "{hex[st.inst >> 4].name}{hex[st.inst & 15].name} {marks[st.cmd as u8].name}{hex[st.arg >> 4].name}{hex[st.arg & 15].name}" at (col + 4, row)
}

proc show_rows(ph: Phrase, col: u8, row: u8, first: u8, count: u8) {   // `count` steps from `first`, one a line
  var k = first
  repeat count {
    if k < 16 { show_step(ph.steps[k], col, row + k) }
    k += 1
  }
}

proc show_cells(r: Row, col: u8, row: u8) {  // a song row, eleven cells: "01 02 00 0A"
  text "{hex[r.cells[0] >> 4].name}{hex[r.cells[0] & 15].name} {hex[r.cells[1] >> 4].name}{hex[r.cells[1] & 15].name} {hex[r.cells[2] >> 4].name}{hex[r.cells[2] & 15].name} {hex[r.cells[3] >> 4].name}{hex[r.cells[3] & 15].name}" at (col, row)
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
    return v - 1
  }
  return v
}

fn nudge(v: u8, lo: u8, hi: u8, small: u8, big: u8) -> u8 {   // the pad's presses change a value, within lo to hi
  var n = v as i16
  if pressed.right { n += small as i16 }
  if pressed.left { n -= small as i16 }
  if pressed.up { n += big as i16 }
  if pressed.down { n -= big as i16 }
  return clamp(n, lo as i16, hi as i16) as u8
}
```

**What the kernel does not do.** It installs no handlers and reads no button but the pad in `steer` and `nudge`, which the author gates (`if held.a { … }`): which button plays, which mutes and what the screens are belong to the author. It draws no frame, heading or caret. It does not name songs: editable text is not specified anywhere (catalog ▸ What the use cases ask of the runtime), so a song is known by its save slot. It has no instrument tables; `arp`, `slide` and `vib` do that work as commands. And it does not copy, paste or undo.

### Typing notes

- *The song is read, never written.* `step`, `begin` and `preview` take `s: Song` by value, which passes the author's 2,442 bytes without copying (03 ▸ Parameters). No kernel proc that takes the song by value writes it, so `tracker.step(&deck, piece)` passes exclusivity. `reset` and `blank` take what they write `inout`.
- *Nothing in the kernel is a task,* so [open question 66](11-open-questions.md) (is a task's by-value argument copied?) touches none of it. A task may not take the song `inout` (D-INOUT-IN-TASK) and under 66's recommendation would copy it whole by value, so **work on the song that takes several ticks is the author's loop around a proc**: the example draws a phrase with two `show_rows` calls and a `yield` between, and a "new song" clears a few phrases a tick with `blank`.
- *Passing a part on.* `carry(&p.tracks[i], i)` and `strike(&p.tracks[i], s, i, st)` lend one element of an `inout` record for the call; `sing(&t, s, i)` and `quiet(&p)` pass an `inout` parameter on.
- *Zero is empty.* A step's note 0, a row's cell 0, a step's instrument 0 and `Track.loaded` 0 all mean "none", and an all-zero `Player` is a stopped player. So the bodies are right whether an array field of a record starts as zeros or as its element's defaults, which no part states (TG-2).
- *Pitch arithmetic is `i16`.* A note is at most 84, so `(t.note as i16) << 8` is at most 21,504 and a bend or wobble added to it cannot leave `i16`; `bent` clamps to the range and narrows. `t.bend +|= …` saturates, so a long slide stops at the edge and does not wrap.
- *Wrapping on purpose.* The vibrato's phase goes round a `u8` circle, written in `u16` and narrowed with `as!` so the interpreter's overflow check does not report it, as the shmup's angles are. `t.arg as! i8` reads the step's byte as signed.
- *Indexes.* `n -| 1`, `t.inst -| 1` and `at -| 1` stay `u8`; each is guarded or clamped so it is in range (`n != 0`, `t.inst` is 1 to 15 where `sing` is reached). `i as sound.Voice` is an integer to an enum, interpreter-checked, with `i` from `0..4` or masked with `& 3`.
- *Loops.* `for` over a range and `repeat count` are bounded by construction. `key_of` and `octave_of` loop at most 7 times for a note up to 84; `max 8` is their bound.
- *Templates.* Each `text` is shown at once, so its holes may be any expression (03 ▸ Templates): a table row's `text` field picked by a computed index, or a call to a `fn`. `{octave_of(st.note)}` is a `u8` in minimal digits.
- *Input in a `fn`.* `nudge` reads `pressed`, which a `fn` may (the paper RPG's `held_dir`); it writes nothing.
- *Preconditions, not checked:* a `show_step` note is 0, `OFF` or at most 84; `steer`'s `cols` and `rows` are at least 1.

**Bit-determinism.** Integers only. Both executors run the same `std.sound` and `std.tracker` source; the period table and the three name tables are ROM constants; the engine reads no `rand`; and the sound step is defined write by write, so the trace's `sound` list is a function of the image and the marks.

### Cost

**Memory** [I: the sums of the records' fields, one byte for a `u8`, a `bool` and an enum, two for an `i16`]:

| what | bytes | where |
|---|---|---|
| a `Step` | 4 | |
| a `Phrase`, 16 steps | 64 | |
| a `Song`: 32 rows (128) and `length` (1), 32 phrases (2,048), 15 instruments of 7 (105), 4 shapes (128), 4 grooves (32) | **2,442** | the author's `var`; 30% of the 8,192 bytes of RAM |
| a `Player`: 8, and 4 tracks of 11 | 52 | the author's `var` |
| `std.sound`: the image 18, the samples 16, the marks 4, three more | 41 | the service's `var`s, plus a 5-byte latch in the hardware layer |
| the period table, and the three name tables | 146, and about 120 | ROM [I: 73 × 2; 36 rows of one or two letters with a pointer each] |

**Saving.** The author marks the song `saved`, so `save(slot)` copies it to the cartridge with the record's header (05 ▸ Save/SRAM). An 8 KB cartridge holds three songs [I: 3 × (2,442 + a few bytes of header) is about 7,350 of 8,192]. A song is 32 rows of 16 steps: at 6 ticks a step that is 51 seconds without a repeat [I: 32 × 16 × 6 ÷ 59.73], and phrases are meant to be reused.

**Time** [I: instruction counts for code that is not yet compiled, in the manner of 05 ▸ `props_at`; not measured; ±50%]. A frame is 17,556 M-cycles.

| piece | cost | from |
|---|---|---|
| the sound step, nothing marked | ≈ 25 M | four tests |
| the sound step, the most it can do | ≈ 280 M, 37 register bytes | pulse 5 + 4 bytes, wave 1 + 16 + 5, noise 4, mix 2, at about 5 M a byte, plus the dispatch |
| `sound.pulse`, a whole semitone | ≈ 200 M | one 16-bit table read, the envelope's shifts, four stores |
| `sound.tune` with a fine pitch | ≈ 350 M | two table reads and a `u8 × u8` product |
| `step`, a step's first tick, four tracks striking | ≈ 2,200 M | per track: the step's address (shifts), the instrument, a `Tone`, the strike, about 500 M |
| `step`, a later tick, four commands running | ≈ 1,600 M | `carry` and `tune`, about 400 M a track; about 40 M for a track with none |
| `show_rows`, 8 steps | ≈ 5,000 M, and 152 of the 170 bytes of write budget | 16 `text` statements with their holes; 8 × (3 + 5) + 8 × (6 + 5) bytes charged [I: length + E, E = 5, 04 §7] |

So a playing tick is at most about 2,500 M with the sound step, 14% of a frame; the tick that also redraws half a phrase is about 7,500 M, 43%. There is no music driver in the program to add to it. **The write budget is the tighter limit:** a whole phrase is 304 charged bytes, so it is drawn over two ticks, and an edit redraws one step, 19 bytes.

### Checked against what it must do

There is no bake-off spec for the tracker. These are the behaviors the test's program should show, with how the bodies meet them, by reading [I: no model has been run; the kernels' `test` blocks are the check when they are built]:

- **K1. A step lasts its groove's ticks.** With groove `[6, 7]`, steps start at ticks 0, 6, 13, 19, 26 of `begin`: `enter` sets `left` from the groove and moves `beat` on; `step` counts it down and `advance` runs on its last tick.
- **K2. A note starts on its step's first tick, on its track's voice.** `enter` calls `strike` for each track with a phrase; `sing` strikes the voice for the track's number. In the audio log the strike's rows carry the frame of that tick's publication.
- **K3. A song loops, and a phrase can loop alone.** `advance` wraps `row` at `rows_of(s)`; `audition` sets `looping`, which keeps the row.
- **K4. `hop` ends a phrase early for every track**, on the step that carries it: `enter` sets the flag and `advance` reads it.
- **K5. A muted track makes no sound and keeps its place.** `strike` still records the note and returns before `sing`; `carry` returns at once; `mute` stops the voice.
- **K6. Entering a note sounds it.** The example's `edit` calls `preview`, which strikes with the instrument given and touches nothing the engine counts with.
- **K7. A saved song comes back.** The song is one `saved` `var`; 04 §8.
- **K8. The program's voices are written by the sound step alone.** No `song` is declared, so no driver is linked; `gbcli run --audio-summary` names every writer.

### What was checked

The bodies were written to scratch files and run through the toolchain's checker, `cargo run -q -p ldh -- check FILE`, on 2026-11-10:

- **`std.sound` as printed**, with a `game` line and a scene added, since `ldh check` takes a program: clean.
- **`std.tracker` and the example as printed**, in one file after `std.sound`, with the `use` lines removed and the prefixes `sound.` and `tracker.` taken off, since `ldh-std` does not embed the two modules: clean. The file was made from this part's own code blocks by a scratch script, not kept.
- **Both files through the executable grammar**, `uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 scripts/ldh_grammar_check.py FILE FILE`: 2 parsed, 0 failed.

What that does not show: the checker accepts the `voices` comment as a comment, so the declaration is unparsed; it does not check a template hole's format, so `{n:02x}` passing means nothing; and no body has been run, by the interpreter or as a ROM.

### Where it lands

When the questions are ruled, each part gains:

| part | gains |
|---|---|
| 02 and `scripts/ldh.lark` | the scene declaration `voices NAME, …` and `voices all`; `voices` joins the words the lexer reads as a scene declaration at the start of a scene's line, as `sprites` does |
| 03 ▸ Templates | (question 76) the formats `{n:x}`, upper-case hexadecimal in minimal digits, and `{n:02x}`, zero-padded to a width |
| 04, a new section "Sound" after §7 | this part's ▸ The sound service (the three verbs, the units, "published with the frame") and ▸ Who owns a voice, as the normative text; in §11, the image is compared as `var`s and the `sound` writes are compared for a tick that published any |
| 05 ▸ the layer table | the hardware layer row gains "the sound step"; the runtime row's "audio glue" becomes "`std.sound`, the effect player, the music glue" |
| 05 ▸ Audio glue | replaced by: "**Sound.** A program plays the voices itself through `std.sound` ([05-kernel-tracker.md](05-kernel-tracker.md)): its calls write an image that the VBlank handler's sound step applies for each published tick. `music song` calls hUGEDriver's `hUGE_dosound` once per frame from the handler, after the sound step; the driver is linked only when the program declares a `song`. A scene's `voices` are the program's: the runtime sets the driver's mute mask for them at the scene's start and after every `music NAME`, since `hUGE_init` clears it. `play` runs an effect as timed strikes through the same image, on a voice it borrows from the music for the effect's length; an effect whose voice the scene owns is silent. The interpreter runs `std.sound` like any LoadHigh and models `play` and `music` as events; the oracle compares the image as state, the events, and the sound step's register writes against `gbcli run --audio-log`. Sound output is gbcli's job." |
| 05 ▸ Kernels | `std.sound` and `std.tracker` in the list, with a link here; the catalog's `apu`, `sequencer` and `trackerui` rows point here |
| 06 ▸ The target seam | the profile lists the target's voices and each one's pitch range |
| 06 ▸ Memory layout | the hardware layer row gains the sound latch (5 bytes, in HRAM); `std.sound`'s 41 bytes are `var`s; hUGEDriver's ~100 bytes only when a `song` is declared |
| 06 ▸ Interrupts ▸ VBlank handler | after `ei` and before the audio tick: "if the sound latch is set, run the sound step and clear it". `Publish` moves the marks into the latch |
| 06 ▸ Budgets | `ldh budget` charges a scene the driver's tick only when the program declares a `song`, and names the scene's voices |
| 06 ▸ Trace | `sound?: [[addr, value], …]`, the sound step's writes for the tick, compared; the ROM side is the audio log's rows whose writer is the sound step, grouped by frame |
| 08 | D-VOICE-UNKNOWN (`voices` names something that is not one of the target's voices; lists them); D-VOICES-UNDECLARED (the program calls `std.sound` and no scene declares `voices`); L-SFX-VOICE-OWNED (a scene's own `play` of an effect on a voice the scene owns); W-SONG-SETS-MIX (a scene with `voices` plays a song that uses effect 5 or 8); and the interpreter's stop, "scene Title does not own pulse2" |
| 09 ▸ Authoring forms | an `sfx` names the voice it plays on (the sketch's `ch1 …` already does); (question 77) the effect format is timed strikes in `std.sound`'s terms |
| `ldh-std`, `ldh help sound` | embed `std/sound.ldh` and `std/tracker.ldh`; the help page gains the three verbs, `voices`, and a pointer to `std.tracker` |

### Gaps these bodies hit

Each is a design question or a limit. The bodies use the recommended answer.

- **TG-1. The surface itself.** A `std` module with state, a hardware-layer step and a scene declaration. *Recommend:* as above. Questions 74 and 75.
- **TG-2. What an array field of a record starts as** (`tracks: Track[4]` in `Player()`, `var piece: Song`) is not stated: zeros, or each element's defaults. The bodies are right either way. *Recommend:* each element's defaults, as a spawn gives an actor's fields; it needs a line in 03 ▸ Arrays, and no question unless the integrator finds the two readings differ somewhere.
- **TG-3. No hexadecimal in a template.** The bodies spell each digit through a 16-row table, which works today and makes `show_cells` one long line. *Recommend:* add the format. Question 76.
- **TG-4. What `play` does underneath is one sentence in 05** ("sfx through its routine channel"), and gbcli has no effect format yet. The ownership order needs effects to have a place, so this part gives them one. *Recommend:* effects are timed strikes through `std.sound`'s image. Question 77.
- **TG-5. A test cannot ask what is sounding.** A `test` can read the player (`expect deck.tracks[0].note == 37`) and the oracle compares the writes, but there is no author-level "pulse one is playing C4": the hardware ends a note by its envelope or length without telling the program. *Recommend:* leave it; the audio log is the check.
- **TG-6. A cut stops the program's sequencing.** Above, ▸ Timing. The tracker avoids cuts. *Recommend:* leave it, and say so in `ldh help sound`.
- **TG-7. Sizes are the kernel's.** A record's array sizes are fixed where it is declared, so an author cannot ask for 64 phrases without copying the module. *Recommend:* leave it; 32 phrases is a third of RAM already.

## Questions for Ben

Questions 74 to 77 are in [11-open-questions.md](11-open-questions.md), moved there at integration (2026-11-10); 78 is unused.
