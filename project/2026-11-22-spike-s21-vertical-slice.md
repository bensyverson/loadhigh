# S21: the vertical slice (in progress)

Leaf `130bMT`. Built from S17f (the halt-paced stream), S18 (the render), S20 (the arena).
This note grows as each piece lands; each figure has the command that reproduces it.

## The bake is bit-identical to the PC model

S21's first run found four faults in the skeleton, none a design problem (commit "Fixes four
bugs in S21's bake"): the bake loop enabled the timer interrupt but waits on VBlank's refill; the
envelope step was skipped one sample in 256 (a 16-bit compare done byte by byte); the sine table
was not page-aligned though the render builds its address as `HIGH(SineTable)` plus a low byte;
and the pack step tested a flag its callees had overwritten and never cleared its pending nibble.
Each was found by comparing the device's state with the model at a chosen sample (peak 229 once
the render was right, matching `CHORD_PEAK`).

[V: `gbcli run spikes/s21/build/s21.gb --session S --from boot --patch RunMode=$01 --patch
RunShare=$02 --until "[wBakeDone]" --frames 60000`, then `gbcli sav` and a byte compare of
SRAM $2000.. against `spikes/s21/include/chord.bin`] **0 of 8,912 bytes differ** (the LDP1
header and the packed levels). The bake finishes at frame 17,797.

## The frame budget and the cost

[V: `gbcli run ... --to BakeLoop`, then `gbcli run --session S --frames 600 --frame-budget` with
RunShare 1, 2, 3] a frame is 70,224 T. Active T a frame, mean: **26,171 at 1 sample a frame,
52,045 at 2 (74%, max 52,816; lag 0), 64,981 at 3 (lag on 299 of 599 frames)**. So a sample costs
about 25.9 K T (S18: 2,231 M-cycles a pad note at Ctrl 1, three notes, plus the sum and the pack),
two samples a frame is the most that keeps lag at zero, and it leaves 17.4 K T a frame (25%) for
the UI and the VBlank handler.

The two-pass Ctrl 1 bake is 35,584 chord samples, about 920 M T of CPU: **17,797 frames, 4.9
minutes at two samples a frame**, against S18's single-pass Ctrl 8 estimate of 58 s for the same
chord (3.8 times more; the price of byte-identity with the PC model, which needs Ctrl 1, and of
finding the peak on the device). The decision leaf has the choice between this, a Ctrl 8 bake
that is close to but not byte-identical with the model, and a PC-baked ROM library.

## The progress bar

It filled twice as fast as the bake: the cell subtract used `sbc a, 0` where it needed the high
byte of `BAR_STEP` (2,224 samples a cell, both passes). Fixed, and the last sample's cell is
filled at the publish. [V: `gbcli read "[wBar]"` every 2,000 frames of the same run: 1, 3, 5, 7,
9 (pass 2 starts), 10, 12, 14, then 16 at `wBakeDone`, frame 17,797.]

## Next

The playback: S21's skeleton plays through the gated timer-ISR stream; S17e makes the halt-paced
stream the path to cost. Next is the pattern played through the halt-paced stream from SRAM, with
the slices carrying the melody, the dot and a polled VBlank.
