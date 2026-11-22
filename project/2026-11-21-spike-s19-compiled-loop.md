# Spike S19: the S18 render loop in compiled LoadHigh

2026-11-21. S18 ran the same FM render loop as hand-written RGBDS and measured
it (`spikes/s18`, [its finding](2026-11-21-spike-s18-fm-block.md)): a
two-voice pad costs 1,138 M-cycles a sample at Ctrl 8, 8.7× real time. This
spike writes that loop in LoadHigh, compiles it, and measures it: **compiled
LoadHigh costs about 3.5 to 4 times the hand-written routine**, 3.25× to
3.99× across voice counts and Ctrl. The plan's guess (2 to 3×) was low. The inner loop
should be `asm` with a `model`; the language can say the loop, and does, but
not cheaply.

## What was built

`spikes/s19/probe.py` writes `spikes/s19/bake.ldh`: S18's loop shape in
LoadHigh, driven by a scene so it runs on the built ROM.

- The model's tables: a 256-entry `i8` sine; a 1,276-entry quarter-square
  table, `T[x] = x²/4` for `x` in −638..637, as five 256-row arrays (the 2-D
  form is a language workaround; below).
- Two voices of state: a 16-bit carrier and modulator phase, their steps, the
  modulator's index, `idx2 = ((index·level)>>8)·2`, `amp = level²>>8`, and two
  envelope ramps a voice (level, remainder, step, remainder step, phase
  length), as S18's `STEP_AMP`/`STEP_IDX`.
- Per sample a voice: `m = Sine[hi(mp)]`; the carrier phase `cp + m·idx2`,
  modulo 65,536; `c = Sine[hi(p)]`; the sample `c·amp >> 8`; every product is
  the quarter-square table (`a·b = T[a+b] − T[a−b]`), exactly S18's
  `VOICE_SAMPLE`.
- The two-voice average, the quantizer `(v+136)>>4` clamped to 15, and the
  pack of two 4-bit levels a byte (S18's `RenderSample`).
- `task bake()` renders a slice of 64 samples, then `wait 1`; `scene Render`
  is `loop { await bake() }`, and `start Render`.
- `voices` and `ctrl` are top-level `var`s (1/2, and 1/8/16) so one ROM is
  measured at each combination by `gbcli poke`, mirroring S18's RunCase and
  RunCtrl.

What it does **not** do, against S18: no ADSR phase machine (attack, decay,
sustain, release), no `LEFT_SUB` phase countdown, no hold/release schedule,
no 16-bit division to set a phase's step, no case record, and the cursor is
one byte so it wraps over the first 256 bytes of the 2,700-byte buffer. The
envelope it does has the ramp and both derived values every Ctrl samples,
which is the per-step work; the phase machine is extra work S18 pays and this
does not (quantified below). Its ramp's step and remainder are the ones for
**Ctrl 8** (`ramp` in `probe.py`): S18 computes them once a phase from
`ctrl`, and the probe does not, so at Ctrl 1 and 16 the level moves at Ctrl
8's rate. The instruction count, which is what is measured, is the same.

## How it was measured

The primary figure is gbcli's span measure through the loop body, as S18 did,
so the ratio is not diluted by tick overhead. The label is **`S0_B5`**, the
top of the per-sample `while` in the emitted `Render.main` block (bank 1);
`cargo run -q -p ldh --example emit_asm -- spikes/s19 all` prints the
assembly and the label. One span is one sample; 32 iterations stay inside the
64-sample slice, so no span crosses the `wait`.

```
python3 -B -I spikes/s19/probe.py
LDH_GBCLI=/Users/ben/git/gbcli/target-p9/debug/gbcli \
  cargo run -q -p ldh -- build spikes/s19
LDH_GBCLI=/Users/ben/git/gbcli/target-p9/debug/gbcli sh spikes/s19/measure.sh
```

`measure.sh` warms the ROM 12 frames, pokes `wVar_voices` and `wVar_ctrl`,
and runs `gbcli measure S0_B5..S0_B5 --iterations 32`. Raw output:

```
voices 1 ctrl 1:  t min=15740 max=16092 mean=15793.9
voices 1 ctrl 8:  t min=8492  max=15840 mean=9420.5
voices 1 ctrl 16: t min=8492  max=15740 mean=8967.5
voices 2 ctrl 1:  t min=30428 max=31232 mean=30525.8
voices 2 ctrl 8:  t min=15972 max=30428 mean=17814.0
voices 2 ctrl 16: t min=15972 max=30528 mean=16907.4
```

T-cycles a sample; an M-cycle is four T-cycles. The mean over 32 samples
averages the envelope steps in (32 at Ctrl 1, 4 at Ctrl 8, 2 at Ctrl 16),
as S18's 32-iteration mean did.

## The measured table, against S18

M-cycles a sample (T ÷ 4), and the ratio to S18's hand-written figure for the
same voice count and Ctrl (S18's lead for one voice, its pad for two):

| | Ctrl 1 | Ctrl 8 | Ctrl 16 |
|---|---|---|---|
| compiled, 1 voice | 3,949 | 2,355 | 2,242 |
| S18 lead, 1 voice | 1,214 | 644 | 604 |
| **ratio** | **3.25×** | **3.66×** | **3.71×** |
| compiled, 2 voices | 7,631 | 4,454 | 4,227 |
| S18 pad, 2 voices | 2,231 | 1,138 | 1,059 |
| **ratio** | **3.42×** | **3.91×** | **3.99×** |

At 8 kHz a sample is 131 M-cycles of CPU, so the compiled pad is **34.0× real
time** at Ctrl 8 (S18: 8.7×) and the compiled lead 18.0× (S18: 4.9×). A
looped three-note chord at Ctrl 8 (53,376 samples, the plan's `looped_chord`)
is **227 s** compiled against S18's 58 s; the app's three chords at Ctrl 16
(160,128 samples) are **10.8 min** against 2.7 min.

### Cross-check with `ldh measure`

`ldh measure` counts the work between two tick boundaries, and a tick ends
only when the main loop returns to the tick dispatcher. A 64-sample slice is
~16 frames of CPU, so with the committed slice `ldh measure` refuses tick 0:

```
$ LDH_GBCLI=… cargo run -q -p ldh -- measure spikes/s19 --logic-ticks 40
ldh: budget_exhausted: tick 0 of spikes/s19 did not end within 10 frames on the ROM
```

That is the finding, not a harness fault: a bake that yields every 64 samples
holds the CPU for ~16 frames. Regenerated with `S19_SLICE=16` (a 16-sample
slice), the same command gives:

```
scene Render: worst tick 7, 71,745 M-cycles (408.7%), of 40 ticks; 40 over the frame
```

71,745 ÷ 16 = **4,484 M a sample**, against the span's 4,454: **+0.7%**, the
tick's VBlank and dispatcher overhead. The two tools agree. The committed
`bake.ldh` is the 64-sample slice.

## Where the cycles go

The min and the Ctrl-1 mean separate the per-sample work from the envelope
step (one voice): a sample without an envelope step is **8,492 T
(2,123 M)**; with one, **15,794 T (3,949 M)**; so the step is **7,302 T
(1,826 M)**. Two voices: 15,972 T (3,993 M) and a step of 14,554 T (3,639 M).
Against S18's split (`VOICE_SAMPLE` 1,661 T + tail 593 T = 2,254 T a sample,
`STEP_AMP`+`STEP_IDX` 2,570 T a voice a step):

| one voice | compiled | S18 | ratio |
|---|---|---|---|
| voice + quantize/pack/loop, a sample | 8,492 T | 2,254 T | 3.77× |
| envelope step (two ramps, two squares) | 7,302 T | 2,570 T | 2.84× |

The per-sample voice work is the larger share of the gap. Reading the emitted
assembly, the costs are, in order:

- **Every value lives in WRAM.** An `a + b` is two `ld a,[nn]`, a register op
  and `ld [nn],a` (~52 T), where S18 keeps the operands in registers. This is
  the floor of the whole 4×: the backend has no register allocator for loop
  values (already in `backlog.md` ▸ 2026-11-19, a general register allocator).
- **`>> 8` is eight shift steps.** `mp >> 8`, `p >> 8` and the products'
  `>> 8` each emit eight `sra`/`rr` pairs (~128 T); S18 reads the phase's high
  byte at a fixed address. Three or four a voice a sample, so several hundred
  T [I: counted from the emitted rows, not measured alone].
- **Multiplication by two.** `idx2 = (…) * 2` was `call MulU16` (1,150 T a
  step a voice); written `<< 1` it is a shift, and the table above is the
  `<< 1` build (Ctrl 1, one voice: 16,954 T → 15,794 T). Both this and the
  `>> 8` are **filed**: 2026-11-21 ▸ A power-of-two multiply and a byte shift
  are not folded.
- **The quarter-square table's addressing.** S18 reaches `T[x]` with
  `add hl, hl; add hl, de`; the language has no pointer, so the 2-D
  `QUAD[q >> 8][q & 255]` computes a row and column per read.

The envelope step's 2.84× is a *floor* in the compiled side's favor: S18's
2,570 T includes the ADSR dispatch (three `cp`/`jp`), `LEFT_SUB` and the ramps'
phase reads — roughly 700 T a step by instruction count [I] — which the
LoadHigh envelope omits. On the ramp and the two squares both do, the
compiled step is about 3.9× S18's. Adjusted for that omission, the ratios
above rise: **3.8×** at Ctrl 1 one voice (S18's 4,856 T less ~700 T), 3.8× at
Ctrl 8 one voice and 4.1× at Ctrl 8 two voices (S18's pad less 2 × 700 T).
So the raw 3.25× at Ctrl 1 is the figure the omitted phase machine flatters
most; every adjusted figure is between 3.8× and 4.1×, and the adjusted
Ctrl 8 two-voice ratio, 4.1×, is the one the decision rests on.

## What LoadHigh could not express, and what it cost

The loop met each of these; each is filed in `backlog.md` or marked not a gap.

- **A `u16` index into a 1-D array is refused by the backend**: `buf[ptr]`
  and `SQUARE[(x + 638) as u16]` both stopped `ldh build` with "the backend
  does not lower an index wider than a byte yet". A chain into a 2-D array
  takes a `u16`, so the quarter-square table is `u16[5][256]` read
  `QUAD[q >> 8][q & 255]`, and the buffer cursor is a `u8`. **Filed**:
  2026-11-21 ▸ A computed one-byte index is the only index the backend takes
  on a 1-D array. The `u8` cursor is a real limit — it wraps over the first
  256 bytes — so this is the one refusal that would block a real bake, not
  just cost it cycles.
- **A `fn` cannot write state, and a `proc` call cannot sit inside an
  expression** (D-FN-IMPURE). `fn voice0` writing `cp0` was refused, and so
  was `s + voice1()` inside the two-voice sum ("a proc call must be a
  statement or a whole right-hand side"). Worked around with a `proc` and a
  temp. **Not a gap:** a `fn` is pure and a `proc`'s call is a statement, by
  design (03 ▸ Callables); the loop reads plainly with the temp.
- **Every `while` needs `max`.** The slice is `while n < 64 max 64`.
  **Not a gap:** it is the edition's per-tick bound, and here it states the
  slice's length for free.
- **No pointers; state is reached by name.** The 2,700-byte buffer is
  `buf[ptr]`; the two voices are written out twice rather than indexed by a
  runtime voice number. **Not a gap** (deliberate), but it is the cost in
  section "Where the cycles go": S18's `add hl, de` for a table base has no
  equal, and the 2-D index is its replacement.
- **The 2.5 KB table literal.** `SINE` (256 B) and `QUAD` (2,560 B, 4
  entries' padding past 1,276) occupy `$0150`–`$0C4F` in ROM0, 2,816 B, about
  17% of ROM0's 16 KB; the code starts at `$0C50`. It builds with room, and
  S18 pays the same tables. **Not filed:** a cost, not a refusal; file it when
  a program's tables crowd ROM0 (the stored-template case) or a banked build
  must page them.
- **The model's arithmetic is modular, and the checked operators stop the
  interpreter.** `cp + product` and the quarter-square's subtract wrap
  modulo 65,536, so the loop must write `+%`, `-%` and `as!`; a plain `+` or
  `as` makes the interpreter stop where the ROM wraps ("-32 does not fit
  u16", and `255 + 1 does not fit u8` at the buffer cursor). **Not a gap:**
  `+% -% *%` and `as!` are exactly for this (04 §6), and the ROM's wrap for a
  plain operator is by design, the check being the interpreter's. It is a
  sharp edge worth knowing: a modular kernel that forgets one `%` stops only
  on the interpreter, and only after the tick reaches it.

## The interpreter's limit

`ldh test spikes/s19` reports "0 tests: 0 pass" (the program has no `test`
blocks). `ldh run spikes/s19 --logic-ticks 20` runs all 20 ticks, **1,280
samples**, in about 3 s including the check and build; it agrees the slice
and the wrap work (cp0 12,160 after 128 samples = 128 × 2,143 mod 65,536,
`ptr` 64). A full bake is not test-sized: a 53,376-sample chord is ~834
slices and, at the ~500 samples/s the 20-tick run implies, about a minute of
interpreter time on this machine — too slow for the warm suite, and it does
not answer the cycle question anyway, which needs the ROM. So the ROM is what
was measured; a byte-for-byte model comparison at Ctrl 1, as S18 ran, is the
natural next check and is not in this leaf.

(The 20-tick run needed two wrapping fixes: `ptr += 1` stops at 255 and
`as u16` stops on a negative product; the module's numbers are "the ROM gives
0" in each case, which is how a modular kernel should read.)

## `asm` with a `model`, or compiled LoadHigh?

**`asm` with a `model`, for the per-sample inner loop.** The measurement is
unambiguous: compiled LoadHigh costs 3.3× to 4.0× S18's routine on the same
arithmetic, and the compiler-side levers visible in the emitted code (a
register allocator, byte-read shifts, a power-of-two multiply) are the ones
already parked in `backlog.md`, none of them scheduled. Even at the best
reading — S18's routine is written for clarity, and its finding says an
inlined version might be 1.5–2× cheaper — a compiled bake would be 2× the
asm's minutes, and the asm's minutes are already the decision leaf's problem:
a two-voice pad at 34× real time makes the app's three chords a ~11-minute
progress bar against 2.7. The hand-written routine is also the one that has
been proven byte-for-byte against the model, which is what a bake needs to be
right.

What compiled LoadHigh *can* do, and should: the task around the loop — the
slice schedule, the envelope phase setup (the 16-bit division S18 does once a
phase), the buffer and bounds, the trigger and the mixing. Those are a few
hundred cycles against tens of thousands a sample. The `asm` hatch the design
already allows (`05-runtime-kernels`, `06 ▸ asm`) is what the inner loop
wants, with `scripts/fm_instruments.py` as its `model` and S18's three cases
as its oracle.

## Reproduce

```
python3 -B -I spikes/s19/probe.py
LDH_GBCLI=/Users/ben/git/gbcli/target-p9/debug/gbcli \
  cargo run -q -p ldh -- build spikes/s19
LDH_GBCLI=/Users/ben/git/gbcli/target-p9/debug/gbcli sh spikes/s19/measure.sh
LDH_GBCLI=/Users/ben/git/gbcli/target-p9/debug/gbcli \
  cargo run -q -p ldh -- measure spikes/s19 --logic-ticks 40      # refuses
S19_SLICE=16 python3 -B -I spikes/s19/probe.py                     # for the cross-check
LDH_GBCLI=/Users/ben/git/gbcli/target-p9/debug/gbcli \
  cargo run -q -p ldh -- measure spikes/s19 --logic-ticks 40      # 71,745 M / 16
python3 -B -I spikes/s19/probe.py                                  # restore the 64-sample slice
cargo run -q -p ldh -- run spikes/s19 --logic-ticks 20
```

`gbcli` is protocol 9 at `/Users/ben/git/gbcli/target-p9/debug/gbcli`.
`gbcli poke` takes `$`-prefixed hex; decimal `10` is ten, not sixteen.
