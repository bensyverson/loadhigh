# R7's acceptance test: the scroller builds and agrees, and runs at 125% of the frame against 85% (2026-11-19)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spikes are retired; the paths below moved (`spikes/s4/<game>.ldh` is `examples/<game>/<game>.ldh`, its art `examples/<game>/assets/`; S7's hand ROMs are `fixtures/roms/s7/`), and `spikes/s7/s7.py` and its scripts are gone (git history holds them, at the commit before 4bdefc0f).

> **Corrected 2026-11-19 (leaf `euQLVc`, [r7-scroller-levers](2026-11-19-r7-scroller-levers.md)):** three runtime levers (a streamed column as compact records reserved at once, `props_at` on an `edits` map as one routine, the spawn points' walks register-held) bring the worst gameplay tick to 17,294 M, **98.5%** of the frame (x2's tick 602), with no tick over the frame. R7's 85% still fails, by 2,371 M, most of it the compiled game code; the 125% below is the figure before them. **Then** Ben ruled the scroller's gate to be no gameplay tick over the frame (rulings ▸ Hundred-sixth round), and with a constant-chain fold and two runtime trims the worst is 16,909 M, **96.3%**: the gate passes.

Leaf `s0NPO7`. **Spike S4's scroller (`spikes/s4/scroller.ldh`) now builds with `ldh build`, and its ROM agrees with the interpreter at every tick boundary under the key scripts of all its tests (X1 to X6; X7's script is X2's). Its worst gameplay tick is 21,952 M-cycles, 125.0% of the 17,556 M frame, against R7's 85% for the scroller. That is the run of level 1 at full speed (X2's script, tick 602), and 65 of that run's ticks overrun the frame. So R7's acceptance test fails as measured.** No pass was tried to close the gap, since this leaf measures and does not optimize. Below is where the cycles go.

## What it took to build

Three pieces were missing, not one. The plan ([r7-scroller](2026-11-19-r7-scroller.md)) expected only the art.

1. **A `break` in a `for` body**: `if landed { break }` in `control`'s walk of the lifts, refused since review rv112. It lowers now (spikes/patterns.md Errata 88). `continue` steps the walk. `break` restores F1's saved base (`Op::LeaveFor`) and jumps to the end of the walk, past every group of a protocol's.
2. **A fixed-point `*`**: the Lift's `(sign(dx) as fx) * 0.5`. ldh-gb has no row for it, and the lowering let it through to fail at emit. A scalar `fx` or `px` product by a constant 2^−n (0 ≤ n ≤ 8) now lowers as an arithmetic right shift by n. That floors, as ldh-tables' `(x × y) >> 8` does. Any other fixed-point `*` is now refused by name (Errata 88).
3. **Placeholder art**: `python3 -I -B scripts/plat_art.py` now also writes the scroller's sheets into `spikes/s4/assets/`. They are hero 96×16, walker 48×16, lift 24×8, flag 16×16 and level_tiles 80×8: four shades, each frame its own picture. scripts/test_plat_art.py checks that what is checked in matches the script.

The platformer's and Sokoban's ROMs are byte for byte what main's are: `cmp` against ROMs built by the same `ldh build` with main's four lowering files swapped back in. R7's two figures are unchanged: platformer coin8 10,490 M (59.8%) and Sokoban run600 7,337 M (41.8%), by `LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli python3 -I -B scripts/r7_figures.py WORKDIR [sokoban]`.

## Agreement

crates/ldh-oracle/tests/it/scroller_rom.rs plays each test's statements on the interpreter the way ldh-interp's harness plays them, and records the result as an input: the held set at each tick, plus the `set`s and the test body's writes as pokes. It then compares the built ROM with the interpreter under that input, every traced field at every tick. The tests' `expect`s are not judged there; `ldh test` judges them on the interpreter.

| test | ticks | what it drives | result |
|---|---|---|---|
| X1 | 85 | the dead zone | agrees (warm suite) |
| X2 (X7's script) | 842 | level 1 at full speed, five jumps, walkers and both lifts spawned into the band | agrees |
| X3 | 443 | a coin collected (`settile` through the `edits` log), 40 tiles right and back, and a death with its respawn `cut` | agrees |
| X4 | 955 | a walker despawned by distance and spawned again, then one squashed and spent | agrees |
| X5 | 607 | a death and respawn `cut`, then the hero set on a moving lift for 120 ticks | agrees |
| X6 | 341 | a death after the checkpoint, and the respawn `cut fade 16` with its camera jump | agrees |

Command: `LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli cargo test -p ldh-oracle --test it scroller_rom -- --include-ignored` (X2 to X6 are `prerelease_…`). All six agreed on their first run. The respawn cut did not trip the oracle's 10-frame boundary (plan.rs ▸ BOUNDARY_FRAMES), so the harness is unchanged.

## Figures

`LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli python3 -I -B scripts/r7_figures.py WORKDIR scroller` (default passes, at main 3720c27b plus this leaf). It builds the scroller and measures each tick of each script through crates/ldh/examples/tick_costs.rs, which is `ldh measure`'s own measurement with pokes. A tick that ran with the display off is listed apart, as the verb lists it. So is a tick that carries a `cut`'s between-ticks wait (below).

| scenario | gameplay worst (tick) | % frame | mean | ticks over the frame | apart: tick, M, why |
|---|---|---|---|---|---|
| x1-dead-zone | 14,440 (6) | 82.3% | 12,164 (69.3%) | 0 | 0: 11,424 (display off) |
| x2-run-level1 | **21,952 (602)** | **125.0%** | 13,512 (77.0%) | 65 | 0: 11,424 (display off) |
| x3-coin-back | 16,989 (52) | 96.8% | 9,218 (52.5%) | 0 | 0: 11,424 (display off); 167: 24,134 (a `cut`, its wait 19,709) |
| x4-despawn | 20,738 (215) | 118.1% | 12,526 (71.3%) | 24 | 0: 11,424 (display off) |
| x5-lift | 21,042 (485) | 119.9% | 11,771 (67.0%) | 32 | 0: 11,424 (display off); 401: 71,782 (a `cut`, its wait 66,663) |
| x6-respawn-cut | 20,521 (88) | 116.9% | 10,372 (59.1%) | 7 | 0: 11,424 (display off); 325: 31,675 (a `cut`, its wait 26,131) |

`ldh measure` itself, on the two key-only scripts, gives the same worst ticks: x1 14,440 M (82.3%) and x2 21,952 M (125.0%).

**A `cut`'s wait is charged to the tick that armed it.** The body, and the streamer's catch-up to the camera that the body moves, run between two ticks with the LCD off (Errata 84: `wTicks` does not advance there). So `ldh measure` adds them to the armed tick's figure. That tick began with the display on, so the verb gates it and would give W-TICK-OVERRAN for it. 06 ▸ Budgets exempts a tick because it runs where it cannot be seen, and this work runs with the display off. So the script lists these ticks apart, found by `CutBetween` in their profile, and gates the rest. **Whether the verb should exempt them too is a ruling for Ben**; until then, `ldh measure` gates them. Without that ruling the scroller's worst is x5's tick 401, 71,782 M (408.9%): 66,663 M of it is the wait, catching up 10 columns with the LCD off, about 3.8 frames.

> **Corrected 2026-11-19 (leaf `dSu4RZ`):** Ben ruled (rulings ▸ Hundred-fourth round 2) that the wait is exempt, and `ldh measure` now exempts it (06 ▸ Budgets, Revision 615): it takes `CutBetween`'s cycles out of the tick whose run carries them, gates that tick on its own cycles, and lists the wait apart (`cut_waits` in `--json`). scripts/r7_figures.py no longer looks for `CutBetween` in a profile; it reads the verb's own separation through tick_costs.rs, so x3's tick 167, x5's 401 and x6's 325 are gated on 4,434, 5,128 and 5,553 M (at main bf7ef06c, where each gameplay worst and display-off tick in the table above reads 9 M higher; same command), and the waits, 19,709, 66,663 and 26,131 M, are listed apart. This paragraph was also wrong about which tick carries the wait: not the tick that armed the cut but the one after it, since the arming tick's measured run ends at its counter write, before the next VBlank turns the LCD off and the body runs.

## Where the worst tick goes

x2's tick 602, 21,952 M, inclusive (the script's profile of that tick):

| part | M | share | inside it |
|---|---|---|---|
| the game's code (`TickScene`) | 11,837 | 54% | the hero's `control` 8,384: `platformer.step` 7,235 (`touch` 3,975, `move_y` 1,678, `move_x` 1,483); the scene's dead zone and HUD 1,459; a walker 1,084 |
| one streamed column (`StreamStep`) | 5,315 | 24% | `StreamColumn` 4,230, 17 one-tile queue entries at 130 M each (`QAppendTile` 2,209); `StreamGather` 640 |
| phase 6 | 1,934 | 9% | 13 sprite objects (`ObjActor` 1,345) |
| phase 5 | 1,862 | 8% | the spawn points: `PointsDespawn` 871, `PointsAdvance` 777 |
| the rest | ≈ 1,000 | 5% | VBlank, the text queue, the animation step |

Two things dominate:

- **Map lookups through a chosen `edits` map.** `touch` makes 17 `props_at` lookups. The scroller's map is `level()`, chosen from an array, and it keeps an `edits` log, so each lookup goes through the general `MapPropsAt`. That costs about 200 M a lookup (`MapCell` 1,649 and `MapPatch`, the log walk, 1,309 over the 17). The platformer's map is constant and has no log; its `touch` is 1,744 M in all, with no call (coin8's profile). Specializing the lookup for a scene's one map, and making the log patch cheaper, is the largest lever.
- **The streamer's column.** It costs 5.3k M every five or six ticks at 1.5 px a tick. Its 17 tiles go out as 17 one-byte queue entries (Errata 76), each at about 130 M through `QAppendTile`. One run-length entry per column would cut most of that, if the queue's format allows a vertical run.

Even the run's mean, 77% of the frame, is close to 85%. Closing the gap needs both levers and probably more. S7's hand-lowered floor for this scroller, without streaming, was 87.0% with levers 1 and 2 and the OAM tail clear (S7 finding), so the gate was already tight.
