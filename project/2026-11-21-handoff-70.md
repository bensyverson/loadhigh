# Handoff (2026-11-21, seventy-sixth session)

Ben opened with "let's continue". This session ran S18 (the FM block in RGBDS,
measured), read in his DMG recordings for S17b, and fixed a bug in the S17 ROM
that his ear found. It ran from `60913b0e`; handoff 69 landed as `d13445e2`
during it.

## Start here

1. **S17b (`16uS5G`) needs one more hardware take.** Ben's first recordings are
   in and analyzed; his ear then found that the *loop* was broken (see below),
   so the ROMs in `local/s17/dmg/` were rebuilt from the fixed source and the
   wobble itself is still unjudged. Ask him to re-record the three takes, then
   run `python3 -B -I spikes/s17/dmg_analyze.py` again and fill the listening
   paragraph of [2026-11-21-spike-s17b-dmg.md](2026-11-21-spike-s17b-dmg.md);
   that is the leaf's last criterion. Meanwhile he can hear the fix in
   `local/fm/s17b-fix-pad-ab.wav` (broken pad 3 s, fixed pad 3 s, twice).
2. **S19 (`7BudL5`) is started, not done**: `spikes/s19/probe.py` writes
   `bake.ldh`, the S18 loop's shape in LoadHigh, and it **checks silently and
   builds** (`ldh build spikes/s19`), so the leaf's risk — that edition 1
   refuses the loop — is retired. What is left is to drive the task from a
   scene, measure the loop with `ldh measure` (or gbcli over it), compare with
   S18's 1,138 M-cycles a sample (the pad, Ctrl 8; 8.7× real time), and file
   the gaps it met in `backlog.md` (`while` needs a `max`; no pointers; state
   by name). S18's finding is
   [2026-11-21-spike-s18-fm-block.md](2026-11-21-spike-s18-fm-block.md); the
   ROM it compares against stays in `spikes/s18/`.
3. **`AWPVOP`** (filed this session, under `lOMskt`): the pre-release suite's
   five ROM tests trip gbcli's 60 s wall guard on host time, on two runs, with
   the failing test's name moving between runs. Not a divergence; the gate
   cannot go green until it is fixed.

## For Ben, in plain terms

- **S18's answer: the PC model is the ROM.** The cartridge renders the pad and
  the lead byte for byte as `scripts/fm_instruments.py` does. It costs about
  four times what the plan guessed: a two-voice pad renders at 8.7× real time,
  so a three-note chord at stretch 0.4 is ~54 s of CPU and the app's three
  chords about 2.7 minutes. On-device baking is a progress bar of *minutes*.
- **S17b's answer so far:** the reload's 256 Hz wobble is real on the DMG
  (−23.1 dB on the tone, −31.5 on the pad, against a −63.7 dB floor), so
  SameBoy's verdict held. The "cuts out with fluff" you heard was my ROM's loop
  bug, not the chip: the loop bounds compared two numbers in different units,
  so nothing ever looped and the stream played ROM code instead. Fixed; with
  the fix the dropout is gone (−211 dB at 2 Hz) and the pad loops its slice.
- **The decision leaf (`6QsZ5d`)** now has S18's cost and S17b's measured
  wobble, but not your ear's verdict on a clean looped pad. That is the one
  thing left before it can be ruled.

## Decisions and notes

- **The loop-bounds bug** (spike S17's `SelectSample`): the header's byte counts
  were compared with absolute ROM addresses. The correction is at the top of
  [spike-s17-wavestream.md](2026-11-21-spike-s17-wavestream.md), and its
  "pad's loop seam" section is marked as measured on a stream that never
  looped. Everything about the reload itself (cycles, pitch, the 256 Hz
  figures) stands.
- **S17's pad figures** were taken inside the first pass (the pad's own
  samples), so they survive the bug; its tone window ran past the end of the
  tone file, which is why the corrected tone reads −26.9 dB against −25.4.
- **The cost model is measured now**: `COST` in `scripts/fm_instruments.py` is
  `{voice 1661, env 2570, tail 593}` T-cycles, fitted to six measurements at
  1 and 2 voices and Ctrl 1/8/16 (within 1.5%), and a test pins the pad and the
  lead at Ctrl 8.
- **Naming**: the DMG listenable copies are `local/fm/s17b-dmg-*.wav` and the
  fixed-ROM ones `s17b-fix-*.wav`; the emulator's S17 renders are `s17-*.wav`.
  Two names differing only by a `b` cost a round trip.
- **S18 is a spike and counts as unreviewed** once S21 builds on it (review.md
  ▸ When). No review was asked for it, nor for `dmg_analyze.py`.

## Housekeeping

- **Commits:** `7ddb32e4` (S18, S17b's analysis and corrections, the wall-guard
  leaf), `a27a5f34` (a stale table file), on branch `features/music-art`.
- **Pre-release suite:** `LDH_GBCLI=/Users/ben/git/gbcli/target-p9/debug/gbcli
  scripts/pre-release.sh` (logs `target/prerelease-s75.log` and
  `-rerun.log`, not committed): **five wall_guard failures on both runs**,
  everything else green (ldh 7 passed, ldh-oracle 106 passed). Filed as
  `AWPVOP`. The warm gate is green.
- **Warm suite timing:** the commit at 20:5x ran the hook with the suite warm;
  measure again before trusting a number.
- **Gitignored:** `local/s17/` (the report, every WAV, and the rebuilt DMG
  ROMs), `local/fm/s17b-*.wav` and `s17b-fix-*.wav` (the listenable set),
  `local/s18/report.txt`.
- **gbcli:** `/Users/ben/git/gbcli/target-p9/debug/gbcli` is protocol 9 at
  b5a231c and is what every run above used. The sibling's `target/debug` was
  last rebuilt at 19:24; check it before a gate run.
