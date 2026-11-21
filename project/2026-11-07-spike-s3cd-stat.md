# Spike S3(c)(d): the STAT handler's per-line cost and the line-7 HUD split (2026-11-07)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them. `hardware.inc`, `hwlayer.inc` and `hwstat.inc` are in `fixtures/roms/s7/include/`, with S7's ROMs that include them.

Job leaf `PrGFJK`, under the [spikes plan](2026-11-07-spikes-plan.md). Pre-registered method and criteria: [design part 10](design/10-risks-spikes.md) ▸ S3 (c) and (d). The handler follows [06 ▸ Interrupts](design/06-compilation.md) (STAT handler; Window and sprites at a split) and [05 ▸ HUD and window](design/05-runtime-kernels.md). It extends the S3(a)(b) hardware layer ([finding](2026-11-07-spike-s3ab-vblank.md)).

**Result.** All four criteria pass. **S3(c):** the band path costs **54 M-cycles per line** (45 measured + reti 4 + dispatch 5) against the 55 limit and 06's estimate of 50. Every SCX write on a 10-object line lands at tick 820–828, inside the ≥ 738 bound, in all 600 frames. **S3(d):** the split's writes land on line 7 at ticks 608–660 in all 600 frames (bound: ≥ 530). The HUD's bottom edge is line 8 in all 600 shots, and every shot equals the model's picture. hUGEDriver's sound writes are identical, frame for frame, to gbcli's own template ROM playing the same song. 0 bank errors in 50,655 bank switches. Both mutations fail as they should. Three things here need Ben's eyes:

1. **10 objects on all 96 lines can't be built** (40 objects × 16 lines = 640 object-lines, not 960). Two ROMs each put 10 objects on 64 lines, and between them every band line is covered.
2. **06 restores the registers the split changes only on a published frame.** On a lag frame the HUD would vanish. The spike re-applies them on every frame (below).
3. **B = 176 was measured without the STAT work in step 2.** With that work the drain starts at 346–351 M, not 322. A full-B drain still ends by 1,153 M, before the 1,160 deadline, but only 7 M of the 5% margin is left. Part 10's formula gives **B = 170** for a ROM that has a STAT schedule.

## What was run

- **gbcli**: `gbcli 0.1.0 (SameBoy ea667ad+patches.b0f50798)`, binary `/Users/ben/git/gbcli/target/release/gbcli` modified Nov 7 18:03:14 2026, the same binary as S3(a)(b). gbcli's HEAD moved during the session, from `6df3703c` at the start to `764e4b35` at the end (read from `.git/HEAD` → `refs/heads/main`), but the binary did not change, so no figure depends on that. RGBDS 1.0.4.
- **Code** (throwaway, `spikes/s3/`):
  - `include/hwstat.inc` is the STAT handler, included by `hwlayer.inc` when a test defines `STAT_SCHED`.
  - `include/c_band.inc` and `rom/c_band_top`, `rom/c_band_bot` and `rom/c_noband` (a control ROM with no band) are S3(c).
  - `include/d_split.inc` and `rom/d_split`, `rom/m_d_late` and `rom/m_d_bankorder` are S3(d).
  - `music/` is a gbcli project for the S3(d) ROMs. It holds the template's `theme.song`, plus hUGEDriver and its includes, copied byte for byte from `gbcli new` (driver commit a3cbd0ce, public domain, per gbcli's `crates/build/data/hUGEDriver/SOURCE`). `music/src/music.asm` starts the song.
  - `s3cd.py` drives S3(c) and `s3d.py` drives S3(d).
  - `rom/b3h_double_hud` and `rom/m_b3h_splitconst` re-run S3(b) run 3 under a top HUD.
- **Reproduce**, with the sandbox off:

  ```
  python3 spikes/s3/s3.py c WORKDIR   # S3(c)
  python3 spikes/s3/s3.py d WORKDIR   # S3(d), with both mutations and the template's audio reference
  python3 spikes/s3/s3.py b WORKDIR   # S3(b) runs 1-5, run 3 under a HUD, and the mutations
  python3 spikes/s3/s3.py a WORKDIR   # S3(a), unchanged
  ```

  `s3.py` now creates `WORKDIR/.gbcli/`. Without it, gbcli walks up the directory tree and shares the session store of whatever directory above holds one. That happened in the shared scratchpad, where another agent's sessions were listed. Delete `spikes/s3/build/` afterwards. `s3d.py` deletes `spikes/s3/music/build/`, which gbcli writes the converted song into.

## The handler as built

**One vector, two paths** (06). The vector at `$48` is `push af; ldh a,[hNext]; ldh [rSCX],a; jp StatHandler`, exactly 8 bytes. That puts the SCX write in the vector, as 06 requires.

- **Band (HBlank interrupt).** `StatHandler` loads the next line's value into `hNext` and counts the band down.
- **Split, or a band's start (LYC interrupt).** The vector's write stores `hNext`. Outside a band, `hNext` equals the SCX in effect, so the write changes nothing. Then `StatEntry` dispatches through the schedule record `(LY, arg, routine)` and ends at `StatNext`, which advances the pointer and writes the next LY to LYC. The schedule is a list of 4-byte records in WRAM, ended by LY = `$FF`.

**The split** (`SplitHud`) follows 06 to the letter. It loads `rLCDC | OBJ` before the wait (K3), busy-waits for mode 0, then stores WX = 167 and that LCDC value.

Choices the design does not make, each a candidate for 06:

1. **`hNext` doubles as "the SCX in effect" outside a band**, so one vector serves both paths with no type test on the band path. Step 2 sets it from the SCX shadow.
2. **A band's table is one 256-byte page, indexed from the line count down**, so `dec l` is the end test. 06's 50-M count has no end test at all. A band has to stop somewhere, and this one costs 1 M plus a not-taken `jr`. Its last entry, T[1], is the value kept after the band. The 54 includes the end test and the zero test that tells a band line from an LYC entry (`and a; jr z`, 3 M).
3. **A band starts from an LYC entry at its first line − 1.** That entry writes the first line's value itself, after busy-waiting to HBlank as the split does, and only then turns on STAT's HBlank source. Turned on while in mode 0, the source raises no edge until the next line. The first version did it the other way: it turned the source on and waited for the HBlank interrupt. It missed that interrupt, because the dispatch landed the STAT write at tick 536 of line 23, after mode 3 had ended (by arithmetic, about tick 516 on that line), and every value went one line late. Each STAT write also clears IF's STAT bit, since a STAT write on DMG raises a spurious request (06 cites Pan Docs).
4. **The registers the split and the bands change are re-applied on every frame** (`StatLagRestore`). 06 step 2 restores the shadows, resets the schedule and writes LYC only `If hFrameReady`. On a lag frame, then, WX would stay 167 (no HUD), OBJ would stay on above the split, LYC would stay at `$FF` (no split), and SCX would keep a band's last value. 05 ▸ HUD says the handler restores these "every frame", so the two parts disagree. The fix keeps the last-applied values in HRAM (`hApLCDC`, `hApSCX`, `hApWX`, `hApLYC`) and re-applies them on a frame with nothing published. It never reads the shadows there, because a running tick may be writing them. These ROMs ran almost no lag frames (`wLagFrames` = 1, at boot), so the fix is built but **not exercised under load**. A forced-lag test is the next check if this matters.

   > **Update (2026-11-08, leaf `GDCyO9`): exercised under load.** `rom/b3hl_double_hud_lag` is S3(b) run 3 under this top HUD with forced lag and the tick-locked drain (S3(a)(b) finding ▸ R17). The drain stays full of catch-up twins for several ticks a cycle, flips meet the split's LCDC write, and every odd tick burns about 26,000 M (`LAG_BURN`), so a lag frame follows it.
   >
   > `S3_ONLY="b3hl_double_hud_lag m_b3hl_norestore" python3 spikes/s3/s3.py b WORKDIR` (sandbox off) gives:
   > - **600/600 shots equal the model**, over **208 lag frames**. `StatLagRestore` ran 208 times.
   > - **Registers, frame by frame** (`s3raster.register_check`: a `--raster` trace of 600 more frames, every write to WX, LYC and LCDC). In **600/600** frames, VBlank writes WX = 7, LYC = 7 and LCDC with objects off and the window on, and line 7 then gets WX = 167 and that LCDC | OBJ, bit 3 unchanged. 208 of those VBlank sets came from `StatLagRestore`. No write lands anywhere else.
   > - **Mutation** `m_b3hl_norestore` (`MUT_NO_LAG_RESTORE`: a lag frame skips the restore). **208 shots fail, exactly the lag frames**, and in the raster 207 of 599 frames have no VBlank register writes and no split.
   >
   > **Verdict: the lag-frame restore holds under load, and the mutation shows it is needed.** Under the tick lock it no longer falls through to the drain (06 step 3; rec amendment). Without the lock the restore is exercised the same way, but the flips move (S3(a)(b) ▸ R17).
5. **The tear scan exits early for a group with no visible entry.** `QAppendCopy` sets `GROUP_HAS_VISIBLE` in its group's header at append time. Without that exit, S3(b)'s `TearScan` walked the stopped group's records with IME off. In S3(b) run 3 under a HUD it took up to **2,224 M**, and the whole VBlank handler up to 3,508 M (`gbcli measure TearScan..VBlankHandler.noTear`, `VBlankHandler..AudioTick`). That held the line-7 split up to 8 lines late. With the exit, the handler's maximum is 1,295 M and the split is in bound in 600/600 frames. A mixed group, with visible and `double` entries, can still scan long. 06's ≈1,105 M bound for steps 1–4 does not count the tear accounting, and an O(1) count belongs in the design.
6. **Bank-switch protocol** (06): the audio tick sets the song's bank, calls `hUGE_dosound`, and restores the bank from `wCurBank`. Main code writes `wCurBank` first, then the MBC5 register. The idle loop spins on `BankSpin` (a switch, then a read of the bank's signature byte at `$4000`) instead of halting, so interrupts land anywhere in the protocol.

## S3(c): per-line cost

**Setup.** Band lines 24–119 (96 writes, landing in the HBlanks of lines 23–118). The window is on at WX = 87. SCX is `8k + 7`, so the fine scroll is always 7, its longest. Objects are 8 × 16, 10 per line, at screen x = 16i.

**The pre-registered setup can't be built.** "10 objects on each line" of 96 needs 960 object-lines, and OAM holds 40 objects × 16 lines = 640. So `c_band_top` puts 10 objects on lines 23–86 and `c_band_bot` on lines 55–118. Every write's line has 10 objects in one of the two ROMs. The criterion is judged on those lines. Object-free lines are reported against their own bound: no objects, the window and fine scroll 7 put the end of mode 3 by dot 80 + 172 + 7 + 6 = 265, which is tick 530.

| ROM | complete frames | 10-object lines: ticks | outside ≥ 738 / next < 160 | object-free lines: ticks | outside ≥ 530 |
|---|---|---|---|---|---|
| c_band_top | 600/600, values all correct | 820–828 (38,400 writes) | 0 | 660 | 0 |
| c_band_bot | 600/600, values all correct | 828 (38,400 writes) | 0 | 628–660 | 0 |

**Cost.** `gbcli measure StatVec..StatBandReti --iterations 300` gives a minimum of **45 M**. The maximum, 6,906 M, is an iteration that spans other code, because the first arrival at `StatVec` can be an LYC entry. The instruction count predicts exactly 45 (vector 14, handler 31), so the measurement is calibrated. Adding reti (4) and dispatch (5) by hand gives **54 M per line**.

**Cross-check.** The frame-budget difference against `c_noband` (`gbcli run --frame-budget`, 60 frames) is 6,444 M per frame, or 67.1 M per band line. The extra ≈ 13 M per line is the test's main loop waking from `halt` after each interrupt (`jr`, `ld`, `and`, `jr`, `halt` ≈ 12 M, plus the halt exit) and the band's start and end. A game's tick does not halt mid-frame, so it pays 54 per line.

## S3(d): the split under load

**Setup** (`d_split`). The window is at WY = 0, WX = 7 on map `$9C00`. Its row 0 is the HUD (tile 11), and its row 1 is a marker (tile 9) that a late split would show. Objects are off above the split, and an object at screen y 0–15 must show only from line 8. Each tick queues one group charged exactly B = 176: 7 × 16 + 19 bytes of tile 6 + (t & 1), so a lost write shows. hUGEDriver plays gbcli's template song. Its densest pattern, P0, is in the loop. There is a bank switch in every main-loop iteration. The run is 600 frames, after 30 frames of warm-up.

| | d_split | m_d_late (split one line late) | m_d_bankorder (MBC before `wCurBank`) |
|---|---|---|---|
| split writes in bound (`--raster`, SplitWX/SplitLCDC) | **1,200/1,200**: line 7, rWX 608–632, rLCDC 636–660 | 0/1,200 (line 8, ticks 600–692) | 1,200/1,200 |
| HUD bottom edge in 600 shots | **line 8 in all 600** | line 9 in all 600 | line 8 in all 600 |
| shots equal to the shown tick's model | **600/600** | 0/600 | 600/600 |
| `wBankErr` / switches | **0 / 50,655** | 0 | **40** / 50,648 |
| audio vs template (377 writes, 590 frames) | **identical** | identical | identical |
| drain start, end (M after VBlank) | 346–351, 1,148–1,153 (deadline 1,160), 0 budget stops | same | same |

The audio check compares every sound-register write from the driver's first tick on, as (frame offset, register, value). The reference is gbcli's own template ROM, built by `gbcli new` and run with `--audio-log`. The audio tick takes 357–1,287 M (`gbcli measure AudioTickCall..AudioTickDone --iterations 600`, mean 412; the split's preemption counts toward it when the two overlap). That is inside 06's "low thousands". The split preempts the audio tick, which runs with interrupts enabled. The spread of split positions (608–632) is that preemption's latency.

## Criteria (leaf PrGFJK)

| id | criterion | result |
|---|---|---|
| ONJ | S3(c): every SCX write inside the position bound on all 96 lines of 600 frames | **PASS** with the two-ROM layout: 0 of 76,800 writes on 10-object lines outside ≥ 738 (ticks 820–828) |
| xFw | S3(c): measured per-line cost + 5 ≤ 55 | **PASS**: 45 + 4 + 5 = 54 (06 says 50; `budget` should charge 54) |
| uWA | S3(d): HUD edge on the same line in all 600 shots; both writes ≥ 530 on line 7 or < 160 on line 8 in every frame | **PASS**: line 8 in 600/600; 1,200/1,200 writes on line 7 at 608–660. The late mutation fails both checks |
| eRq | S3(d): no corrupted frame, no audio dropout | **PASS**: 600/600 shots equal the model; the sound writes are identical to the template's |
| FC3 | PASS/FAIL per criterion, and what each FAIL changes | this table. No FAIL, so none of part 10's fallbacks (LYC-only bands, a chained mode-0 split, audio on the timer, `ei` before the drain) is called for |

## S3(b) run 3 under a top HUD (the note from Soax1u)

**Setup.** `b3h_double_hud` is run 3 with a one-row top HUD laid out as K4 asks. The window is on `$9800`, row 0 of that map only. The background is at map rows 1–18 of both maps, shown with SCY = 8. The split is at LYC = 7.

- **K3 holds.** In all 600 frames, the split's LCDC write equals the LCDC in effect just before it, OR OBJ (a `--raster` trace of every `rLCDC` write). The split never changes bit 3. The mutation `m_b3h_splitconst`, which writes a table constant instead, fails 114 frames: c = 10–15 in all 19 cycles, while the flipped map shows. The guard is proven by mutation.
- **The split is in bound in 600/600 frames**, but only since the tear-scan fix (choice 5). Before it, the split landed up to line 15.
- **Run 3 still fails its atomicity criterion**, now on **87 frames**:
  - 27 are the known class from S3(a)(b): the background is one to three ticks behind, at c = 13–15, in 9 cycles.
  - 60 are a second class, at c = 10–15 in 10 later cycles (from frame ~100): small regions to whole screens that match no tick.

  The register trace rules out the split for the second class. Its cause is **not diagnosed**. An untested candidate is the same catch-up backlog, reshaped by the ≈ 25 M that the STAT work adds to step 2. As the brief directs, the catch-up is not touched here, since it is Ben's decision. Run 4 (a cut into a scene with a HUD) was not re-run with a HUD.

  > **Update (2026-11-08, leaf `GDCyO9`).** It has now run (`rom/b4h_fade_hud`): 600/600 frames, and the queued text lands before the redraw in 9/9 cuts. See the S3(a)(b) finding ▸ "Not covered".

## S3(a) and S3(b) still reproduce

`s3.py a` gives the same figures as before: E = 5, B = 176, drain start 322 M in every frame, drains of 160, 284, 412 and 788 M, and fills of 794 and 802 M ending by 1,124 M. The STAT additions are assembled only under `STAT_SCHED`, and S3(a)'s ROMs don't define it. `s3.py b`, re-run in full after every change here, matches the S3(a)(b) finding's figures:
- Runs 1, 2 and 4 pass (600, 582 + 18 white, and 600 frames).
- Run 3 fails on 57 frames, as before.
- Run 5: `wTearUnallowed` 19, with 19 frames that match no tick.
- The three mutations still fail: no flush 342 frames, no twins 591, LCDC from the shadow 114.
- The probes read the queued write first in 9/9 cuts of each run.

The tear-scan exit changes no S3(b) ROM's result.

## Notes for the design

- **06 ▸ Interrupts, step 2.** Restore the split- and band-touched registers and the schedule on every frame, from last-applied copies, not only under `hFrameReady`. 05 ▸ HUD already says "every frame".
- **06, band path.** 54 M per line, not 50, with an end test. A band starts with an LYC entry at its first line − 1 that writes the first value and then switches STAT to HBlank (choice 3), and that entry busy-waits up to a line, like a split.
- **B depends on step 2's length.** Re-measure B with the STAT work included, or charge it: B = 170 by part 10's formula with a drain start of 351 M.
- **The tear count must be O(1)** or be counted within the IME-off bound. As built in S3(a)(b) it is O(records) and can cost thousands of M.
- **Part 10 ▸ S3(c)'s "10 objects on each of 96 lines" is impossible** in one frame. Any re-run should say "10 objects on every line in one of two runs" or reduce the band to 64 lines.
