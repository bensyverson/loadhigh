# Spike S17e: is a halt-paced, cycle-exact wave stream feasible?

Leaf `NfomeB`. **In progress 2026-11-22; step 1 is done on SameBoy and Ben's DMG.**
The question and the scheme are in the leaf (a timer-paced loop with HALT, a write
at the channel's fetch phase, the app's work in bounded slices). Code: `spikes/s17e/`.

## Step 1: which byte a write replaces, and whether the production rate lands

**A landed write replaces the byte the channel is fetching, not the byte addressed.**
The writer always addresses byte 0. At x = 1793 SameBoy lands one 4 T phase per byte
period (368, 1,388, 2,408 and 3,428 T after the trigger), on byte 0, 1, 2 and 3 in
turn [V: `python3 -B -I spikes/s17e/emu_map.py`]. The table 8E FE 82 02 gives each
byte a different spike height, so the buzz at the block rate says which byte:

| build (first write at) | SameBoy | Ben's DMG |
|---|---|---|
| byte0 (368 T) | −20.2 dB | −20.5 |
| byte1 (+1,020 T) | −35.6 | −35.1 |
| byte2 (+2,040 T) | −21.6 | −21.3 |
| byte3 (+3,060 T) | −24.6 | −23.9 |

[V: `python3 -B -I spikes/s17e/run.py` and `--take local/s17e/dmg`; plain floor −75 to −79 dB.]
Four different levels, each within 0.7 dB of the emulator's: the DMG's write follows
the channel too, and lands at the same phases, one a byte. So the next block's byte
can be written in place as the channel passes it.

**The production rate (x = 1792, 512 T a sample) lands nothing, on either.** SameBoy:
0 of 1,020 phases over four byte periods [V: `emu_map.py --x1792`]. DMG: a
sweep at x = 1792 (the phase slipping 4 T a block through all 256 phases, repeated
for about 20 s) reads the floor, −75 to −84 dB, after the boot chime (the first
5.5 s of that recording are the chime). A sample period that is a multiple of 4 T puts
every fetch on one 4 T residue the CPU cannot reach; a period of 2 mod 4 T (an odd
2048 − x) alternates residues, and half the fetches, one a byte, are reachable.

**So the stream's pitch register must make 2048 − x odd**: the sample rate is
4,194,304 / (2 * (2048 − x)), about 8,224 Hz at x = 1793, and pitch steps are every
other register value (about 7 cents each at 8 kHz, still finer than a semitone's
100). This is a constraint on the app, not only the streamer.

## Step 2: the halt-paced streamer in SameBoy works

`spikes/s17f/` (x = 1793; IME off; 16 unrolled slices a block). Each slice is `halt`
(woken by the timer's flag), 0 to 3 nops, `ld a,[hl+]`, `ldh [c],a` (the write: any
wave RAM address lands on the fetched byte), clear the flag, set TMA for the overflow
after next, then the app's work. The timer ticks every 16 T and the byte period is
1,020 T, so the period alternates 64, 64, 64, 63 ticks and the nops (3, 2, 1, 0) hold
the write at the same phase of its byte. DIV is written before TAC is enabled, so the
timer's phase does not depend on what the boot left.

- **It lands every byte.** One setting of 256 (RunDelay 15, RunPad 2) reads back 16 of
  16 bytes, rotated by one (the first write landed on byte 1: the stream is one byte
  late, which is inaudible) [V: `python3 -B -I spikes/s17f/calibrate.py`,
  `local/s17f/calibrate.txt`]. All four phases of the 4-slice pattern land.
- **The block is exactly 16,320 T**, min = max over repeats [V: `gbcli measure Slice0..Slice0`].
- **The gate is gone.** A 1,003.9 Hz sine streamed this way reads **−53.2 dB** at the
  block rate, the ideal gap-free waveform's own floor being −52.0; the gated timer
  stream of the tone reads −25.3 dB (S17b). Two controls fail loudly: a slice that
  overruns (work 57) reads −5 to −18 dB and a write 4 T off phase reads −35.8 dB
  [V: `python3 -B -I spikes/s17f/audio.py`]. (The chord pad's ideal waveform reads
  −24.7 dB at the block rate on its own, so S17b's "pad −31.8 dB" figure is partly the
  pad's content, not the gate; the tone's −25.3 dB stands, and the pad cannot show a
  gate by this measure.)
- **The cost.** The stream's own work is about 62 T a byte (6%): wake and nops 6 T on
  average, `ld a,[hl+]` 8, the write 8, clear the flag 16, set TMA 20, and the slice's
  `jr` back. The block's last slice carries the pointer wrap (88 T more), and is the
  tightest. **A slice has about 780 T for the app's work** with the current ROM: the
  stream reads −57.5 dB (clean) for 0 to 49 units of 16 T, −46.6 dB at 50 and
  −21 dB at 51, a sharp cliff where the block's last slice overruns the 1,008 T
  period [V: `gbcli run` with RunWork 0..51 and `wav_probe.buzz_db`, as `audio.py`].
  (A first measurement said 52 units; that ROM lacked the `RunAuto` test in the last
  slice, 36 T. The calibration's 16-of-16 readback cannot see the marginal case at 50.
  The test harness's own work-loop setup, 36 T, is inside the 780 T.) The limit is
  the last slice, so a cheaper wrap raises it.

## Step 3: Ben's DMG agrees with SameBoy

Four recordings of `spikes/s17f/dmg_roms.py`'s ROMs [V: `python3 -B -I spikes/s17f/auto.py
--take local/s17f/dmg/261012_0032-1-auto.wav`, and `wav_probe.buzz_db` at 257.0 Hz]:

- **The calibration take** (12 settings, 2 s each): **only step 6 (RunDelay 15, RunPad 2)
  is clean on the DMG, −52.7 and −52.8 dB in its two passes; the other eleven read −34.5
  dB**, as in SameBoy (−52.9 and −35.7). The setting SameBoy found is the DMG's.
- **The sine stream:** −52 to −54 dB over 17 s, the ideal's floor (−52.0). Ben: it sounds perfect.
- **The chord pad stream:** its level follows the pad's content (−20 to −47 dB), as the
  ideal does; Ben: it sounds perfect.
- **The sine with 800 T of work a slice: −47 dB on the DMG, −46.6 dB in SameBoy** with the
  same ROM: the cliff above, audible. I first reported this as a DMG-versus-SameBoy
  difference; it was not, the SameBoy figure I compared with was from an earlier ROM.

So nothing in S17d, S17e or S17f has differed between the emulator and the DMG.

## The click at 50 units is the wrap path, 16 times a second

Ben heard a click of about 10 Hz on the DMG's work-50 sine, and in his editor saw the
work-50 and plain recordings line up except for one cycle in a stretch. Subtracting the
two DMG recordings, aligned by correlation (0.9993), leaves events every 0.06 s, about
**16 Hz**; **SameBoy reproduces the same cadence** (work 0 against work 50, events every
0.06 to 0.07 s). The cause, measured: the block's last slice ends with the pointer wrap,
which compares the low byte of HL with the loop's end and runs a second compare only when
the low bytes match, once every 256 stream bytes, which is **every 16 blocks (16.06 Hz)**
[V: `gbcli measure BlockWrap..Slice0 --iterations 260`: min 108 T, max 172 T, mean 110.0]. The
path is 108 T normally, 136 T when the low bytes match (7 blocks in 8 of those 16-block
marks), and 172 T on the one block of 128 that wraps the pointer. At 50 units the 136 T
path overruns the period, so the write of the next block's first byte is late once every 16
blocks; at 49 every path fits; at 51 every block overruns.

So **the limit is set by the slowest path of the slowest slice, not the typical one**, and a
test that runs a few blocks can miss it (the calibration readback passed at 50). The wrap
path's worst case (172 T) is also what a build-time bound must use. A constant-time wrap
(a block countdown, the reload split out of the last slice) would raise the limit;
not built.

(The plain sine's smaller hills are the test signal: a 1,004 Hz sine at 8.19 samples a
cycle, quantized to 4 bits, changes shape from cycle to cycle. The static tone, 8 samples a
cycle, shows none: its cycle-to-cycle spread is 1%. The loop-to-loop subtraction of one
recording from itself leaves only noise, 2% of the signal.)

## A cheaper wrap raises the limit to 52 units

The scaffolding in the block's last slice (a store of the pointer for the test's readback, 40 T,
and the auto take's check, 36 T) moved out: the readback reads `hl` with `gbcli read hl`, and the
auto take's block count lives in slice 6. DE now holds the loop's start, so the wrap's reload is 8
T and not 36 T. The last slice's tail is 48 T usually, 76 T on the low-byte match, **80 T at the
wrap** (it was 108, 136 and 172) [V: `gbcli measure BlockWrap..Slice0 --iterations 260`: min 48,
max 80, mean 49.8]. The extra instructions before the timer's start moved the landing setting
to **RunDelay 13, RunPad 0** (40 T earlier) [V: `calibrate.py`: 1 of 256 lands; `auto.py`: only
step 4, delay 13 pad 0, is clean, −54.9 dB, the other eleven −35.6 to −36.1].

**The stream is clean for 0 to 52 units of work (832 T) a slice**, −57.5 dB; −46.6 dB at 54
(marginal: the first failing level, again), −21 dB at 55 [V: `gbcli run` with RunWork 0..58 and
`wav_probe.buzz_db`; 53 not run]. The DMG has not heard this ROM: its work-50 take was the
old ROM (clicking). `s17f-sine-work52.gb` and `-work54.gb` are the DMG's check.

## Other pitches land and play gap-free (SameBoy)

`make_pitch.py X` writes the timer pattern for any odd n = 2048 − X: four bytes (16n T) are
exactly n timer ticks, so slice k wakes at tick ceil(k n / 4), its nops take back the 0..12 T
it is late, and the TMA written in slice k sets the period after slice k+1's wake. For
x = 1793 the generated ROM is byte-identical to the hand-written one.

[V: `python3 -B -I spikes/s17f/pitches.py` (the 64 × 4 landing search per pitch) and
`pitches.py`'s extended run for x = 1025 over RunDelay 64..255] every odd n tried has a
landing setting, one of 256 (two at n = 129):

| x | n | byte | RunDelay, RunPad |
|---|---|------|------------------|
| 1795 | 253 | 1,012 T | 12, 1 |
| 1791 | 257 | 1,028 T | 12, 3 |
| 1789 | 259 | 1,036 T | 13, 2 |
| 1919 | 129 | 516 T | 29, 0 and 61, 1 |
| 1537 | 511 | 2,044 T | 45, 0 |
| 1025 | 1023 | 4,092 T | 109, 0 (the first search, delays 0..63, found none: the byte is longer than the range) |

[V: `python3 -B -I spikes/s17f/pitch_audio.py`] the sine reads **−55.8 to −60.2 dB at the block
rate for n = 129..259** (257.0 Hz at n = 255), against −33 to −37 for the same ROM with the delay
2 units off (missed writes). The slowest pitches read higher floors (−50 dB at n = 511, −46 at
n = 1023) with the wrong-phase control still 12 to 15 dB louder; I have not checked those floors
against the ideal waveform, so "clean" there means "far from the control", not "at the ideal".
The landing setting moves with the pitch, so **the app needs a (delay, pad) per pitch**, or a
fixed start phase that makes it a constant: not designed. DMG: not run, by design (below).

## What the app's code must satisfy

Derived from the figures above; the sequencer's cost is not measured.

- **The slice bound.** A slice has about **4n − 188 T** for the app (832 T at n = 255; 188 T is
  the stream's own cost there, an inference for other n, not measured). The bound holds on the
  *slowest path of the slowest slice*: the block's last slice carries the wrap and is the binding
  one (the first-failing level was exactly that slice's slowest path). Every routine the app runs
  between two writes needs a provable worst case within that bound, and a test of a few blocks does
  not prove it (S17e's click at 50 units passed a short readback).
- **Anything longer is split into resumable steps** with its state in RAM. From S18's costs:
  one voice-sample 1,661 T is 2 slices; an envelope step 2,570 T is 4; quantize/pack 593 T is 1;
  an OAM DMA wait of about 640 T fits one slice with at most about 190 T beside it.
- **No interrupts**: IME is off and the timer's flag is the pacer, so VBlank is *polled* (LY or
  STAT) from a slice, and its work (OAM DMA, a map write) is scheduled as steps like the rest.
- **The gated stream is the fallback, not the default**: the halt-paced stream removes the
  gate (−53 against −25 dB) at 6% of the CPU plus the slice discipline. Whether the app takes it is the
  decision leaf's (`6QsZ5d`); S21's playback path must be written to the slice model if it does.
- **DMG checks at check-in points** (Ben, 2026-11-22: "check DMG at key check-in points, not on
  every change"): SameBoy has matched the DMG on every test, so the DMG is the confirmation at a
  milestone, not a gate on a change. The next such point is S21's playback path, with the final
  ROM's landing setting; the optional recordings are `s17f-sine.gb` and `s17f-auto.gb`.

## Next

See handoff 79. Open: the app's slice scheduler *code* (S21); the sequencer's, and the
bake's, measured cost in slices; the DMG confirmation at the next check-in; Ben's other units
(deferred by Ben, 2026-11-22).
