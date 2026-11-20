# R7's scroller levers: 125% to 96.3% of the frame, under the ruled 100% gate (2026-11-19)

> **Updated 2026-11-19 (same leaf, second pass; rulings ▸ Hundred-sixth round):** Ben moved the scroller's gate from 85% to no gameplay tick over the frame (100%, 17,556 M), and allowed ldh-opt's fold to reassociate constant chains (06 Revision 610). With that fold and two runtime trims ([below](#the-cheap-levers-second-pass)) the worst gameplay tick is **16,909 M, 96.3%** (x2's tick 602), and no scenario has a tick over the frame, so **criterion ds6 as reworded passes**. The 85% figures and the "ruling for Ben" below are the first pass's, before that ruling. The platformer's figures improve with the fold (coin8 10,266 M, 58.5%); Sokoban's ROM is byte for byte main's.


Leaf `euQLVc`. **Three runtime levers take the scroller's (`spikes/s4/scroller.ldh`) worst gameplay tick on the built ROM from 21,961 M-cycles (125.1% of the 17,556 M frame) to 17,294 M (98.5%), x2's tick 602 both times. R7's gate for the scroller is 85%, 14,923 M (rulings ▸ Hundred-fourth round 1), so criterion ds6 still fails, by 2,371 M (13.5% of the frame). No scenario's worst tick overruns the frame any more (x2 had 65 such ticks). What is left is mostly the compiled game code itself, `std.platformer`'s step and the scene's scripts, about 6,200 M of x2's worst tick exclusive of the runtime; closing the rest is a ruling for Ben (below).** The ROM agrees with the interpreter on every case it did before, and the platformer's and Sokoban's ROMs are byte for byte main's.

## The levers

| lever | what changed | where |
|---|---|---|
| A | A streamed column's cells as six-byte `ColumnRec` records, charged 1 + E each as before, all reserved at once where the queue's room holds them, else one at a time | stream.asm, patterns.md Errata 89 |
| B | `props_at` on a program with `edits` maps as one routine: the descriptor found once, the log scanned only when it holds a cell | maps.asm, Errata 90 |
| C | The spawn points' two walks keep the state's pointer in HL instead of reloading and stepping it in WRAM | points.asm, Errata 91 |

No lowering, pass, language rule or interpreter changed. Each lever changes only how the ROM does what it did: the queue's charges, its split where the room ends and the tear are the interpreter's (stream_lines.rs) as before, and so are the map read and the points' order.

## Figures

Each row is `LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli python3 -I -B scripts/r7_figures.py WORKDIR scroller` (default passes) on the tree named: main bf7ef06c, then this leaf with only the lever's files changed (A alone is main's maps.asm and points.asm with this leaf's stream.asm). "Worst" is the gameplay worst, the ticks the script lists apart left out (display off; a `cut`'s between-ticks wait, which another leaf is ruling on).

| scenario | main | A | A + B | A + B + C | gate |
|---|---|---|---|---|---|
| x1-dead-zone | 14,449 (82.3%) | 14,449 (82.3%) | 13,395 (76.3%) | 13,177 (75.1%) | passes |
| x2-run-level1 | **21,961 (125.1%)** | 18,799 (107.1%) | 17,745 (101.1%) | **17,294 (98.5%)** | fails |
| x3-coin-back | 16,998 (96.8%) | 16,224 (92.4%) | 15,170 (86.4%) | 14,798 (84.3%) | passes |
| x4-despawn | 20,747 (118.2%) | 17,513 (99.8%) | 16,459 (93.8%) | 16,087 (91.6%) | fails |
| x5-lift | 21,051 (119.9%) | 17,296 (98.5%) | 16,242 (92.5%) | 15,870 (90.4%) | fails |
| x6-respawn-cut | 20,530 (116.9%) | 17,296 (98.5%) | 16,242 (92.5%) | 15,870 (90.4%) | fails |

Means, main then A + B + C: x2 13,523 (77.0%) to 12,224 (69.6%); x4 12,535 to 11,284; x5 11,783 to 10,718. Ticks over the frame: x2 65, x4 24, x5 32, x6 7 on main; none with A + B + C. Main's figures differ from project/2026-11-19-r7-scroller-figures.md's by 9 M (21,961 against 21,952), from commits since that leaf.

**x3's `cut` tick.** On main x3's tick 167, which carries the respawn `cut`'s wait, was the worst and listed apart (24,143 M). Lever A makes the streamer's catch-up inside that wait cheap enough that the tick is no longer x3's worst, so the script, which peels off a `cut` tick only while it is the worst, counts it as gameplay. That is conservative: it can only raise x3's figure, and x3 is under the gate. x5's cut tick 401 is still listed apart (51,506 M, its wait 46,757 against 66,663 on main).

**The other two programs.** The platformer and Sokoban have no streamed map, no `edits` map and no spawn points, so none of the three files' changed code is assembled into them: their ROMs built with this leaf are byte for byte the ROMs built with main's three files swapped back in (`cmp`). Their figures are unchanged: platformer coin8 10,490 M (59.8%) and Sokoban run600 7,337 M (41.8%), by the same script with no mode and with `sokoban`.

The cost of each lever's routine, from `crates/ldh-oracle/tests/it/r7_levers.rs`'s profiled ticks (gbcli's profiler, inclusive M):

| routine | before | after |
|---|---|---|
| StreamColumn, an 18-cell column | 4,370 (243 a cell) | under 18 × 70; x2's 17-cell column 988 |
| MapPropsAt, an `edits` map read through a handle, log empty | 182 a read | 137 a read (x2's 17 reads 2,329) |
| PointsDespawn + PointsAdvance, spawns.rs's 7 points | 2,186 (312 a point) | 1,755 (250 a point) |

## Where x2's worst tick goes now

x2's tick 602, 17,294 M (the script's profile; `crates/ldh/examples/tick_costs.rs` with the tick):

| part | M inclusive | inside it, exclusive |
|---|---|---|
| the game's code (`TickScene`) | 10,775 | `std.platformer`: `touch` 2,184, `move_y` 1,081, `move_x` 886, `control` 667; 17 `props_at` 2,329; the scene's every frame 359 and a walker 535 |
| one streamed column (`StreamStep`) | 2,073 | `StreamColumn` 869, `StreamGather` 536, the rest 668 |
| phase 6 | 1,934 | 13 sprite objects (`ObjActor` 1,171) |
| phase 5 | 1,483 | the spawn points' walks 1,269 |
| the rest | ≈ 1,000 | VBlank, the HUD's text (`TextQueue`, `TextU16`) |

The game code's exclusive cycles, about 6,200 M, are the largest part left, and they are the compiler's code quality rather than a runtime routine: values live in static WRAM frames and HRAM temporaries rather than registers, a chain of constant adds (`box_right`'s `+ box_x + box_w − 1`) is three 16-bit adds, and `touch`'s inner loop costs about 150 M an iteration around its `props_at` call, of which the call's own arguments are about 30. Candidates, none tried:

- **Reassociating constant adds** in ldh-opt's fold pass ((x + 2) + 12 − 1 as x + 13). The ROM's wrapped result is the same, but fold.rs keeps every op whose checked value would overflow in place (06 Revision 22), so this touches a pass's stated rule: about 200 M a tick by a count of the chains on the hot path, not measured.
- **Register allocation across a loop** for `std.platformer`'s three scans. This is the large one, perhaps 40% of their 2,700 M exclusive, and it is a compiler project, not a lever.
- **Smaller runtime trims**, about 400 M together: merging the first tile's add into `StreamGather`'s loop, a register-held `PtPast`/`PtAxis`, and a one-row cache in `MapPropsAt` for the reads `touch` makes along a row.

Even all three would leave x2 near 15,500 to 16,000 M (88% to 91%) by these estimates. S7's hand-lowered floor for this scroller without streaming was 87.0% (project/2026-11-19-r7-scroller-figures.md), so 85% with streaming needs code better than S7's hand lowering, or a different gate. **Whether to take on the compiler work, accept the gap, or move the gate is a ruling for Ben.**

## Agreement and tests

`LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli cargo test -p ldh-oracle --test it -- --include-ignored`: all 511 pass, among them scroller_rom.rs's X1 to X6, streamer.rs, spawns.rs, edits_maps.rs, and the platformer's, Sokoban's and Pong's cases. New in crates/ldh-oracle/tests/it/r7_levers.rs:

- three cost cases, each red on main: a streamed column's cells (4,370 M for 18 against a bound of 18 × 70), a `props_at` through a handle (728 M for 4 against 4 × 140), and the spawn points' walks (2,186 M for 7 against 7 × 270);
- an agreement case for `props_at` and `tile_at` through a handle on and off the map as the log fills, is cleared and refills, beside a map with no log (green on main; red with the fused routine's row compare removed);
- `prerelease_`: a column queued near the queue's end, which takes the one-at-a-time path (green on main; red with that path made to hang), and an `allow tear` scene's columns split across ticks (green on main).

## The cheap levers (second pass)

Rulings ▸ Hundred-sixth round: the gate is 100%; build the cheap levers named above and stop (register allocation and a leaner std.platformer are in project/backlog.md).

| lever | what changed | where |
|---|---|---|
| D | ldh-opt's fold reassociates two adjacent constant adds or subtracts of one type, `(t + 1) + 15 − 1` as `t + 15`, where the wrapped result is provably the same | fold.rs ▸ chain, 06 Revision 610 |
| E | `StreamGather` adds the map's first tile as it reads each cell, not in a second pass | stream.asm, Errata 92 |
| F | `PtAxis` reads the walk's entry pointer once and keeps the camera coordinate in HRAM | points.asm, Errata 92 |
| — | A one-row cache in `MapPropsAt`: **not built**. By count of x2's 17 reads, about as many miss as hit (`move_x`'s and the walkers' reads go down a column), and a miss's test and fill (about 56 M) costs more than a hit saves (about 40) | Errata 92 |

Worst gameplay tick, M (% of frame), by the same command as above, at main 090f75a8 (which holds levers A to C) and then with each lever added:

| scenario | main | + D | + D, E, F | gate (100%) |
|---|---|---|---|---|
| x1-dead-zone | 13,177 (75.1%) | 12,953 (73.8%) | 12,930 (73.7%) | passes |
| x2-run-level1 | **17,294 (98.5%)** | 17,070 (97.2%) | **16,909 (96.3%)** | passes |
| x3-coin-back | 14,798 (84.3%) | 14,574 (83.0%) | 14,551 (82.9%) | passes |
| x4-despawn | 16,087 (91.6%) | 15,863 (90.4%) | 15,725 (89.6%) | passes |
| x5-lift | 15,870 (90.4%) | 15,646 (89.1%) | 15,508 (88.3%) | passes |
| x6-respawn-cut | 15,870 (90.4%) | 15,646 (89.1%) | 15,508 (88.3%) | passes |

No scenario has a tick over the frame at any column. The `cut` waits are now listed apart by `ldh measure`'s own `cut_waits` (leaf cut61), as "before T": x5's is 45,591 M with E and F, against 46,757.

**The platformer** changes with D, since its `std.platformer` code has the same chains; its ROM is no longer main's bytes. Figures (`r7_figures.py WORKDIR`), main then with D, E, F: run-jump 9,116 to 8,892; stand 7,488 to 7,328; ceiling 9,190 to 8,966; coin8 10,490 (59.8%) to 10,266 (58.5%); goto 8,475 to 8,251. **Sokoban**'s ROM is byte for byte main's (`cmp`), run600 7,337 M (41.8%). E and F touch only code behind `IF DEF(STREAM)` or points.asm, which neither program assembles.

The routines' own costs, from crates/ldh-oracle/tests/it/r7_levers.rs's profiled ticks: `StreamGather`, 18 cells, 572 M to 457; `PointsDespawn` + `PointsAdvance` on spawns.rs's seven points, 1,755 M to 1,686 (312 a point on main before lever C, 241 now).

x2's tick 602 now: `TickScene` 10,551 M (`touch` 2,120 exclusive, `move_y` 985, `move_x` 822, `control` 667, 17 `props_at` 2,329), `StreamStep` 1,958 (`StreamColumn` 988, `StreamGather` 525), phase 6 1,934, phase 5 1,437. The tick has 647 M of headroom under the frame.

Tests: crates/ldh-lower/tests/it/opt_fold_chains.rs (the chain folds, red on main; an exhaustive check over `u8` and `i8` and a sampled one over `i16` that the combined constant gives the two ops' wrapped result past an overflowing intermediate; chains that must stay: two widths, a saturating op first or last, a checked cast between, a destination overlapping the first op's, green on main as guards); r7_levers.rs's gather cost (572 M against a bound of 500, red on main) and the points walks' bound tightened to 7 × 245 (1,755 on main before E and F, red).
