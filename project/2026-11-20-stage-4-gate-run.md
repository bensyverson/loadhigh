# Stage 4 gate run (2026-11-20, sixty-ninth session)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them. The S4 games moved: Pong, the platformer, Sokoban and the scroller to `examples/<game>/<game>.ldh`, the other eight to `fixtures/parse/s4/` only.

Leaf `Z7K7GL`. The gate: `ldh test --on both` passes for Pong, the platformer, Sokoban, the scroller and the music app; R7's figures re-measured and recorded; the stage's commits reviewed.

## Result

**The five programs pass on both executors**, 42 tests in all, with nothing diverged, skipped, rom-only or errored. **R7 holds:** the platformer's worst gameplay tick is 59.0% of the frame (coin8), under the 60% gate. **Two commits of this session are not yet reviewed**, so the gate's third criterion is open (▸ Review).

| Program | Tests on both | Pass | Wall |
|---|---|---|---|
| spikes/s4/pong.ldh | 7 | 7 | about 1 s |
| spikes/s4/platformer.ldh | 8 | 8 | 2 s |
| spikes/s4/sokoban.ldh | 6 | 6 | 1 s |
| spikes/s4/scroller.ldh | 7 | 7 | 9 s |
| crates/ldh-interp/tests/it/music_app/music.ldh | 14 | 14 | 11 s |

Tree: main at e65b36a0, clean but for the job log. Command, per program: `LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli target/debug/ldh test --on both <program>` after `cargo build -q -p ldh`; the script was a scratch zsh loop over the five, output in `target/gate-s69.log` (not committed). `fixtures/programs/pong.ldh`, the plan's name for Pong, has no `test` blocks and so passes vacuously (0 tests); `spikes/s4/pong.ldh` is the copy with tests. The scroller prints one W-CAMERA-CLAMPED warning, as before.

## R7

`LDH_GBCLI=… python3 -I scripts/r7_figures.py target/r7-s69` (report in `target/gate-s69.log`, JSON in `target/r7-s69/r7-figures.json`):

| Scenario | Gameplay worst (tick) | % frame | Mean | Ticks over the frame |
|---|---|---|---|---|
| run-jump | 8,978 (35) | 51.1% | 6,323 (36.0%) | 0 |
| stand | 7,420 (293) | 42.3% | 6,677 (38.0%) | 0 |
| ceiling | 9,052 (28) | 51.6% | 6,399 (36.4%) | 0 |
| coin8 | 10,364 (8) | 59.0% | 6,375 (36.3%) | 0 |
| goto | 8,343 (31) | 47.5% | 5,487 (31.3%) | 0 |

Unchanged from handoff 62 (59.0%). None of this session's backend changes touches the platformer's hot path: the VBlank rework and the sound handoff are under `RASTER` and sound-with-effects, which the platformer does not use (its `sfx` are names only).

## Review

Reviewed this session: rv194 (0380822c, feaf276e), rv195 (d46532a5, b21be672, 71f550d2), rv196 (ade8f6b8, 928e4749); their findings are fixed and committed. **Not yet reviewed:** 405SNj's placement helper (pl69, the commit "Keeps every WRAM placement off $D000 in one helper…") and EtzuIG's sound handoff (snd69, "Keeps SoundPublish's latch copy interrupts-on…"). Both passed the gate's suite and their probes; a review of the two closes the gate's last criterion. Open beside it and not a gate item: `nm5d5K` (MainLoop's and QBlock's interrupts-off windows exceed the shortest band HBlank by 2 to 3 M on lines with nine or ten objects).
