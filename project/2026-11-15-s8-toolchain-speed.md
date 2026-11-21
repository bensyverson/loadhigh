# Finding: spike S8, toolchain speed (R8's check and test halves)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them. S8's `rpg.ldh` is `examples/rpg/rpg.ldh`, which `scripts/s8_timing.sh` now reads. The S4 games moved: Pong, the platformer, Sokoban and the scroller to `examples/<game>/<game>.ldh`, the other eight to `fixtures/parse/s4/` only.

2026-11-15, fiftieth session, leaf `S3D3wv` (stage 3's gate). Design part 10 ▸ S8 registered the method: time `ldh check` and a 600-tick `ldh test` on the RPG transcription; **PASS:** `check` < 1 s, `test` < 2 s, `build` < 5 s on Ben's machine. `build` waits for stage 4.

## Result: check and test PASS by about 40x; build not yet measurable

Command: `scripts/s8_timing.sh 20` (release build of `ldh`, each figure the mean of 20 runs after one warm-up run, wall clock by Python's `perf_counter` around a shell loop). Apple M1, 8 cores; **load average 15.6 / 8.9 / 7.3** from other work on the machine when measured (it did not fall under 4 in the half hour waited), so these are figures under load, not quiet ones. Output kept in the session at `target/s8-timing.txt`.

| Run | Mean | PASS line |
|---|---|---|
| `ldh check` on a 3-line game (start-up baseline) | 5.0 ms | none |
| `ldh check spikes/s4/rpg.ldh` (659 lines, clean) | 16.5 ms | < 1 s: **PASS** |
| `ldh check` on each of the 13 S4 corpus files in turn, 3,257 lines in all | 116.8 ms for the 13 | none (see below) |
| `ldh test spikes/s8/rpg.ldh --only S8` (600 ticks of a battle) | 26.8 ms | < 2 s: **PASS** |
| `ldh test spikes/s8/rpg.ldh` (all 8 tests) | 28.3 ms | none |

**R8's register wording is "< 1 s for a 2,000-line game"; the RPG transcription is 659 lines.** No single 2,000-line game exists. The 13 corpus files together (3,257 lines, 13 process starts) took 117 ms; less the 13 × 5 ms start-ups that leaves about 52 ms of checking for 3,257 lines. The checker's linearity probes (the `prerelease_…` tests, `scripts/pre-release.sh`) are what bound the growth past these sizes; on that basis a 2,000-line game would check in tens of milliseconds, an inference from linear scaling, not a measurement.

## What was timed, and what was not

- **`check` ran on S4's transcription as written** (`spikes/s4/rpg.ldh`, clean, exit 0).
- **`test` ran on S8's copy, `spikes/s8/rpg.ldh`:** the program is S4's unchanged; its tests are corrected where S4's had errors of their own (R1, R3, R7 never built the party, so `rand(0, n - 1)` overflowed at tick 0; R5 named no scene; a press straight after a press merged into one held press; R7's `within 10` is shorter than `say`'s 2 ticks a letter; leaf `LWnTB7`'s note), and a test S8 of 600 ticks is added. Its header says so.
- **Three of the RPG's tests still cannot run on the interpreter:** R4 needs `sav` and the save layout (05 ▸ Save/SRAM; the fixture `fixtures/rpg-one-byte-flipped.sav` it names does not exist), and R1 and R5 need the camera streamer (a camera move in a map larger than the hardware's). R3 is rom-only (a `screen` compare). Both features are stage 4 and 5 work; the 600-tick figure is S8's added test, not the RPG's own suite.
- **Before this session the RPG did not run at all:** the interpreter stopped at power-on on a record with a `text` field (built in 473bbe35, with `for (i, x)`, `any`/`all` and `menu targets`).

## What this changes

R8's check and test halves move from "accepted in writing" to measured PASS; its `build` half stays accepted in writing until stage 4 builds (part 10 ▸ S8 Revision 12, the register's R8 row, the results table's R8 row).
