# Spike S19: the S18 render loop in compiled LoadHigh

The workstation of the leaf: `probe.py` writes `bake.ldh`, the S18 FM bake
loop in LoadHigh, and `measure.sh` measures it with gbcli. What it
establishes:

- **The language says it and the loop runs.** A 256-entry `i8` sine, a
  1,276-entry quarter-square table (as `u16[5][256]`; a 1-D `u16` index is a
  backend refusal, see the finding), a 2,700-byte `var` buffer, 16-bit phase
  arithmetic with `i16` products, two ADSR ramps a voice, a quantizer and the
  two-levels-a-byte pack. `scene Render { loop { await bake() } }` drives a
  64-sample slice between waits; `ldh check` is silent and `ldh build` writes
  `build/s19.gb`.
- **It costs about 4× the hand-written routine.** 3.25× to 3.99× S18's
  M-cycles a sample across 1 or 2 voices at Ctrl 1, 8 and 16 (3.8× to 4.1×
  adjusted for the ADSR phase machine the probe omits); a two-voice pad
  at Ctrl 8 is 4,454 M a sample (34.0× real time) against S18's 1,138 (8.7×).
  The span is `S0_B5..S0_B5`, 32 samples; `ldh measure` on a 16-sample slice
  agrees to 0.7%. The table, the decomposition and the commands are in
  [the finding](../../project/2026-11-21-spike-s19-compiled-loop.md).
- **The inner loop should be `asm` with a `model`.** The finding argues it
  from the measured ratio; compiled LoadHigh is what the task around the
  loop wants.

`probe.py` is the single source; `S19_SLICE=16 python3 -B -I probe.py`
regenerates the small-slice build for the `ldh measure` cross-check, and a
plain run restores the committed 64-sample slice.
