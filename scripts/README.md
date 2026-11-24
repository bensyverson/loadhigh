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

## Performance

- `r7_figures.py`: R7's compiled figures for the platformer (and, with `sokoban`, Sokoban's level 3) under S7's scenarios, and with `scroller` the scroller under its tests' key scripts, through `ldh build`, `ldh measure` and `crates/ldh/examples/tick_costs.rs` (`ldh measure`'s measurement with pokes, and a profile of one tick); `--passes LIST` builds with chosen ldh-opt passes (`none` for the lowering's own code).
- `s8_timing.sh`: spike S8's release-build timings of `ldh check` on the S4 corpus and a 600-tick `ldh test` on `examples/rpg/rpg.ldh`.
- `default_chain.py`: writes a game whose record defaults nest `n` deep, each also calling a task, `fn` or proc (or reading a `var` declared last, `late`, or first, `early`), with a `var` of each record, to time `ldh check`'s start walks on it (review rv252 F4, leaf `McuF5a`; the probes are `crates/ldh-check/tests/it/default_chain.rs`).
- `tokcount.py`: token sizes of notation files.

## Sound

- `sound_periods.py` and `sound_periods_compare.py`: std.sound's period table, and its differences from hUGEDriver's.
- `wav_highpass.py`: applies the Game Boy's output high-pass filter (SameBoy's accurate model) to a WAV gbcli rendered, since gbcli renders with the filter off.
- `wav_probe.py`: measures a wave-channel reload's buzz in a WAV: the share of the signal's amplitude envelope on the reload rate and its first harmonics (a Hann-windowed Goertzel, in dB), beside the raw spectrum's share and the largest sample step near a reload boundary. A steady tone reads as no buzz; a gap, click or phase jump at each reload does not. Calibrated on a static 32-sample table, where the raw share is 0 dB and the envelope share is the floor. Tests in `test_wav_probe.py`.
- `fm_instruments.py`: renders integer-math FM + ADSR instruments (pad, lead, bell, pluck, bass) at 8 kHz, cut to the wave channel's 4 bits three ways (round, dither, error feedback), to WAVs in `local/fm/` with a 16-bit before-the-cut file beside each; prints the quantization SNR and a guessed per-sample cycle cost. A listening prototype for [leaf `RHSMqp`](../project/backlog.md); it also renders a looped pad (attack and decay, one exactly repeating 8,192-sample slice, release; stored size and bake cycles against an unlooped render), at 8 and 4 kHz, and shift demos (-12 to +12 semitones) with a zero-order hold at the wave voice's register grid. `--pack PATH` writes a chord as the S17 ROM streams it: a 16-byte header naming the prefix, slice and tail in samples, then two 4-bit levels a byte (`pack_file`/`unpack_header`). Nothing here ran on a Game Boy.

## Art

- `adventure_fonts.py`: the adventure's two fonts in `examples/adventure/assets/fonts/`, imported from Misaki's BDF through `gbcli font import` with each font's character list; the fixed one's Latin is keyed from Misaki's full-width forms, and its menu cursor drawn. `test_adventure_fonts.py` fails when a font holds anything but its list.
- `creature_art.py`: the music app's creature sheets in `examples/music/art/`, written from scratch text grids, checked (four shades, whole frames) and drawn as a contact sheet; `assemble` writes the per-family sheets the music app's sprites read into `crates/ldh-interp/tests/it/music_app/art/`, and `test_creature_art.py` fails when they fall behind the art. `test_creature_editor.py` tests `examples/music/art/editor.html`'s pure functions.
- `plat_art.py`: the platformer's placeholder sprite and tile art in `fixtures/programs/assets/`, and each example game's in `examples/<game>/assets/` (the RPG's hero, world tiles and three 48x48 foe portraits included).

## Models of std and the hardware

- `sprite_cycle_sim.py` and `sprite_cycle_search.py`: the sprites-cycle order rule's simulator and search.
- `racer_tables_model.py`: a model of std.racer's table arithmetic.
