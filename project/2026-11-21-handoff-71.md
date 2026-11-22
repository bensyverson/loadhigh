# Handoff (2026-11-21, seventy-seventh session)

Ben opened with "let's continue", ran S19 to done (the S18 loop in compiled
LoadHigh, measured), fixed `AWPVOP`'s wall guard, closed S17b after he played
the rebuilt ROMs on his DMG and re-recorded them, and ran S20 (the SRAM arena)
to done. Started from handoff 70 at `10c5d31f`.

## Start here

1. **S17c (`WFultW`) is Ben's only queued listening.** He asked for the 4 kHz
   gate: "I would be curious to hear the gap if we switched to 4Khz… I would
   want to hear the pad and the tone." Render A/B pairs (tone and pad, 8 kHz
   and 4 kHz, same window and gain) into `local/fm/`, measure the buzz at 256
   and 128 Hz, and take his verdict. It now blocks the decision leaf
   (`6QsZ5d`). The leaf's description says how; the tone at 4 kHz should be
   512 Hz so the A/B compares the gate, not the sampling.
2. **S20 (`c4jS19`) is integrated and closed** (`b000f2a3`) — its answers
   below. **S21 (`130bMT`) is now available** and is the next spike: the
   vertical slice. Its premise is corrected to the measured 24,064 B arena.
3. **`AWPVOP`** — the wall-guard fix is committed (`aa003ba3`); the pre-release
   run that verifies it is `target/prerelease-s77.log`, recorded below. One
   more run on an idle machine closes the leaf.
4. After S21 (`130bMT`) and S17c's verdict, the **decision leaf (`6QsZ5d`)**
   has everything.

## For Ben, in plain terms

- **S19's answer: write the bake's inner loop in assembly.** Compiled LoadHigh
  costs 3.25–4.0× S18's hand-written routine on the same arithmetic (3.8–4.1×
  adjusted for the ADSR machine the probe omits), so a two-voice pad is 34×
  real time instead of 8.7× and a chord is 227 s instead of 58 s. Compiled
  LoadHigh still owns the task *around* the loop (slice schedule, envelope
  setup, buffer, trigger, mixing). Two codegen gaps are filed.
- **S17b is closed.** On your DMG the pad plays through the reload unbothered
  (the "crunch" is the 4-bit quantizer, SNR 16.3 dB), and a pure tone is gated
  256 times a second — the hole you saw once per four humps — which reads as a
  different oscillator. The numbers: pad **−31.8 dB** at 256 Hz against a
  **−67.6 dB** floor, tone **−25.3 dB** (SameBoy: −26.0 and −25.4).
- **There is no cheap way around the gate**, and that is a property of
  streaming, not of where the sample lives: option B (PC-baked sounds in ROM)
  streams and has it too. The only zero-gap route is writing wave RAM while the
  channel plays, at cycle-exact fetch timing, which S17 could not land on
  SameBoy and nobody has measured on hardware. A lower rate halves the gate's
  fraction and lowers it to 128 Hz — that is S17c's question.
- **S20's answer: SRAM works and costs little.** A reload from SRAM is
  1,012 T against ROM's 712 (42% more, still only 6% of the CPU), a bake
  survives a power cut, and a half-written one is thrown away on boot. The
  surprise for you is that the **volume drop you suggested makes a hard cut
  worse**, not better — the wave DAC's silence is a DC step that thumps — so
  the hard cut is the clean one; both are in `local/fm/s20-cut-*.wav`.
- **The sample budget is smaller than the plan said**: a save game costs a
  whole 8 KB bank, leaving 24,064 B instead of 32,256 B, so at 8.9 KB pads it
  is **three chords or a save game**, not both.

## Decisions and notes

- **The gate, in full** (S17b finding ▸ The timer tone's timbre): the static
  and timer modes play the **same bytes** (the tone is 4 cycles a block; every
  block identical). The timer mode shuts the DAC and retriggers once per block,
  so the tone is gated at the block's first cycle: 256 Hz, 3.906 ms, measured
  in the render (128 events in 0.5 s, exactly 128 samples apart at 32,768 Hz)
  and in Ben's take (192 samples at 49,152 Hz). The phase either side is
  continuous to 1.5°, so it is a hole, not a hard sync. Sidebands sit at every
  256 Hz at −25 to −30 dB; the static render has none.
- **The gate's position is not a lever**: sweeping `RunDelay` (0–144; higher
  values need `$`-prefixed hex) alternates −26.9/−24.9 dB with a 1,024 T
  period and leaves the 3rd harmonic at −23.5 dB — 2 dB at most, agreeing with
  S17's eight-delay sweep. Note for reuse: `gbcli --patch` refuses `A0` for a
  byte; use `$A0`.
- **S19 corrected its own premise**: the first step's "it builds" was a
  dead-code build (the task was never called, so never lowered). Once a scene
  drove it, the backend refused a `u16` index on a 1-D array and a pure `fn`
  that writes state. Both are worked around in the probe; the index refusal and
  the unfolded `*2`/`>>8` are filed in `backlog.md`.
- **The second DMG take** (`261012_0013/0014/0015`, `dmg_analyze.py --take
  second`): the pad's peak moved from 331 Hz (the old broken stream) to C4's
  ~261.6 Hz, and the tone now matches SameBoy to 0.1 dB. `--take first`
  reproduces the first take exactly; the script gained per-case windows because
  the takes start at different moments.

## S20

**Integrated and closed** (`b000f2a3`); finding
`project/2026-11-21-spike-s20-sram-arena.md`, code in `spikes/s20/` for S21.
Ben asked for one agent at a time; this was the one, in `.claude/worktrees/s20`.
The integrator re-ran `python3 -B -I spikes/s20/run.py` and every figure
reproduced.

- **The risk is refuted:** a reload from SRAM costs **1,012 T** against ROM's
  **712 T** (6.18% of the CPU at 8,192 Hz), and re-enabling the RAM per reload
  adds **44 T** (4.3% of the reload). The +300 T is the SRAM address state, not
  the enable.
- **The DAC-off window is the sound:** only the 16-byte copy belongs inside it.
  The first body had the bank work inside (849 T, −20.2 dB on the pad); moving
  it out gave 348 T and −25.7 dB at the same CPU cost. A rule for the kernel.
- **The NR32 drop makes a hard cut worse** (step 0.077 → 0.175): the wave DAC's
  code 0 is a DC step the high-pass turns into a thump. The hard cut is the
  clean one; clips at `local/fm/s20-cut-hard.wav` and `s20-cut-fade.wav`.
- **Capacity, for the decision leaf:** a save bank costs 8,192 B. The arena is
  **24,064 B** with one, 32,256 B without; at 8,912-B pads that means **three
  chords or a save game**, plus shorts. S21's and the plan's "about 30 KB"
  premise is corrected in place.
- **A new gotcha:** `gbcli run --from boot` after a power-cycle starts with a
  **blank cart**; resume from a checkpoint at `Start` instead. Session `--patch`
  bytes also persist into a later power-cycle.

## Housekeeping

- **Commits** on `features/music-art`: `aa003ba3` (AWPVOP), `c359eb2` (S19),
  `5cff93d1` (S17b's second take and close), `df2434ba` (the gate's period),
  `6af22ca8` (the delay sweep), `b000f2a3` (S20), plus the premise/handoff
  updates after it. Check `git log @{u}..` before pushing.
- **Pre-release suite**: **passed, exit 0** (`target/prerelease-s77.log`, not
  committed). `LDH_GBCLI=/Users/ben/git/gbcli/target-p9/debug/gbcli
  scripts/pre-release.sh`, 32 `test result: ok` groups and no failure: ldh 9
  pre-release tests in 307.8 s (the music app and the scroller, which were
  `AWPVOP`'s wall-guard failures, among them), ldh-oracle 89 in 250.5 s (the
  halt-window and rv144 sweeps among them), the rest quick. That is the first
  run since the fix; `AWPVOP` wants a second, on an idle machine, before it
  closes.
- **Warm gate**: green at every commit above.
- **gbcli**: protocol 9 at `/Users/ben/git/gbcli/target-p9/debug/gbcli`.
- **Gitignored**: `local/fm/s17-answer-*.wav` and `s17-delay-*.wav` (the gate
  renders), `local/fm/s17b-dmg2-*.wav` (the second take's listenable copies),
  `local/fm/s20-cut-*.wav` (S20's cut clips for Ben), `local/s17/dmg/` (both
  takes' recordings and the three ROMs), `local/s20/` (S20's report and WAVs).
- **Unreviewed:** this session landed `aa003ba3..95cc2dc9` (nine commits), none
  reviewed, and they are the newest of a large unreviewed set (the baseline is
  2026-11-09, so edition 1 is the bulk). Review.md ▸ Handoff asks for the range
  to be named — that is it. **S21 builds on three unreviewed spikes** (`s17`'s
  ROM, `s18`'s asm, `s20`'s code), so a review of `spikes/s17`, `s18` and `s20`
  against their findings is due before S21 trusts them.
- **Push:** none this session; `git log @{u}..` is **19 commits** — this
  session's nine plus ten from earlier — all on `features/music-art`.
