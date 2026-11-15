# Fixtures

The spikes' outputs, frozen as data the Rust crates must reproduce (rulings ▸ Twentieth round 2; [edition-1 plan](../project/2026-11-09-edition-1-plan.md) ▸ build order 1). Everything here is data: no Python is called from Rust. `crates/ldh/tests/fixtures.rs` checks that each set is present, non-empty and well-formed, and that `MANIFEST.json` agrees with what is on disk; each crate adds the assertions about what it computes (parse, diagnose, interpret) once it exists.

First frozen on 2026-11-09 from base commit `90e5964`. `parse/s4/`, `parse/design/` and `traces/` are written by one command, run from the repo root with plain `python3` (no third-party packages):

```
python3 -B -I scripts/freeze_fixtures.py          # all sets
python3 -B -I scripts/freeze_fixtures.py syntax   # parse/s4/ and parse/design/ only
python3 -B -I scripts/freeze_fixtures.py traces   # traces/ only
```

Each run deletes the set's directory and writes it afresh, so a moved design block leaves no stale file. Re-run it after any change to a design part's `ldh` blocks (or anything above one, since a block is named by its line), the S4 corpus, or the S2 interpreter, and review the diff: a changed fixture is a changed expectation. `scripts/test_freeze_fixtures.py` ▸ `DesignFixturesAreCurrent`, in the gate, fails while `parse/design/` differs from the design parts.

**Static sets.** `parse/checker/`, `diagnostics/checker/` and `diagnostics/s6/` are not rewritten by any command. The first two were recorded from the Lark grammar checker's test suites (`scripts/ldh.lark`, `scripts/ldh_grammar_check.py`, `scripts/test_ldh_grammar_*.py`), and `diagnostics/s6/`'s `checker_message` is that checker's output; the checker and its suites were retired on 2026-11-12 (rulings ▸ Fifty-seventh round 1), when ldh-syntax became the only grammar, so these sets are frozen data from then on: edit a case by hand if an expectation changes, and keep `MANIFEST.json`'s counts in step (`crates/ldh/tests/it/fixtures.rs` checks them). The descriptions of how they were made, below, are history; the sets are as they stood at commit `e1483fa`, the last with the checker.

**Counts live in [`MANIFEST.json`](MANIFEST.json)**, which the extractor writes (its `parse` and `traces` sections; `diagnostics` is static with its sets): programs per parse set; per diagnostic set, how many cases assert a code, a full position, a line only or no position, with the stems of each kind; each trace's ticks, the spike's own length, its size in bytes, its ROM and whether that ROM agrees; and the numeric vectors by kind. This README carries no counts, so a re-run leaves nothing to edit by hand.

## parse/ — programs that must parse

One `.ldh` per program. The freeze writes `s4/` and `design/` without parsing them, then runs `cargo test -p ldh-syntax --test it fixtures::every_parse_program_parses_and_reprints_byte_for_byte`, which parses and reprints every program under `parse/`; if a program fails, its test output is printed and the run exits 1 (before 2026-11-12 the Lark checker vetted each one and left a failing one out).

| set | source |
|---|---|
| `parse/s4/` | `spikes/s4/*.ldh`, the S4 corpus, byte for byte |
| `parse/design/` | every fenced `ldh` block in `project/design/*.md`, dedented to its fence; named `<part>.L<line>`, the Markdown line of the block's first code line |
| `parse/checker/` | static: every `check_code` input in the retired `scripts/test_ldh_grammar_*.py` that its test expected to pass; named as below |

These only parse: S4's programs are also meant to check clean (plan ▸ `ldh check`), the design blocks are fragments that may not.

## diagnostics/ — programs that must fail

One `.ldh` per case, with a `.json` sidecar of the same stem holding what it must produce.

### diagnostics/checker/

Static since 2026-11-12. Every `check_code` input in the retired `scripts/test_ldh_grammar_*.py` (a case's `source` names its file) that its test expected to fail. The extractor ran those suites with `check_code` wrapped and recorded exactly what each test asserted about the message it got. A stem is `<TestClass>.<test name without test_>`, with `.1`, `.2` … when one test made several calls.

```json
{
  "source": "scripts/test_ldh_grammar_check.py",
  "test": "FourteenthRound.test_a_call_named_hud_in_a_scene_body_is_refused_by_name",
  "code": "D-RESERVED-NAME",
  "line": 2,
  "column": 3,
  "contains": ["`hud`"],
  "lacks": [],
  "checker_message": "2:3: D-RESERVED-NAME: `hud` is a reserved word (…); rename it"
}
```

- `code`: the `D-` code the test asserted, or null when it asserted none (a test such as `self.bad("pool s: Shot[MAX + 1]\n")` asserts only that the input fails; the checker names such an error D-SYNTAX since rulings ▸ Twenty-third round 4, but the case does not assert it). `MANIFEST.json` ▸ `diagnostics.checker.no_code_cases` lists them.
- `line`, `column`: the position the test asserted, 1-based, or null. Many tests assert no position (`no_position_cases`), and some assert the line only, as `err.startswith("2:")` does (`line_only_cases`), so their `column` is null.
- `contains`, `lacks`: the other substrings the test asserted present or absent. Some cases assert the Lark checker's own wording (``unexpected `win` ``) or a message fragment (`asm p has two gb bodies`) and no code; a Rust checker reproduces their meaning, not necessarily their text, which is 08's to fix.
- `checker_message`: what the retired `ldh_grammar_check.py` printed, for reference only. It is not asserted, and a Rust crate is not expected to match it.

### diagnostics/s6/

`spikes/s6/errors/*.ldh`, each with the finding [`spikes/s6/diagnostics.md`](../spikes/s6/diagnostics.md) ▸ The ten programs, rendered gives it: `code`, `line`, `column`, `item` (the enclosing item), `message`, `remedy`, and `fix` (`ldh fix`'s edit as rendered there, or null), plus `checker_message`, what the retired `ldh_grammar_check.py` said of the file, null for a file that parses (its error is a type or effect error no Python tool checks). `MANIFEST.json` ▸ `diagnostics.s6` names the files that parse and those whose checker message carries the expected code; the others fail with D-SYNTAX where S6 expects a coded recovery. [`spikes/s6/errors/KEY.md`](../spikes/s6/errors/KEY.md) has the expected fixes.

## traces/ — the interpreter's traces

One directory per case, from `spikes/s2/interp.py` at base, which includes the Nineteenth round's suspension semantics (commit `f27ec7f`). Run with its defaults written out, `--order decl --rng design`. The cases are the `TRACES` table in `scripts/freeze_fixtures.py`: Pong under each of its key scripts, the platformer under each of its three, and the DAS, event, R13 and R19 order cases.

| file | holds |
|---|---|
| `case.json` | `kind: "trace"`, `program` and `script` (names in `spikes/s2/programs.py`), `ticks` frozen, `spike_ticks` (the spike's own run), `command` (the interp.py call that wrote the trace), `rom` (the ROM the spike compared it with), `rom_agrees`, and where that is false `rom_disagrees`, why |
| `input.json` | the key script and pokes as data: `keys` lists `[tick, [buttons held]]` at each tick whose held set differs from the tick before (nothing is held before tick 0); `pokes` lists `[tick, [[path, raw value], …]]`, applied before that tick's phase 1 |
| `layout.json` | the ROM-side map the oracle reads ([`spikes/s2/trace.md`](../spikes/s2/trace.md) ▸ Layout file): `spikes/s2/layout/<program>.json`, or for Pong `spikes/s1/layout.json` adapted by `spikes/s2/s1layout.py` |
| `trace.jsonl` | one record per tick, record k the state after tick k − 1 ([trace.md](../spikes/s2/trace.md) ▸ Record) |

**Why prefixes.** The Pong and platformer traces at the spike's full length would put tens of megabytes in the repo, so each is frozen as a prefix of the full run (checked byte for byte on 2026-11-09), cut where the coverage the spike counts (`pong_oracle.coverage`, `plat_oracle.coverage`) stops growing in kind: `pong-score` keeps one whole cycle (serves, both P6/P7 pokes in `wait until`, a point each way, YOU WIN, back to Title); `pong-rally` one track-then-let-go cycle (rally hits, the speed-ups, CPU points); `pong-idle` reaches a CPU win and the return to Title; `pong-mash` has paddle moves both ways and rally hits, `pong-track` the sweeping player. The platformer's prefixes are its first cycle: `plat-run` has jumps, coins, a hazard death, a stomp and a walker's kill; `plat-exit` the exit bot's door opening and win, and the hero killed by a walker; `plat-mash` hazard and walker deaths, a GameOver and a restart. Lengthen a case by editing `TRACES`.

**The platformer's ROM agrees again, since 2026-11-14 (leaf `Hn3eEA`).** S7's ROM was re-lowered from Errata 6 on 2026-11-09 (leaf HwXQiq), and `python3 -I -B spikes/s2/plat_oracle.py WORKDIR` then reported 0/0/0 divergences for `plat-run`, `plat-exit` and `plat-mash` against it. On 2026-11-14 (leaf `u6V1iY`, rulings ▸ Eighty-second round 7, [question 436](../project/design/11-open-questions.md)) `spikes/s2/interp.py`'s animation counter was changed to follow 04 §7 ▸ Animation as ruled: a different animation restarts the cycle, a frozen actor's counter stops, and it wraps at the cycle's length. The three traces were frozen again from it, which changed only actors' `frame` fields, and for a day `rom_agrees` was false for them, since S7's `DrawActor16` still ran the old counter (never reset, stepping for frozen actors, a u8): through gbcli the interpreter and S7's ROM agreed in every compared field but `frame`, at 108, 34 and 21 actor-ticks (leaf `9FCEhg`). Leaf `Hn3eEA` lowered the ruled counter into `spikes/s7/rom/plat` alone: its `PlatDraw16` steps the counter (wrapping at 16, the cycle of two frames every 8 ticks) only while the actor is visible, plays an animation and no suspension is active (the level scene is the program's only issuer), then draws through rt7.inc's `DrawActor16Box`, the draw half of `DrawActor16` given its own entry; and the `anim` stores in `Animate` and `WalkMain` restart the cycle when the animation differs. The scroll and sokoban ROMs keep `DrawActor16`'s counter and build byte for byte as before. ldh-oracle now finds the three cases agreeing with the ROM in every compared field (`crates/ldh-oracle/tests/it/plat_roms.rs`), `freeze_fixtures.py` ▸ `TRACES` lists them `rom_agrees` true (a re-freeze changed only their `case.json` and `MANIFEST.json`'s flags), and `plat_oracle.py` reports 0/0/0 again. The calibration mutant `plat-cal-anim` runs S7's old counter (`anim_s7`) and is caught as a divergence.

**How the interpreter is held to the platformer's traces** (leaf JOXGM2, 2026-11-14). Their `at` and `wrote` name statements `@L<n>` and `@K<n>`, lines of `spikes/s4/platformer.ldh` and of `project/design/05-runtime-kernels.md` as they stood at the freeze, which 06 ▸ Trace format does not compare; `crates/ldh-interp/tests/it/plat_lines.rs` compares every other field byte for byte and checks `at` and `wrote` structurally, through a table from each tag to the statement of `programs/plat.ldh` or `crates/ldh-std/std/platformer.ldh` it stands for. `anim` is traced as S7's encoding, the animation's first frame + 1. The traced cells and `display` come from the case's `layout.json` (`ldh_interp::TraceShape::from_layout`; 06 Revision 24). An actor's `frame` is compared like any other field since the re-freeze of 2026-11-14 (above); before it the traces carried S2's old counter, and plat_lines.rs set aside an animating actor's `frame` ([question 436](../project/design/11-open-questions.md)).

> **Correction (2026-11-09):** first frozen with `rom_agrees` false, because S7's ROM then still lowered suspension from Errata 3 and diverged inside the frozen prefix (`plat-exit`, on `actors.Hero[0].pos.x`).

Not frozen: S0's cases (`s0-*`), the platformer's calibration mutants (`plat-cal-*`) and the calibration configurations (`--order singles-first`, `--rng s1-lfsr`), which exist to prove the oracle can fail. The programs the traces ran are Python ASTs in `spikes/s2/programs.py` and `plat_program.py`; their `.ldh` source is [`programs/`](#programs--the-traced-programs-as-ldh-source).

### traces/numeric/

`vectors.jsonl`: `spikes/s2/num.py`'s numeric torture test, the interpreter's side (`num.interp_vectors`, `num.mixed_types_vectors`), one vector per line with its `kind`: `arith` (`op`, operands `a`, `b` with types `ta`, `tb`, the type `tc` it runs in on the ROM, the result `value` and `type`, and `overflow`), `sin`, `rand` (two streams, in order), `aim`, fixed-point `literal` (with `exact`; an inexact one is W-INEXACT-LITERAL), and `mixed-types` pairs (`row`, `op`, `ta`, `tb`) that are D-MIXED-TYPES. Every vector but `mixed-types` has `want`, the little-endian bytes `rom/num` writes, which matched for all of them. `rom/num` builds the 256 sine table 04 ▸ 6 rules (ruling 30, rulings ▸ Twenty-eighth round 7), so `crates/ldh-tables/tests/it/vectors.rs` checks `SIN` itself. (Corrected 2026-11-09: this said the vectors used the draft's 127 table, which the re-freeze replaced; 4 `sin` and 5 `aim` vectors changed.)

The `arith` and `mixed-types` vectors are the hard line's (rulings ▸ Fifty-second round 1 to 4; `ldh_num.binop_one`, and `ldh_tables::one_type` in Rust, which `vectors.rs` checks): one type in and out, `fx` with `px` is `px`, and integers of two types compare by exact value. `overflow` is true where an integer `+`, `-`, `*`, `/` or unary `-` does not fit its type, so the interpreter stops with a debug check; `value` is then the wrapped value the ROM computes, which is also what `+% -% *%` give. A comparison of two integer types has `tc` `i48`, not a language type: the ROM compares in its 48-bit buffers, which hold any two integer types exactly. Re-frozen 2026-11-11 (leaf `NzKhv0`) with `GBCLI=../gbcli/target/debug/gbcli python3 -I -B spikes/s2/num.py WORKDIR` then `uv run --no-cache scripts/freeze_fixtures.py traces`: 231 `arith` vectors, 0 mismatches. Before, under 04 ▸ 6's old table, there were 249 `arith` vectors and 5 `mixed-width` ones (D-MIXED-WIDTH); the re-freeze moved the 18 binary vectors that mix two numeric types (and are not `fx` with `px` or an integer comparison) and the 5 old pairs into `mixed-types`, kept the 16 that widened in one type (`u8 - u8` was `i16`, `u8 * u8` `u16`, `mul8` among them, now an 8-bit product in `rom/num`) as same-type wrapping vectors, moved the 3 integer comparisons to `i48` (`u32` 3,000,000,000 `<` `i8` 0 was true in `i32`, now false), and flagged 25 vectors `overflow`. (**2026-11-13, leaf `oDPwVg`:** question 399 (a) checks fixed point's `+ - * /` too, so `ldh_num.binop_one` flags a fixed-point overflow and 72 more vectors are flagged, 97 in all. Only the flag changed, recomputed from each vector's operands by `num.expect` with the values asserted unchanged, since gbcli was not built in that worktree: the `value` and `want` bytes are the ROM's and did not move. Two rows were renamed to say they overflow, `fx 127.5 + 1 overflows (question 399)` and `px * px overflows past 24 bits`. A re-freeze with gbcli should give the same file.) (**2026-11-13, leaf `7qQnUn`:** unary `-` on fixed point is checked too (rulings ▸ Seventy-eighth round 3), so `ldh_num.neg_one` flags it and `num.py` gained three `neg` vectors, `fx` −128 and `px` −32768 overflowing and `fx` −127.99609375 fitting: 234 `arith` vectors, 99 flagged. Frozen with `python3 -B -I scripts/freeze_fixtures.py traces`, which wrote only those three lines and the counts; their `want` bytes are the model's, the value wrapped as `num.py` writes every `want`, and were not run through `rom/num`, since gbcli was not built in that worktree, so `rom_agrees` is unverified for them until a run of `spikes/s2/num.py` with gbcli.) (**2026-11-13, leaf `GIFao8`:** run through `rom/num` with `GBCLI=/Users/ben/git/gbcli/target/debug/gbcli python3 -I -B spikes/s2/num.py WORKDIR`: 234 `arith` vectors, 0 mismatches, the three `neg` vectors among them (`fx` −128 gives −32768, `px` −32768 gives −8388608, both flagged; `fx` −127.99609375 gives 32767), so their model bytes were right and a re-freeze left `vectors.jsonl` byte for byte as it was. `rom_agrees` is no longer a constant: `num.py` writes `spikes/s2/num_rom_checked.jsonl`, the vectors whose bytes the ROM matched on its last run, and `freeze_fixtures.py traces` sets `rom_agrees` true only when every vector with a `want` is in it, else false with the unchecked rows listed under `rom_unchecked`. A vector changed without a run of `num.py` therefore freezes as unchecked.)

## programs/ — the traced programs as .ldh source

One `.ldh` per distinct `program` a `traces/*/case.json` names, `programs/<program>.ldh`, written by hand on 2026-11-09 (leaf `l3pgqW`), not by the extractor: `scripts/freeze_fixtures.py` deletes and rewrites only `parse/s4/`, `parse/design/` and `traces/` (its `fresh()` calls), and its `MANIFEST.json` update keeps sections it does not write, so this directory and its absence from the manifest are both safe across a re-run. Each file is a statement-for-statement transcription of its Python AST in `spikes/s2/programs.py` or `plat_program.py`, and its header says where the source had to differ from the AST and why (a reserved event name, a corpus form the AST has no shape for). These are the interpreter's inputs: stage 3 is done when each reproduces its traces byte for byte ([stage-3 plan](../project/2026-11-09-stage-3-plan.md)).

- `pong.ldh` is `spikes/s4/pong.ldh`'s program without its tests; `plat.ldh` is `spikes/s4/platformer.ldh`'s with walker 0 moved to the cell S7's ROM places it, and holds `spikes/s2/plat_tests.py`'s F1–F8 as `test` blocks. It reaches the platformer kernel with `use std.platformer`; the kernel's source is `crates/ldh-std/std/platformer.ldh` (05 ▸ std.platformer ▸ The bodies), not a copy here.
- `r19-scenes.ldh` serves the `r19-scenes` and `r19-sw` cases, and `r19-start.ldh` serves `r19-start` and `r19-start2`.

`crates/ldh/tests/fixtures.rs` ▸ `every_traced_program_has_a_source_that_checks_clean` asserts that the set matches the cases' `program` names exactly and that each file checks clean (no error, warning or lint) through ldh-syntax and ldh-check, as `ldh check` does. Checking clean is not proof of correctness: the checker still types some things as Unknown, and the platformer's `platformer.*` members are not resolved at all until `use` resolves embedded modules. `crates/ldh-interp/tests/it/long_runs.rs` runs each program the interpreter runs for 1,200 ticks, idle and under a button mash, and asserts no debug check stops it, since the frozen traces are too short to reach a byte counter's overflow; so a counter the ROM lets wrap is written `+%=`, in the program and in its Python AST (r19-freeze, r19-susp and event since 2026-11-12, leaf `VA9ZS3`; the re-freeze left every trace unchanged).
