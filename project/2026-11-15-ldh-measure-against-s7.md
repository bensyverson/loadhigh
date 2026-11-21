# `ldh measure` against spike S7's figures (2026-11-15)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them. S7's ROM sources are in `fixtures/roms/s7/`; `scripts/s7_reference.py` was retired with `s7.py`, so `measure_s7.rs`'s pinned figures are re-pinned by hand.

Job leaf `IWNaTi` (criterion RrH). `ldh measure`'s measuring library (`crates/ldh-gbcli/src/measure/`) was run on S7's own hand-lowered ROMs, `spikes/s7/rom/plat` and `rom/soko`, under S7's own key scripts and pokes, and compared with S7's figures. **Result: the measured worst tick equals S7's busiest `--frame-budget` frame exactly in all three scenarios, and sits 0.5%, 1.1% and 1.1% under S7's whole-tick figure as reproduced today. The gap is S7's own conservatism, explained below to the M-cycle. The verb is trusted.**

## What `ldh measure` counts

A tick's cost is every M-cycle gbcli counts as active (not halted) between the stop where the ROM's tick counter reads n and the stop where it reads n + 1. It is the sum of `active_t` over `run --frame-budget`'s rows for that one run, divided by 4. That covers the tick's own main-code work, the VBlank handler that ran in its frame, the interrupt's dispatch and return, and the main loop's wake. It needs no measurement label in the ROM, which is why it runs unchanged on `ldh build`'s ROMs (no `TickBegin`/`TickDone`) and on S7's.

S7 had two figures (S7 ▸ Method: the whole tick):

- **The whole tick:** the worst `TickBegin..TickDone`, plus the worst `VBlankHandler..AudioTick`, plus 20 M of interrupt overhead. These are two maxima over 600 iterations, added. S7's D10 calls this sum conservative.
- **The cross-check:** `--frame-budget`'s busiest frame, which S7 says agrees with the sum "within 1.1% wherever no frame lags".

`ldh measure`'s figure is the second kind, taken per tick rather than per frame.

## The runs

The S7 figures today come from `GBCLI=/Users/ben/git/gbcli/target/debug/gbcli python3 -B -I scripts/s7_reference.py WORKDIR plat:run-jump plat:coin8 soko:run600` (this leaf's script, built on `spikes/s7/s7.py`'s own functions). The gbcli was the debug build at `/Users/ben/git/gbcli/target/debug/gbcli`, built 2026-11-13. `ldh measure`'s figures come from `cargo test -p ldh --test it -- --ignored prerelease_measure_matches_s7 --nocapture` (`crates/ldh/tests/it/measure_s7.rs`). That file builds each ROM from a copy of `spikes/s7`, `s1/include` and `s3/include`. It boots to `wTicks == 8`, writes S7's pokes and runs 600 ticks. All M-cycles:

> **Correction (2026-11-15, leaf `AN34EG`, review rv116 F3):** the two platformer tests shared one folder (`CARGO_TARGET_TMPDIR/measure-s7/plat`) and one gbcli session, so this command, which runs them in parallel, could collide. Each scenario now has a folder and a session of its own (`plat-run-jump`, `plat-coin8`, `soko-run600`), and the three pass run together; the figures above are unchanged.

| scenario | S7 whole tick, recorded | S7 whole tick, today | S7 busiest frame, today | **`ldh measure` worst tick** | under today's whole tick |
|---|---|---|---|---|---|
| plat run-jump | 12,291 (70.0%) | 12,330 (70.2%) | 12,267 | **12,267** (69.9%), tick 27 | 63 M, 0.51% |
| plat coin8 | 13,571 (77.3%) | 13,610 (77.5%) | 13,466 | **13,466** (76.7%), tick 0 | 144 M, 1.06% |
| soko run600 | 7,387 (42.1%) | 7,387 (42.1%) | 7,306 | **7,306** (41.6%), tick 309 | 81 M, 1.10% |

"Recorded" means S7's tables with Update 1 (+20 M) and Update 2 (+16 M) applied (S7 ▸ the opening's updates). Against the recorded whole tick, the differences are −0.20%, −0.77% and −1.10%. **Only Sokoban's is past 1%. It is explained here, as the criterion asks.**

## Why the measured tick is under the whole tick, to the M-cycle

In all three scenarios the measured worst tick is the worst `TickBegin..TickDone` plus **455 M**: 11,812 + 455, 13,011 + 455 and 6,851 + 455. The 455 is the handler's cost on a frame with no drain (406 M, the span's minimum in every run) plus 49 M of interrupt dispatch, return and main-loop wake. So the tick that does the most main-code work runs in a frame whose handler drains nothing. The handler's worst frame comes elsewhere: a drain of the previous tick's queued writes, 498, 579 and 516 M. S7's sum adds the two worsts as if they were one frame. The gap is exactly the handler's worst less 435 (that is, 455 less the 20 M S7 adds for overhead): 498 − 435 = 63, 579 − 435 = 144, 516 − 435 = 81. Those are the three gaps in the table. **Nothing is missing from `ldh measure`'s figure.** The whole tick is an upper bound that no single frame reached. The busiest frame, which counts every active cycle the same way, agrees exactly.

## Two things the cross-check found

1. **Key scripts are off by one between gbcli frames and logic ticks.** S7's `@N` is a gbcli frame offset from its `start` checkpoint, the stop at `wTicks == 8`, which falls just before a vblank. So `@1` is the vblank the first measured tick follows. `ldh measure`'s `@N` counts logic ticks from 0, as `ldh run`'s and the oracle's do (07 ▸ Verbs; ldh-oracle `key_events`). S7's `@N` is therefore tick N − 1. Replayed unshifted, coin8's worst tick read 13,426, 40 M under: Right was first held a tick later. The test shifts S7's scripts. The verb's own meaning of `@N` is unchanged.
2. **S7's platformer whole tick has moved since the record.** Today's run-jump and coin8 whole ticks are 39 M above the recorded figures (12,330 against 12,291; 13,610 against 13,571). Sokoban's has not moved (7,387). This was not traced. The one later change to the platformer ROM that the record names is the ruled animation counter in `PlatDraw16` (leaf `Hn3eEA`, 2026-11-14; 07 Revision 40's note). S7's finding does not carry it. Either way, no verdict moves: 70.2% and 77.5% still fail the 60% gate.

## What this does not cover

- **No `ldh build` ROM is checked against a hand count.** The order programs' figures (`crates/ldh/tests/it/cli_measure.rs` pins r19-scenes: scene A's worst 737 M at tick 0, its `goto` tick 1,204 M) are as gbcli counts them. Nothing else reproduces them.
- **The first tick's figure includes the tail of start-up** after the ready test (the last instructions before `ei`; 15 M on r19-scenes). It is not exempt.
- **A scene-change tick is exempt by the scene byte changing across it.** That is right while every `goto` the backend builds is non-`seamless`: ldh-lower refuses `goto … seamless` (`crates/ldh-lower/src/code.rs`). When `seamless` is lowered, its tick must be gated (06 ▸ Budgets), and the exemption must tell the two apart.

  > **Correction (2026-11-15, leaf `AN34EG`, review rv116 F1):** the scene byte alone missed a restart: a `goto` to the current scene leaves it unchanged, so its tick was gated. A built ROM now bumps a u16 `wSceneStarts` at every scene start and its layout lists it as `$measured.scene_starts`; a tick that moves it is exempt, and the scene byte decides only on a ROM with no such counter (S7's, so this finding's figures stand). The counter costs 9 M a scene start, so r19-scenes' `goto` tick above is now 1,213 M.
