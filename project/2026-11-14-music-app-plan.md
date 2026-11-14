# Plan: the music app in edition 1

2026-11-14, forty-fourth session. Ben ruled that the music app is one of edition 1's example programs, beside the platformer and the other reference games, and that its reference is the prototype ROMs, not a byte-for-byte match (rulings ▸ Eighty-fourth round). This plan is leaf `noCeEH`'s detail pass. **Imported 2026-11-14 under job root `lOMskt`** (leaves `ynf9wH` sound, `ScqeEB` art, `wTXM7d`, `5ZlUlV`, `cCaLig`, `EugCo6`, `aI7HDK`, `HG0a4v`); the tracker is now the plan.

## Where it stood

- **Designed and checked.** [05-kernel-sequencer.md](design/05-kernel-sequencer.md) holds `std.sound`, `std.sequencer` and the app's program: four scenes (Stage, Chooser, Flair, Options) plus Begin, with sprite parts set by `wear`, a `saved` song, `voices all` in every scene and `goto … seamless fade 4` between screens. ldh-std embeds `std/sound.ldh` and `std/sequencer.ldh`. The program (05, the block under ▸ What it looks like in a program, 277 lines) checks clean today (`ldh check`, exit 0).
- **Not run.** `ldh run` stops at Begin's first scene setting: "the interpreter does not run a scene setting (part 2) yet" (ldh-interp assets.rs and model.rs run only `map` and `hud`). Nothing in ldh-interp handles `voices`, `seamless`, parts or `wear`, `saved` variables, or a trace's `sound` writes.
- **No sound per creature.** 05 says a creature is how a note starts and ends (an `Inst`: envelope, length, waver, how low the part sits) and that the program copies one in from "its own cast", but no cast exists: no creature of the fifteen has a sound designed. The interface names only three characters (Froggy plucks, Bun holds, Mimi wavers), two of them not in the roster.
- **No art.** The program names `lead.png`, `harmony.png`, `bass.png` and `drums.png`, which don't exist; spike S12 drew the creatures as text grids (`spikes/s12/art/`, converted by `spikes/s12/convert.py`).
- **The prototypes.** Spike S12's band view ROM (`spikes/s12/s12-band-view.gb`, [finding](2026-11-10-spike-s12-band-view.md)) plays the band view with its sound and buttons. Spike S14's ROM (`spikes/s14/s14-streaming.gb`, [finding](2026-11-10-spike-s14-streaming.md)) measures a seamless change to Song Options and a change of flair by parts. Both are hand-written RGBDS, not LoadHigh.

## Order and why

Two design leaves come first and run beside the interpreter work, on the main thread with Ben: each creature's sound, and the creatures' art. The interpreter comes first among the builds, as it did for the platformer: the app is playable before the backend exists, and its traces become what the oracle compares. The seamless scene change and parts need the write queue that leaf `qNbiK8` is building, so they wait for it. The backend's share joins stage 4 after R7, and the comparison with the prototypes closes the app.

## What binds every leaf

- **The prototypes are the reference for behavior, not for bytes, names, art or timbres** (rulings ▸ Eighty-fourth round 2 and 3). Compare what S12 and S14 do: the band view's layout, the step timing (7.466 frames a step at 120 bpm), which notes play on which steps, what each button does, and S14's fade and stream timings. Don't freeze their bytes or a trace of them as a fixture to match. Their creatures (Bun, Froggy, Moss, Tusk) and timbres were placeholders: names and art follow the roster of fifteen ([interface](2026-11-10-music-app-interface.md) ▸ Flair, the tricks and the band, 5), and each creature's sound follows leaf `ynf9wH`.
- **The design's program is the starting point.** Port 05's four scenes as written, into `examples/`; where running them shows the design wrong, fix 05 and say so with a Revision, as any design part is corrected.
- **Sound in the interpreter is state, not audio** (05 ▸ Timing and the oracle): the interpreter holds `std.sound`'s image and records the register writes each published tick makes; it makes no sound.

## The tasks

```yaml
tasks:
  - title: Design each creature's sound in the music app
    ref: voice
    labels: [decision]
    desc: |
      Why: Ben (2026-11-14): "I think we need to design what each character's sound is." The interface rules that a creature is how a note starts and ends (rulings ▸ Thirty-sixth round 29: "Froggy plucks, Bun holds, Mimi wavers"), the hat is the waveform and the trick a behavior, so a child changes one thing and hears one thing change. But no creature of the fifteen has a sound: 05's program copies an Inst "from its own cast", and no cast exists. S12's timbres were placeholders.

      What: for each of the fifteen creatures (project/2026-11-10-music-app-interface.md ▸ Flair, the tricks and the band, 5: six pulse, five wave, four noise), an Inst within its family (05 ▸ The kernel: envelope level, direction and pace, length, wobble, octave) that fits its character and is audibly different from the others in its family, written as the app's cast table in 05 and ruled by Ben. Audition them as sound, not as numbers: gbcli renders audio (`--wav`, `--piano`), so build a small ROM or interpreter-made write list per creature playing a short phrase, and give Ben the files to listen to.

      Already decided: the family split by size (small ones lead; big ones bass and drums) is the integrator's proposal, not yet ruled; the hat (waveform) and trick are separate from the creature and stay so.

      Open questions (Ben's): each creature's character in sound; whether the family split stands; whether Little Miss Amelia joins on drums.

      Seams: project/design/05-kernel-sequencer.md (the Inst record and the program), the interface doc.
    criteria:
      - 05 holds the cast table, one Inst a creature for all fifteen, and Ben has ruled it after listening to rendered audio of each
  - title: Draw the music app's creatures, their hats and accessories
    ref: art
    labels: [decision]
    desc: |
      Why: the app's creatures are Ben's daughter's stuffed animals (rulings ▸ Thirty-sixth round 33, Forty-second round 6 to 9); the S12 and S14 prototypes drew placeholders (Bun, Froggy, Moss, Tusk). Edition 1's app needs the real fifteen.

      What: for each creature a 32 × 32 sprite in four shades with a margin (rulings ▸ Thirty-sixth round 20), in its three poses (rest, sing, the half-open changing-notes mouth), each of its family's hats drawn for it and the accessories as parts (04 §7 ▸ Sprite parts), plus a 16 × 16 chooser picture; as the PNGs the program names. The interface doc describes each from Ben's photos, which live only in local/creature-photos/ and are never committed (no photo yet of Snowy or Sunny).

      Open questions (Ben's): who draws them (Ben, an agent from the descriptions, or an agent drafting for Ben to correct); how the creatures known by color read in four grays (the backlog's color item); the tile budget for fifteen creatures' parts against 05's census.

      Seams: spikes/s12/art and convert.py (the placeholder format), the interface doc, examples/.
    criteria:
      - every creature in the roster has its poses, hats, accessories and chooser picture as PNGs in examples/, approved by Ben
  - title: "ldh-interp: the sound service, voices and the trace's sound writes"
    ref: snd
    desc: |
      Why: the music app (rulings ▸ Eighty-fourth round: one of edition 1's example programs) plays all four voices through std.sound and std.sequencer, and the oracle can only compare its sound if the interpreter's trace says which register writes each tick makes. Today `ldh run` stops at the app's first scene setting.

      What: the interpreter runs a scene's `voices` setting and the std.sound calls of design part 04 §7a, including its stop when a scene calls std.sound on a voice it does not own; std.sound and std.sequencer run as the LoadHigh they are (ldh-std embeds them). Each tick that publishes gains the trace field `sound: [[addr, value], …]`, made by a Rust model of the sound step from the tick's marks and image (05-kernel-sequencer.md ▸ Timing and the oracle, "What is compared" 2). Add the field to 06 ▸ Trace format and to ldh-ir's trace.

      Already decided: 04 §7a is normative for voices and ownership; a sound call takes effect at the next frame the tick publishes; ticks do not run inside a cut; the interpreter has no timing model (04 §11). The write order within a tick follows the sound step's model, which this leaf writes down in 05 if 05 does not already fix it.

      Seams: crates/ldh-interp (assets.rs and model.rs refuse scene settings other than map and hud today), crates/ldh-ir (trace), ldh-target if the sound step's register model belongs beside the other machine facts.

      Out of scope: seamless scene changes and parts (leaf seam); the backend; the oracle's comparison (leaf sndor).

      Risks: the sound step's exact write list is a ROM fact the backend must reproduce; if 05 leaves it underdetermined, file the question rather than invent it.
    criteria:
      - a test runs a program that strikes, tunes and stops each voice and asserts the trace's sound writes tick by tick
      - a call on a voice the scene does not own stops the interpreter with 04 §7a's error, in a test
      - 06 ▸ Trace format names the sound field
  - title: "ldh-interp: seamless scene changes with fade, tile data under seamless, sprite parts and wear, saved variables"
    ref: seam
    blockedBy: [snd]
    desc: |
      Why: the music app changes screens with `goto … seamless fade 4` so the song never stops, dresses its creatures through sprite parts set by `wear`, and keeps its song in a `saved` variable. None of these run in the interpreter.

      What: `goto X seamless` and `fade N` (04 §7 ▸ Scene start, ▸ Tile data under seamless): ticks keep running, the new scene's tiles go through the write queue at the share 04 gives, and the scene's read-only `pending` stays true until they have landed. Sprite parts and `wear` (04 §7 ▸ Sprite parts). `saved` variables and the save record (03, 04). Each one traced as 06 says.

      Already decided: question 91 (seamless) and 04 §7's tile-data rule, ruled; question 92's parts design (05-kernel-sequencer.md Revision 5; rulings ▸ Thirty-seventh round).

      Seams: crates/ldh-interp; the write queue and budget built by leaf qNbiK8 (camera and drawing model), which must land first, since seamless tiles drain through that queue.

      Out of scope: the backend's streaming (leaf mback).

      Risks: S14 measured the stream at B = 170 with its own queue; if 04's share and S14 disagree, 04 wins and the difference is reported.
    criteria:
      - tests cover a seamless change with fade (ticks run throughout, pending clears when the tiles land), a wear that changes a part, and a saved variable surviving a scene change
  - title: Run the music app on the interpreter end to end, against the S12 prototype
    ref: mrun
    blockedBy: [seam, voice]
    desc: |
      Why: this is the music app's first playable form, and the evidence that the design's four scenes work before any backend exists.

      What: 05's program ported into examples/ with the cast of leaf voice (placeholder art from spikes/s12/art/ until leaf art lands), running under `ldh run` and `ldh test` through every scene and button with no Unsupported. Its band view is compared with spike S12's ROM (spikes/s12/s12-band-view.gb) by behavior: which steps the trace's sound writes start a note on in the first bars and at what pitch (the timbres differ by design, leaf voice), the step timing, and what Start, up, down, A and B do. Not byte for byte (rulings ▸ Eighty-fourth round 2).

      Already decided: the program starts from 05 as written; where running it shows the design wrong, fix 05 with a Revision.

      Seams: examples/, crates/ldh-interp, project/design/05-kernel-sequencer.md, gbcli's audio log for S12's side (`gbcli run --audio-log --json`).

      Open questions: how the comparison with S12 is written (a test that decodes notes from both sides, or a scripted check) is this leaf's call; what counts as the same note is S12's convention (pitch 0 is C4 on the pulses, C3 on the wave).
    criteria:
      - "`ldh test` passes on the app's test blocks and a key script walks all four screens with no Unsupported"
      - a test or script shows the band view's first bars play the same notes on the same steps as S12's ROM
  - title: "Backend for the music app: the sound step, seamless streaming, parts and saved data"
    ref: mback
    blockedBy: [mrun]
    desc: |
      Why: the music app must build to a ROM for edition 1. Its needs go beyond R7's two scenes, so they are a leaf of their own in stage 4, after R7.

      What: ldh-lower and ldh-gb lower the sound step in the VBlank handler (06 ▸ VBlank handler: after the published frame, before the driver), std.sound's image, `voices`, seamless streaming of tiles through the write queue (S14's ROM is the reference for the fade and stream timings), sprite parts and `wear`, and `saved` data in SRAM. No hUGEDriver is linked, since the app declares no song (05 ▸ No driver in a program that needs none).

      Already decided: 05 and 06 as revised; the backend's pattern table (spikes/patterns.md) for anything it covers.

      Seams: crates/ldh-lower, crates/ldh-gb; the stage 4 placeholder 5lqJZQ, which this leaf must not run ahead of.

      Open questions: detail this leaf when stage 4's R7 milestone lands; it is a placeholder for the music app's share until then.
    criteria:
      - the music app builds to a ROM that runs in gbcli through all four screens
  - title: "Oracle: compare the program's sound writes with gbcli's audio log"
    ref: sndor
    blockedBy: [snd, mback]
    desc: |
      Why: the oracle checks the ROM against the interpreter tick by tick, and for a program that plays sound that must include the sound (05 ▸ Timing and the oracle, "What is compared" 2).

      What: ldh-oracle reads `gbcli run --audio-log --json`, keeps the rows written by the sound step (filtered by writer pc, through the ROM's symbols), groups them by frame, and compares them in order with the trace's `sound` field, naming the first tick that differs. Samples are not compared.

      Seams: crates/ldh-oracle (the Pong half built by leaf 40M92g), gbcli's audio log.

      Out of scope: the music driver's own writes (hUGEDriver), which this program does not link.
    criteria:
      - the oracle agrees on the music app's sound writes over a key script, and a deliberately wrong write is caught at its tick, in tests
  - title: "The music app in examples/: its ROM, checked against the S12 and S14 prototypes"
    ref: mdone
    blockedBy: [mback, sndor, art]
    desc: |
      Why: the music app's criterion in edition 1 (rulings ▸ Eighty-fourth round; the edition-1 plan's goal).

      What: examples/ holds the music app with a README and a playable ROM. `ldh test --on both` passes, the oracle agrees, and the ROM is compared with the prototypes by behavior: the band view's screen against S12's (a screenshot per state, differences named), its notes' pitches and steps and its step timing against S12's audio log (names, art and timbres differ by design), and the seamless change and a change of flair against S14's measured timings (40 frames to Song Options and 25 back, flair in 1 to 3 frames, with the LoadHigh figures reported beside them).

      Already decided: not byte for byte (rulings ▸ Eighty-fourth round 2); differences are reported, and only those that break the design's behavior are bugs.
    criteria:
      - examples/ has the music app's README and ROM, `ldh test --on both` passes, and a dated report in project/ compares it with S12 and S14
```
