# Spike S3(e): cut timing, LCD-off frames and audio through a cut (2026-11-07)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them.

Job leaf `vvCDhw`, under the [spikes plan](2026-11-07-spikes-plan.md). Pre-registered method and criteria: [design part 10](design/10-risks-spikes.md) ▸ S3(e), risk R19. The timeline under test is [04 §7](design/04-semantics.md)'s `cut [fade N]` table; the mechanism is [05 ▸ Cuts and the LCD](design/05-runtime-kernels.md) and [06 ▸ Interrupts](design/06-compilation.md) ("Timer only while the LCD is off in a cut"). It extends the S3 hardware layer ([S3(a)(b)](2026-11-07-spike-s3ab-vblank.md), [S3(c)(d)](2026-11-07-spike-s3cd-stat.md)).

**Result.** Three criteria pass as pre-registered. The fourth, the white frames, passes for the bare cut as pre-registered, and for the fade cut only after a correction to the counting rule. **Timing:** `cut fade 16` resumes 32 ticks after its statement in all 8 cuts, and the bare cut 1 tick after in all 9. The ROM and the interpreter stand-in agree on every one of 571 tick records per ROM. **White frames:** 2 per map-only cut. `LcdOffLog` = 1 in every cut, so white = `lcd_off` + 1, as 04 §7 says. **Audio:** the timer ticks the driver every 139,264 ticks (0.84% short of a frame). The song is within 0.26–0.31 of a tick of real time after every cut. The driver's 377 sound writes are identical to gbcli's template. Both mutations fail as they should. Four things here need Ben's eyes:

1. **The white-frame rule I pre-registered for the fade cut was wrong.** It assumed the armed tick's picture is never shown. It is shown, once: in the frame after the blank re-enable frame. The flush applied its registers, and the next tick has to wait for the VBlank after LCD-on. In the bare cut that frame shows the armed tick's normal picture. In the fade cut the armed tick is at fade level 4, so that frame is white because of the palette. Counted that way, the fade cut has 2 white frames from the LCD. Counted by the rule as written, it has 3. Whether the correction is accepted is Ben's call (below).
2. **06 leaves a gap at the handoff.** 06 says "Timer only while the LCD is off in a cut", but the next VBlank comes up to a frame after LCD-on. So the timer runs until that VBlank, and the VBlank ticks the driver only if half a timer period has passed (pre-registered). Without that skip, the driver ticks twice in a row (mutation `m_e_nohandoff`).
3. **04 §7's tile-data figures are low.** The LCD was off for 2.16 frames, not ≈ 1.6, so `lcd_off` = 3 and the cut showed 4 white frames, not 2 and 3. Ungated.
4. **For A5:** a map-only `cut fade 16` takes **34 frames** from its statement to its resume (32 ticks + 2 white frames), the edge of "32 frames ± 2". With tile data it takes 36 frames.

## Pre-registration (written before any S3(e) ROM was built or run)

This section was written, and noted on leaf `vvCDhw`, before the first run. Nothing in it was changed after the run; corrections, if any, are marked block quotes.

**The program.** One scene, one script, hand-lowered:

```
script {
  wait 40
  loop {
    cut fade 16 { redraw rows 0..17, columns 0..19 }   # or a bare `cut { … }`
    wait W                                             # W = 32 (fade), 63 (bare)
  }
}
```

So the statement is reached at ticks 40, 104, 168, … (every 64 ticks) in both variants. The body is 360 map bytes (tile 6 + (cut number & 1)), with the tile data resident. The tile-data variants add a copy of 5,760 bytes (360 tiles) to VRAM `$8100–$977F`, which no displayed tile uses. hUGEDriver plays gbcli's template song throughout (the S3(d) `music/` project).

**Tick timing (criterion UN4).** Each side writes one record per tick: `(tick, fade level k, events)`, where the events are *statement reached*, *cut armed* and *resumed*. The ROM's records come from per-frame reads of `wTicks`, `wFadeK` and `wEv` (the record of tick t is the read at the first frame where `wTicks` = t + 1). The interpreter's come from a Python stand-in of 04 §7's table (`spikes/s3/e_interp.py`). **PASS:** for every cut in the run, resume − statement = 32 ticks for `cut fade 16` and 1 tick for the bare `cut`, on both sides, and the two record streams are equal tick for tick.

**`LcdOffLog`'s counting rule (second check x4).** The VBlank handler starts the timer just after its LCD-off write, from a reset prescaler (DIV written), TIMA = TMA = 188, 4,096 Hz. `LcdOn` reads it just before its LCD-on write. C is the number of whole timer counts (1,024 T-cycles each) between the two: 68 × the overflows + (TIMA − 188). Then **`LcdOffLog` = 1 + the number of n ≥ 1 with C > 68.578·n**, that is ⌈D ÷ 70,224 T⌉ with D measured in whole counts. **A period shorter than a frame counts as 1.** The resolution is 1 count, 1/68.6 of a frame, so a D within one count of a frame multiple can come out one low. C itself is reported beside it.

**White frames (criterion O51).** A gbcli `shot` is taken at every frame (`any_frame`). A shot is white when every pixel is shade 0, the lightest of the four colors. For the bare cut, the white frames of a cut are the run of consecutive white shots around it. For `cut fade 16`, the fade itself makes ticks white, because fade levels 3 and 4 lower every shade to 0. So a fade cut's white frames are the consecutive white run **minus the frames that show a palette-white tick other than the armed tick**: the shown tick is read with each shot (`wShownTick`), and the armed tick's picture is never shown by a VBlank, because that VBlank turns the LCD off. gbcli's own frame label (`artificial` for an LCD-off frame) is reported beside the count as a cross-check. **PASS:** 2 white frames per map-only cut, both variants, every cut; `LcdOffLog` reported.

**Audio (criterion 6ix).** Every driver tick writes a marker to NR52 (`$80` | source; bits 0–3 of NR52 are read-only, so the write changes nothing) just before `hUGE_dosound`: `$80` a normal VBlank tick, `$83` the tick of the VBlank that turned the LCD off, `$81` a timer tick, `$82` the first VBlank after LCD-on when it ticks, `$84` that VBlank when it skips (no driver call). `--audio-log` gives each marker's time in 2^23 Hz ticks (140,448 per frame). **PASS**, for every cut:
- (a) every interval that ends on a timer tick (`$83→$81`, `$81→$81`) is within 2% of a frame (TMA = 188 predicts 139,264, 0.84% short);
- (b) no tick is lost or doubled: at the handoff VBlank (`$82`/`$84`, or the first `$80` after `$83` when no timer runs), the driver ticks since the `$83` tick, n, satisfy |n − elapsed ÷ 140,448| ≤ 0.5;
- (c) the driver's sound writes, markers removed, equal gbcli's template ROM playing the same song as an (address, value) sequence.

Reported, not gated: each cut's 1-second tempo (reference time ÷ ROM time between the last matched driver write before `$83` and the first one 60 frames later) and the handoff interval.

**The handoff (a design gap, decided here).** 06 runs the timer "only while the LCD is off", but the next VBlank comes up to a frame after LCD-on, and a timer stopped at LCD-on loses a tick whenever the LCD was off over a frame. So the timer runs until the first VBlank after LCD-on, which stops it and ticks the driver only if at least half a timer period (34 counts) has passed since the last timer tick, or a timer overflow is pending. That keeps the song within half a tick of real time.

**Mutations, each expected to fail its check:** `m_e_nohandoff` (bare, map-only: that VBlank always ticks; (b) fails, n = 2) and `m_e_notimer` (bare, tile data: no timer; (b) fails, n = 1 over ≈ 2.7 frames).

**Tile-data variants (criterion 81I):** the same figures, reported and not gated. 04 §7 predicts `lcd_off` = 2 and 3 white frames.

> **Correction after the run (2026-11-07).** The white-frame rule for the fade cut rests on a false premise: "the armed tick's picture is never shown by a VBlank, because that VBlank turns the LCD off". That VBlank does not apply the picture, but the flush after it does (registers written with the LCD off), and that picture stays on screen for one frame after the blank re-enable frame, because the next tick cannot run until the VBlank after LCD-on. Every cut in every ROM shows the armed tick on 1 + `lcd_off` + 1 frames (below). The corrected rule also counts as palette-white that one frame showing the armed tick's own picture, when the armed tick is palette-white. Both counts are reported; the rule above is left as written.

## What was run

- **gbcli**: `gbcli 0.1.0 (SameBoy ea667ad+patches.b0f50798)`, binary `/Users/ben/git/gbcli/target/release/gbcli` modified Nov 7 18:03:14 2026, the same binary as S3(a)–(d). RGBDS 1.0.4.
- **Code** (throwaway, `spikes/s3/`):
  - `include/hwlayer.inc` gains, under `CUT_TIMER` only: the timer vector at `$50`, `TimerStart` in the VBlank handler's cut path, `TimerHandler`, the handoff in the VBlank handler, `LcdOffMeasure` (C and `LcdOffLog`) called from `LcdOn`, the per-cut record `wCutLog`, and the NR52 marker in `AudioTick`. Older ROMs don't define `CUT_TIMER`. `b2_cut` and `d_split` still build, and their `.sym` files hold none of the new symbols.
  - `include/e_cut.inc` is the test: the script hand-lowered as a trail with a timer, the body, and the tile copy under `TILE_LOAD`. `rom/e_fade`, `rom/e_bare`, `rom/e_fade_tiles`, `rom/e_bare_tiles`, `rom/m_e_nohandoff` and `rom/m_e_notimer` set its parameters.
  - `e_interp.py` is the interpreter stand-in: 04 §7's table as a tick loop over a generator script. `python3 spikes/s3/e_interp.py 16 32 140` prints its trace.
  - `s3e.py` drives the run and checks the criteria.
- **Reproduce** (ran sandboxed):

  ```
  PYTHONDONTWRITEBYTECODE=1 python3 spikes/s3/s3.py e WORKDIR    # every figure below; S3E_ONLY=e_bare,e_fade limits the ROMs
  gbcli measure 'VBlankHandler.cut..LcdOn' --session e-bare-audio --iterations 3          # run in WORKDIR after s3.py e
  gbcli measure 'FlushPublished..TestCutBody' --session e-bare-audio --iterations 3
  gbcli measure 'TestCutBody..MainLoop.lcdOn' --session e-bare-audio --iterations 3       # and --session e-bare-tiles-audio
  gbcli measure 'VBlankHandler.cut..LcdOn' --session e-bare-tiles-audio --iterations 3
  gbcli measure 'AudioTickCall..AudioTickDone' --session e-bare-audio --iterations 200
  ```

  Each ROM runs 2 + 600 frames from boot, twice. One run is a gbcli batch with a shot and reads every frame; the other is a plain run with `--audio-log`. The reference audio is gbcli's own template (`gbcli new`) for 662 frames, as in S3(d). `s3e.py` deletes `spikes/s3/music/build/`. Delete `spikes/s3/build/` if a manual build left one.

## The cut path as built

The armed tick publishes. The VBlank handler sees `wCutPending`, turns the LCD off, starts the timer (`TimerStart`: TAC off, DIV written, TIMA = TMA = 188, TAC = 4,096 Hz, IE's timer bit on), and ticks the driver with marker `$83`. Main code flushes the published frame, runs the body and calls `LcdOn`, which measures C just before the LCD-on write. The timer ticks the driver every 68 counts (`$81`). The first VBlank after LCD-on stops the timer and clears IE's bit. It ticks the driver (`$82`) if TIMA − 188 ≥ 34 or an overflow is pending, and skips it otherwise (`$84`). Then it writes the `wCutLog` record.

Choices the design does not make, each a candidate for 05/06:

1. **The handoff** (above). 06's "only while the LCD is off" loses a tick whenever the LCD is off for more than about a frame, because the timer would stop at LCD-on with up to a frame to go before the next VBlank.
2. **DIV is written when the timer starts**, so the first period is exactly 68 counts. Without it the prescaler's phase makes the first period 67–68 counts, up to 2.3% short of a frame. That alone would break the 2% bound. On DMG, a DIV write can also clock the APU's frame sequencer early (envelopes, length, sweep). The write log can't show that, and it was not measured.
3. **The trail is hand-lowered.** The resume tick is the trail's timer reaching 0, as `wait 2N` would be. So the ROM's 32 and 1 come from the lowering. What the hardware path adds is evidence that it inserts no tick and drops none: `wTicks` holds through every LCD-off frame, and no frame skipped a tick (0 in all ROMs).
4. **Other owners are not frozen.** The harness's objects, scroll and palette steps are functions of `wTicks`, as in S3(b). 04 §7 suspends other owners during a cut, but nothing here depends on that.

## Results

| | e_fade (`cut fade 16`) | e_bare (`cut`) | e_fade_tiles | e_bare_tiles |
|---|---|---|---|---|
| cuts seen (600 frames) | 8 complete, 1 at the end | 9 | 8 | 8 |
| resume − statement, ROM / interpreter | **32 / 32** in all | **1 / 1** in all | 32 / 32 | 1 / 1 |
| tick records ROM vs interpreter | **571 equal, 0 differ**, 0 skipped | **571 equal**, 0 skipped | 557 equal | 553 equal |
| frames from statement to resume | 34 | 3 | 36 | 5 |
| C (timer counts, LCD-off → on) | 21 (24 once) | 21 | 148 (151 once) | 148 |
| `LcdOffLog` | **1** | **1** | 3 | 3 |
| frames showing the armed tick | 3 | 3 | 5 | 5 |
| white run per cut | 14 | **2** | 16 | 4 |
| white per cut, pre-registered rule | 3 (14 − 11) | **2** | 5 | 4 |
| white per cut, corrected rule | **2** (14 − 12) | **2** | 4 | 4 |
| gbcli labels in the white frames | 1 `artificial` + 1 blank `normal` | 1 `artificial` + 1 blank `normal` | 2 `lcd_off` + 1 `artificial` + 1 blank | same |
| non-white shots equal to the shown tick's model | 465, 0 differ | 570, 0 differ | 460, 0 differ | 552, 0 differ |

Every ROM also has 12 boot frames before its first picture: 10 that gbcli labels `lcd_off` while the harness clears memory, then the start scene's `artificial` and blank frames. They are counted apart.

**Reading the white frames.** In `e_fade`'s first cut the shots show ticks 49…55 (white by the palette at levels 3 and 4), then 56 three times, then 57…60 (level 3, white). The three frames showing the armed tick 56 are frame 68 (`artificial`: the LCD is off), frame 69 (`normal` but blank: the first frame after LCD-on) and frame 70 (`normal`: tick 56's own picture, white at level 4). In `e_bare` the same three frames are 52 (`artificial`), 53 (blank) and 54. Frame 54 shows tick 40's picture with the new map, and it equals the model. So the third frame is a picture, not an LCD frame.

**The LCD-off time, reconciled.** C = 21 counts = 5,376 M. gbcli measures 5,413–5,552 M from the cut path to `LcdOn` (`measure VBlankHandler.cut..LcdOn`), within one 256-M count. Of that, the flush takes 1,630 M (`FlushPublished..TestCutBody`), the 360-byte body 3,295 M (9.2 M a byte through `FillDirect` and `CellAddr`), and the cut VBlank's audio tick about 400 M (`AudioTickCall..AudioTickDone`: 357–1,175 M, mean 403). 04 §7's "≈ 0.1 frame" counts only the body's bytes. The measured 0.31 frame is still under one, so `lcd_off` = 1. With tile data, C = 148 counts = 37,888 M against gbcli's 37,929–37,951 M. The body takes 35,811–35,833 M, so the 5,760-byte copy takes about 32,500 M, 5.65 M a byte with two timer audio ticks inside it. 04 §7 assumed 5 M a byte and left out the flush, the map and the audio, so it predicted 1.6 frames. The measured 2.16 frames gives `lcd_off` = 3.

`LcdOffLog` equals the number of frames gbcli labels `lcd_off` or `artificial`, in every cut (1 and 3). White = `LcdOffLog` + 1 holds in every cut of all four ROMs, by the corrected count.

**Audio**, per cut (all cuts alike within a ROM; ticks are 2^23 Hz, 140,448 a frame):

| | timer intervals (ticks) | dev. from a frame | handoff | n over elapsed frames | song error | handoff interval | 1-s tempo |
|---|---|---|---|---|---|---|---|
| e_fade | 139,080 | 0.97% | skip | 1 / 1.260–1.307 | 0.26–0.31 | 1.28–1.33 frames | 0.9930–0.9968 |
| e_bare | 139,080 | 0.97% | skip | 1 / 1.260–1.268 | 0.26–0.27 | 1.28–1.29 | 0.9928–0.9965 |
| e_fade_tiles | 139,072–139,272 | 0.84–0.98% | skip | 3 / 3.116–3.164 | 0.12–0.16 | 1.15–1.20 | 0.9979–0.9992 |
| e_bare_tiles | 139,072–139,272 | 0.84–0.98% | skip | 3 / 3.116–3.125 | 0.12–0.13 | 1.15–1.16 | 0.9971–0.9987 |
| m_e_nohandoff | 139,080 | 0.97% | tick | **2** / 1.261–1.263 | **0.74** | 1.01 | 1.0105–1.0214 |
| m_e_notimer | none | — | (none) | **1** / 3.054–3.062 | **2.05** | 1.02 | 0.9447–0.9723 |

- The first timer interval runs from the `$83` marker, which is written about 23 M after the timer starts. That is why it is 139,072–139,080 rather than 139,264. Later intervals are 139,264, as TMA = 188 predicts, or 139,272 with interrupt-dispatch jitter.
- **Over the whole run** the driver ticks 0.9960 (`e_fade`) and 0.9961 (`e_bare`) times per 140,448 ticks. Each map-only cut leaves the song about 0.26 of a tick behind real time. The VBlank grid itself shifts when the LCD restarts, and the handoff rounds the song to that grid. The error does not grow past half a tick in one cut, but the same phase repeats every cut, so it adds up. That is 0.4% slow over a run with a cut every 64 ticks.
- The driver's sound writes, with the markers removed, equal the template's as an (address, value) sequence in all six ROMs (377 writes compared; 356 for `m_e_notimer`, which plays fewer ticks). That check catches a corrupted driver, but not a timing fault: the mutations pass it too.
- **The 1-second tempo would not have caught the doubled tick.** `m_e_nohandoff` stays within 2% on 6 of the 8 cuts that have a full second after them (1.0105–1.0108; the other two are 1.0214). Check (b) is what catches it.

## Criteria (leaf vvCDhw)

| id | criterion | result |
|---|---|---|
| UN4 | the fade cut resumes exactly 32 ticks after its statement in both the interpreter trace and the ROM's `wTicks`, and the bare cut after 1 tick | **PASS**: 32 in 8/8 fade cuts and 1 in 9/9 bare cuts, on both sides; 571 tick records equal per ROM. The ROM's 32 and 1 come from the hand lowering (choice 3); the measured part is that no tick is added or lost across the LCD-off frames |
| O51 | the white frames are 2 per map-only cut, counted from per-frame screenshots, with `LcdOffLog` reported and its counting rule stated before the run | **bare: PASS** as pre-registered, 2 in 9/9 cuts, from the screenshots alone. **fade: FAIL by the rule as written (3 in 8/8), PASS by the corrected rule (2 in 8/8)**; the correction is above, and accepting it is Ben's call. `LcdOffLog` = 1 in every map-only cut; the rule was stated and noted on the leaf before the run |
| 6ix | music continues through each cut in `--audio-log` within 2% of tempo | **PASS**: timer intervals 0.84–0.98% short of a frame; song error ≤ 0.31 tick at every handoff; driver writes identical to the template's; 1-s tempo 0.993–0.997. Both mutations fail check (b) |
| 81I | the tile-data variants are reported with their figures, ungated | **reported**: C = 148 counts (2.16 frames), `LcdOffLog` 3, 4 white frames, 36 and 5 frames from statement to resume, audio within all three checks |

**What a FAIL would change (part 10).** If Ben rejects the corrected rule, O51 fails for `cut fade`, and part 10's options are to re-scope A5, or to count a cut's LCD-off frames as ticks on both sides. The figures for either: a map-only `cut fade 16` takes 34 frames for 32 ticks. Counting `lcd_off` + 1 = 2 frames as ticks would make it 34 ticks, and the interpreter would need the body's duration in frames, which it has no timing model to compute (04 §11). My reading is that nothing fails: the third white frame is the armed tick's own picture at fade level 4, which the bare cut shows as an ordinary picture.

## Notes for the design

- **05 ▸ Cuts and 06 ▸ Enabled sources.** The timer has to run until the first VBlank after LCD-on, and that VBlank must decide whether to tick (choice 1). DIV is written when the timer starts (choice 2).
- **04 §7, the white frames.** "White frames = `lcd_off` + 1" holds as measured. Worth adding: the armed tick's own picture is shown for one frame *after* the white frames, so a cut adds `lcd_off` + 1 frames of wall-clock time to its ticks. A bare cut is 3 frames for 1 tick, and `cut fade 16` is 34 frames for 32.
- **04 §7, the figures.** A map-only cut keeps the LCD off for 0.31 frame, not 0.1: the flush is 1,630 M and the body copies at 9.2 M a byte. A 5,760-byte tile load keeps it off for 2.16 frames, not 1.6: `lcd_off` = 3, 4 white frames. To get 3 white frames, the flush, the body and the audio must end within 2 frames (35,112 M).
- **Part 10 ▸ S3(e)'s white-frame criterion** can't be judged from screenshots alone for a fade cut, because the fade ends on white (S3(b) run 4 hit the same thing). A re-run should count LCD frames by gbcli's labels or by the shown tick.
- **A5** (context, not gated here): a map-only `cut fade 16` is 34 frames from statement to resume, at the edge of "32 frames ± 2". With tile data it is 36, outside.
