# scripts/

Analysis and prototype tooling, in Python and shell. It is not the toolchain, which is the Cargo workspace at the repo root. Check here before writing a new script. Each `test_<name>.py` tests the script it names, and the pre-commit gate runs them all.

## The gate and the suite

- `hooks/pre-commit`: the whole pre-commit gate (fmt, clippy, every Rust and Python suite). Install it with `git config core.hooksPath scripts/hooks`.
- `pre-release.sh`: the tests too slow for the gate (named `prerelease_…`): the result probes run in parallel, then the timing probes (`prerelease_timing_…`) one at a time.
- `suite_times.py`: the warm test suite's time by binary and by test.
- `file_lengths.py`: the source files past 500 lines, which the gate warns about, and the exemptions declared with `// file-length: exempt (why)`.
- `question_refs.py`: checks design part 11's question numbers across the open and answered files (each in exactly one, the open file holding no stubs) and every anchored link into them.

## Fixtures

- `freeze_fixtures.py`: rewrites fixtures/ from the spikes and the design parts' `ldh` blocks ([fixtures/README.md](../fixtures/README.md)).

## Surveys of the checker and the backend

- `corpus_survey.sh`: every diagnostic `ldh check` gives on the corpus programs, to diff before and after a checker change.
- `mixed_arith_survey.py`: every arithmetic site in the corpus, std, help examples and design blocks by operand types and 04 §6 row (through `crates/ldh-check/examples/mixed_arith.rs`).
- `core_rules_survey.py`: the sites design part 12's new refusals could reach over the corpus (non-bool conditions, `if` operands of two types, values wider than their place, literal-only events, Unknown-typed expressions), through `crates/ldh-check/examples/core_rules_survey.rs`.
- `narrowing_survey.py`: every test of an optional against `none` whose block or continuation reads through it, across the tests, corpus, std, design blocks and help (rulings ▸ Seventy-sixth round 1's rewrite; a text heuristic that over-approximates).
- `untyped_survey.py`: the programs the checker accepts that have no typed AST (an elaborator defect), so cannot run, over the corpus, std, help, design blocks, fixtures/parse and every program ldh-interp's tests check, grouped by the elaborator's reason and classed, through `crates/ldh-check/examples/untyped_survey.rs`.
- `build_survey.py`: the backend's named refusals ranked by the programs that meet each first, over untyped_survey.py's inputs plus ldh-interp's typed test programs (no gbcli), through `crates/ldh-lower/examples/build_survey.rs`.

## Performance

- `r7_figures.py`: R7's compiled figures for the platformer (and, with `sokoban`, Sokoban's level 3) under S7's scenarios, and with `scroller` the scroller under its tests' key scripts, through `ldh build`, `ldh measure` and `crates/ldh/examples/tick_costs.rs` (`ldh measure`'s measurement with pokes, and a profile of one tick); `--passes LIST` builds with chosen ldh-opt passes (`none` for the lowering's own code).
- `s7_reference.py`: spike S7's whole tick and busiest frame for chosen scenarios on today's tree, through `spikes/s7/s7.py`, the figures `ldh measure`'s cross-check compares with.
- `s8_timing.sh`: spike S8's release-build timings of `ldh check` on the S4 corpus and a 600-tick `ldh test` on `spikes/s8/rpg.ldh`.
- `tokcount.py`: token sizes of notation files.

## Sound

- `sound_periods.py` and `sound_periods_compare.py`: std.sound's period table, and its differences from hUGEDriver's.
- `wav_highpass.py`: applies the Game Boy's output high-pass filter (SameBoy's accurate model) to a WAV gbcli rendered, since gbcli renders with the filter off.
- `music_s12_compare.py`: the music app on the interpreter against spike S12's ROM by behavior: plays S12's song in through the creature view, presses the same buttons on the same steps on both, and compares which steps start which notes on which voices (needs gbcli built beside the repo).

## Art

- `creature_art.py`: the music app's creature sheets in `examples/music/art/`, written from scratch text grids, checked (four shades, whole frames) and drawn as a contact sheet; `assemble` writes the per-family sheets the music app's sprites read into `crates/ldh-interp/tests/it/music_app/art/`, and `test_creature_art.py` fails when they fall behind the art. `test_creature_editor.py` tests `examples/music/art/editor.html`'s pure functions.
- `plat_art.py`: the platformer's placeholder sprite and tile art in `fixtures/programs/assets/`, and the scroller's in `spikes/s4/assets/`.

## Models of std and the hardware

- `sprite_cycle_sim.py` and `sprite_cycle_search.py`: the sprites-cycle order rule's simulator and search.
- `racer_tables_model.py`: a model of std.racer's table arithmetic.
