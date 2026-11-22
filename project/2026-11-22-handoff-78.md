# Handoff (2026-11-22, seventy-eighth session)

Ben opened with "let's continue" and then asked for the 4 kHz question first,
before S21, "so we're not duplicating effort". So S17c ran first, he heard it,
ruled for 8 kHz, and S21 started on that rate. Started from handoff 71 at
`ca4a2b8c`.

## Start here

1. **S17d (`MsoaQh`) comes first: measure the DMG's wave RAM write window.** Ben's
   order (2026-11-22: "let's schedule it before, then pause"), and it is one
   recording session. A probe ROM built from S17c's static tone (no reloads, so the
   only artifact is the write), four builds with the write's delay at 0, 256, 512
   and 768 T, and a marker control that bakes the write's effect into the table so
   "no landing" can be told from "inaudible". If the window is a byte period the
   gate can be removed outright; if it is one APU cycle (what SameBoy models) the
   route is closed for the app. The leaf's description carries the full design.
2. **S21 (`130bMT`) is the next spike after it.** Its ROM builds clean and boots
   to `IdleLoop` (`wStatus $52`, arena count 0); **nothing else is exercised**. The
   leaf's note of 2026-11-22 has the design calls and the next four steps in order;
   read it with `job show 130bMT` before touching the ROM.
3. **S17c (`WFultW`) is closed** (`51b941c6`): the finding is
   `project/2026-11-22-spike-s17c-4khz-gate.md`. The rate is 8 kHz; the decision
   leaf (`6QsZ5d`) has the note it needs.
4. After S17d and S21, the **decision leaf (`6QsZ5d`)** has S17b, S18, S19, S20 and
   S21 to read, plus S17d's answer on whether the gate can go.

## For Ben, in plain terms

- **4 kHz is closed, and your ear was the deciding instrument.** Your take: the
  4 kHz pad is crunchier, its tone is no better, so the hitch is not solved by
  the rate. The measurement says the same thing: the gate's rate halves
  (256 Hz → 128 Hz) but its strength does not (the gate's first sidebands sit
  −26.6 dB below the tone at 8 kHz and −25.4 dB at 4 kHz, and by the third
  sideband they cross). The "about 6 dB quieter" in the leaf was reasoning about
  the size of the DAC-off hole, which does halve (2.12% → 1.06% of a block) — and
  it is not what the ear hears. 4 kHz's only remaining gain is capacity: a pad is
  4,464 B instead of 8,912, so five chord pads fit in the 24,064-B arena instead
  of two. Not worth the crunch.
- **The one way to remove the hitch rather than quieten it** is to rewrite each
  wave byte just after the channel fetches it, so the pass in flight plays the
  old block and the next pass the new one, with no DAC-off at all. It cannot be
  measured in the emulator (S17 landed no write in 8,192 tries), so it is in
  `project/backlog.md` with a one-DMG-session un-park trigger. If you ever want
  it, it is one recording, and S17c's ROM is the base.
- **S21 is the vertical slice in progress**: the bake in slices behind the
  progress bar, the SRAM cache surviving a power cut, the chord shifted through
  a pulse melody, the dot row. Its answers (frames a chord takes at zero lag)
  are what the go/no-go decision needs.

## Decisions and notes

- **S17c's design.** A sibling folder (`spikes/s17c/`) rather than editing
  `spikes/s17/`, so the ROM Ben's DMG takes were recorded from stays the same
  file. S17's streamer plus `RunPitch 4` (4,096 Hz: x = $600, a 32,768 T block on
  TAC $07/TMA 128) and `RunSample 2/3` (the 512 Hz tone and the pad at 4,096 Hz,
  envelopes halved so the times match). The 8 kHz files are byte-identical to
  S17's and `make_data.py` asserts it.
- **A measurement reversal, recorded not explained.** `wav_probe.buzz_db` reads
  *higher* at 4 kHz (−26.8 → −21.8 dB for the tone, −28.0 → −19.9 for the pad),
  reproducibly (0.1 dB over 41 windows and two runs), against the sidebands. Its
  grid moves with the rate, so it is not comparable across rates; the per-block
  mean level is identical to five decimals and the waveform's zero crossings sit
  at fixed offsets in every block, so neither a level sag nor drift explains it.
  The finding says "not established" rather than inventing a cause.
- **S17d runs before S21** (Ben, 2026-11-22), because a clean stream would replace
  S21's playback path: the slice bake, the cache and the UI are unaffected, but the
  streamer and its gate figures are. The emulator cannot answer the window
  question, and that is a fact about the emulator, not about the DMG: S17's finding
  records that SameBoy sets "the wave form was just read" *after* an instruction's
  tick while a CPU write happens *inside* the instruction, so no write can ever
  land there, and it states method (c) is not disproved on hardware. An earlier
  backlog entry of mine (same day, since removed) claimed the write window was a
  whole byte period; that was reasoning, not evidence, and S16's reading of
  `apu.c` puts the model's window at one APU cycle.
- **S21's design calls**, settled before code and written into the leaf's note:
  bake the chord (not a bare note) so the held-slice criteria have a chord; Ctrl 1
  with two passes so the bake's bytes compare to `chord.bin` exactly (pass 1 finds
  the peak, pass 2 packs); a "chord change" is a new note of the same chord at
  another pitch; 16 steps × 132 frames, one slice a note; the boot validation is
  one ~9-frame block, so the lag runs start from a checkpoint (the bake and the
  playback, not the boot).
- **The gate's figure is 348 T at both rates**, read from the `--audio-log`'s
  NR30 writes: 16,384 T and 32,768 T block periods exactly.

## Housekeeping

- **Commits** on `features/music-art`: `51b941c6` (S17c) and `98c22fa6` (S21's
  skeleton), both through the hook, warm suite green.
- **Warm gate**: green at both commits.
- **gbcli**: protocol 9 at `/Users/ben/git/gbcli/target-p9/debug/gbcli`.
- **Gitignored**: `local/s17c/` (the report and the per-case WAVs), the four
  clips in `local/fm/s17c-*.wav`, `local/s21/` (S21's build and reports when it
  has them).
- **Unreviewed:** `51b941c6..98c22fa6` this session, still on top of the large
  unreviewed set named in handoff 71 (the baseline is 2026-11-09). S21 builds on
  `s17`, `s18` and `s20`; those three still owe a review against their findings.
- **Push:** none this session; `git log @{u}..` is **22 commits**, all on
  `features/music-art`.
