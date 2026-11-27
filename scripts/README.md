# scripts/

Analysis and prototype tooling, in Python and shell. It is not the toolchain, which is the Cargo workspace at the repo root. Check here before writing a new script. Each `test_<name>.py` tests the script it names, and the pre-commit gate runs them all.

## The gate and the suite

- `hooks/pre-commit`: the whole pre-commit gate (fmt, clippy, every Rust and Python suite). Install it with `git config core.hooksPath scripts/hooks`.
- `help_std_goldens.sh`: rewrites the `ldh help std` goldens (`std.txt`, `std-<module>.txt`, `error-unknown-std-module.txt` under `crates/ldh-help/tests/golden/`) from the embedded std sources; run it after std or `crates/ldh-help/text/std/` changes and read the diff.
- `pre-release.sh`: the tests too slow for the gate (named `prerelease_…`): one build, then one `cargo test -p <crate>` per crate with such a test, in two phases (the light crates at once, then the two gbcli-heavy crates together alone, so `ldh test`'s and gbcli's 60 s wall guards hold — all nine at once fail their own guards on an 18-CPU machine), then the timing probes (`prerelease_timing_…`) one at a time. Re-execs under `sh` when zsh runs it, since zsh does not split the crate list.
- `suite_times.py`: the warm test suite's time by binary and by test.
- `file_lengths.py`: the source files past 500 lines, which the gate warns about, and the exemptions declared with `// file-length: exempt (why)`.
- `question_refs.py`: checks design part 11's question numbers across the open and answered files (each in exactly one, the open file holding no stubs) and every anchored link into them.

## Fixtures

- `freeze_fixtures.py`: rewrites fixtures/parse/design from the design parts' `ldh` blocks and copies the four example games into fixtures/parse/s4; the other sets are static ([fixtures/README.md](../fixtures/README.md)).
- `plat_hazard_refreeze.py`: moved the platformer traces' hazard flag from the kernel's `body.hurt` to the hero's own `hurt` (2026-11-22, the kernel audit's P2 (a)); run again, it changes nothing ([fixtures/README.md](../fixtures/README.md) ▸ traces/).

## Surveys of the checker and the backend

- `corpus_survey.sh`: every diagnostic `ldh check` gives on the corpus programs, to diff before and after a checker change.
- `mixed_arith_survey.py`: every arithmetic site in the corpus, std, help examples and design blocks by operand types and 04 §6 row (through `crates/ldh-check/examples/mixed_arith.rs`).
- `core_rules_survey.py`: the sites design part 12's new refusals could reach over the corpus (non-bool conditions, `if` operands of two types, values wider than their place, literal-only events, Unknown-typed expressions), through `crates/ldh-check/examples/core_rules_survey.rs`.
- `narrowing_survey.py`: every test of an optional against `none` whose block or continuation reads through it, across the tests, corpus, std, design blocks and help (rulings ▸ Seventy-sixth round 1's rewrite; a text heuristic that over-approximates).
- `untyped_survey.py`: the programs the checker accepts that have no typed AST (an elaborator defect), so cannot run, over the corpus, std, help, design blocks, fixtures/parse and every program ldh-interp's tests check, grouped by the elaborator's reason and classed, through `crates/ldh-check/examples/untyped_survey.rs`.
- `build_survey.py`: the backend's named refusals ranked by the programs that meet each first, over untyped_survey.py's inputs plus ldh-interp's typed test programs (no gbcli), through `crates/ldh-lower/examples/build_survey.rs`.
- `jump_pairs.py`: static jumps in an emitted assembly's compiled code (`jump_pairs.py ASM`, ASM from `cargo run -q -p ldh --example emit_asm -- GAME`): the `jp`s, the `jr`s to a label and the `@`-relative ones, and each `jp cc, A` / `jp B` pair by shape (A next or elsewhere, `jp B` labeled or not), the census behind step 4.5's layout (leaf Y0tol5).
- `track_fuzz.py`: a differential fuzz of ldh-gb's register tracker (`track_fuzz.py SEED COUNT [SWITCHES]`): random bank-1 sections with loops (nested, counted in bytes of their own), forward branches, layout-only back jumps, `@+3` skips, A1 and pointer prologues and `inc hl`, `jp cc, A` / `jp B` pairs with A next or out of line, and chains of jumps (a conditional link now and then), byte copies between two pointers, reads and writes of D and E and through `[de]`, and `push`/`pop` pairs with F1's `pop hl` / `push hl` (step 4.6a, leaf apJsSU), run before and after the tracker and the jump rewrites (through `crates/ldh/examples/track_probe.rs`, which takes their switches) on a small SM83 model from the same random state. A hard mismatch (memory outside the stack's page, B to L, or a stack pointer not back where it began at the return) fails it; a soft one (A or the flags at the end) is the generator reading what the lowering promises dead at an LIR block's label. It prints how many outputs read through `[de]` (`held`). SWITCHES is `default`, `off`, `all`, or a comma list, from the default when it starts with `default` (`default,hold-de`). Ported from the tracker reviewer's scratch fuzzer (leaf g1BPEM).
- `oracle_code_lines.py` (with `oracle_code_lines.patch`): freezes the code lines the oracle corpus emits, one per shape, as `crates/ldh/tests/it/data/oracle-code-lines.txt`, the fixture of the typed SM83 parse's round trip (ldh-gb `sm83`; ldh `tests/it/sm83_corpus.rs`). The oracle's programs are inline in its tests, so the patch makes ldh-gb dump what it emits while the whole suite runs; the script's docstring has the steps.

## Performance

- `r7_figures.py`: R7's compiled figures for the platformer (and, with `sokoban`, Sokoban's level 3) under S7's scenarios, and with `scroller` the scroller under its tests' key scripts, through `ldh build`, `ldh measure` and `crates/ldh/examples/tick_costs.rs` (`ldh measure`'s measurement with pokes, and a profile of one tick); `--passes LIST` builds with chosen ldh-opt passes (`none` for the lowering's own code).
- `rom_ticks.py`: a built ROM's tick costs by gbcli (`ticks [--from F] [--series]`: each tick's M-cycles over 300 frames, the mean, median, p90 and worst, and how many pass the frame), the frames and ticks a counted thing takes (`steps ROM vars.clock.at`: the music app's step), and a profile by declaration (`profile ROM TICKS [--frames N] [--from F]`; one tick's is `TICKS 1 --frames 1 --from F`, and `ticks --worst K` names the worst ticks' frames for it); on the music app (leaf `dxb8Ne`, [project/2026-11-26-music-tick-cost.md](../project/2026-11-26-music-tick-cost.md)).
- `tick_shapes.py`: one tick's M-cycles instruction by instruction (gbcli `serve` steps, the placed code read from the ROM by `sm83_disasm.py`), by routine with callees and by code shape (pointer prologues, temporaries, argument passing, trampolines, jumps, …), with the counts behind step 4's candidates (`tick_candidates.py`); a frame-counted tick (`--from F --frames N`) or a counted one driven as `ldh measure` drives it (`--tick T --input INPUT.json`, r7_figures' inputs). `rom_shapes.py ROM…` counts the same shapes as sites in a ROM's compiled code. Leaf `a4wpra`, [project/2026-11-27-typed-backend-design.md](../project/2026-11-27-typed-backend-design.md) ▸ Step 4: where the tick goes.
- `hold_de_model.py TRACE.json`: on a `tick_shapes.py --json` trace, what holding a second pointer in DE would save, per call-free stretch: the best pointer cell's re-prologues as A1s from DE and its byte copies through `[de]`, less push, load and pop. A replay of the run that ran. Leaf `UUXfDd`, the design note ▸ Step 4.6.
- `hold_pairs_model.py TRACE.json [--regs bc|bcde] [--strict] [--straight]`: on the same trace, what holding frame bytes and temporaries in B and C (or B to E, at 7 M a stretch for D and E) would save, assigned greedily pair by pair where the original code leaves the register untouched; `--strict` without a contract that B and C are dead at an exit, `--straight` without pairs across a taken jump. Leaf `UUXfDd`, ▸ Step 4.6.
- `shift_model.py TRACE.json`: on the same trace, the runs of shifts on `[hl]` and what the shifts alone would cost on registers. Leaf `UUXfDd`, ▸ Step 4.6 ▸ Leaves.
- `reg_census.py ASM…`: on `emit_asm` output, the instruction shapes that name B, C, D or E in the compiled bank-1 sections, and the routine sections that touch D or E. Leaf `UUXfDd`, ▸ Step 4.6 ▸ What B, C, D and E hold today. `test_hold_models.py` tests these four.
- `music_song.py`: a copy of the music app whose default song has a note every E0..E3 steps in its four rows (`music_song.py DIR [E0 E1 E2 E3] [--no-draw]`; `--no-draw` takes out the Stage's `paint_some()`), for `rom_ticks.py` to measure a tick that starts notes (leaf `nWdjSb`, the same project doc).
- `s8_timing.sh`: spike S8's release-build timings of `ldh check` on the S4 corpus and a 600-tick `ldh test` on `examples/rpg/rpg.ldh`.
- `default_chain.py`: writes a game whose record defaults nest `n` deep, each also calling a task, `fn` or proc (or reading a `var` declared last, `late`, or first, `early`), with a `var` of each record, to time `ldh check`'s start walks on it (review rv252 F4, leaf `McuF5a`; the probes are `crates/ldh-check/tests/it/default_chain.rs`).
- `tokcount.py`: token sizes of notation files.

## Sound

- `sound_periods.py` and `sound_periods_compare.py`: std.sound's period table, and its differences from hUGEDriver's.

## Art

- `adventure_fonts.py`: the adventure's two fonts in `examples/adventure/assets/fonts/`, imported from Misaki's BDF through `gbcli font import` with each font's character list; the fixed one's Latin is keyed from Misaki's full-width forms, and its menu cursor drawn. `test_adventure_fonts.py` fails when a font holds anything but its list.
- `creature_art.py`: the music app's creature sheets in `examples/music/art/`, written from scratch text grids, checked (four shades, whole frames) and drawn as a contact sheet; `assemble` writes the per-family sheets the music app's sprites read into `crates/ldh-interp/tests/it/music_app/art/`, and `test_creature_art.py` fails when they fall behind the art. `test_creature_editor.py` tests `examples/music/art/editor.html`'s pure functions.
- `music_fonts.py` (with `ttf_raster.py`, a standard-library TrueType rasterizer): the music app's fonts in `examples/music/fonts/` from the mockup's Google Fonts, at the mockup's sizes: Tiny5 as `labels.yaff`, Pixelify and Jersey as tile-art PNG sheets (taller than a `.yaff`'s 8 rows). `test_music_fonts.py` tests both.
- `music_ui.py`: the music app's background tiles, the starting map and the tables its drawing indexes them by, from the mockup's rules and `examples/music/fonts/`: `write DIR` writes `DIR/art/ui.pixels` and `DIR/ui.ldh` (into `crates/ldh-interp/tests/it/music_app/`), `check DIR` fails when they are behind, `count` prints each group's tiles against the 230 the scene has beside the program's glyphs. `sync_music_block.py` copies `music.ldh`'s program into design part 05's block, which `the_program_is_05s_block` holds the same (`--check` fails when it is behind); run `freeze_fixtures.py syntax` after. `test_music_ui.py` tests both.
- `music_screens.py`: the same for the music app's other three screens, each a scene with a tileset of its own: `write DIR` writes `DIR/art/{pick,flair,opts}.pixels` and `DIR/{pick,flair,opts}.ldh` (the tileset, its starting map and the tables `screens.ldh` indexes it by) from the mockup, the real creatures' chooser pictures in `examples/music/art/`, the hat and trick icons it draws and the fonts; `check DIR` fails when they are behind, `count` prints each tileset's tiles against the 255 a scene holds. `test_music_screens.py` tests it.
- `plat_art.py`: the platformer's placeholder sprite and tile art in `fixtures/programs/assets/`, and each example game's in `examples/<game>/assets/` (the RPG's hero, world tiles and three 48x48 foe portraits included).

## Models of std and the hardware

- `sprite_cycle_sim.py` and `sprite_cycle_search.py`: the sprites-cycle order rule's simulator and search.
- `racer_tables_model.py`: a model of std.racer's table arithmetic.
