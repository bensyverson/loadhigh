IMPORTANT: As you implement features, keep the documentation in project/ and README.md up to date; update README.md only when a doc file is added or new users must know.

## Overview

LoadHigh (`ldh`) is a high-level language and Rust toolchain for making Game Boy (DMG/GBC) games, designed to be written by AI agents and read by people. A game is typed state plus scripts that wait across frames; the toolchain checks, lints, fixes, formats, interprets (playable before compiling) and compiles it to RGBDS assembly built and run by the sibling low-level kit [gbcli](../gbcli/), which also serves as the test oracle's hardware side. The design phase ended with a go on 2026-11-09 ([conviction review](project/2026-11-09-conviction-review.md); rulings ▸ Twentieth round): implementation of edition 1 is under way. The front end is built (parser, checker, diagnostics, help), and `ldh check`, `ldh help`, and on the interpreter `ldh run`, `ldh trace` and `ldh test` are the working verbs; the interpreter runs as far as Pong (the tick, trails, emit, suspension, race, records, `match`, tasks, recycling pools, hitboxes; it reproduces the order-case, Pong and platformer traces in `fixtures/traces`, maps and animations included; the music app's sound, `voices`, seamless fades, sprite parts and `saved` variables; and the built-in waits `say`, `fade`, `menu` and `dialog` with the `shown` observer, the camera, the write queue's visible lane, `cut` and `allow tear { }` blocks, as of 2026-11-14; rings, `any`, `all` and `for` over a pool or protocol, and the `played` observer, so the S4 corpus's platformer, Sokoban and Pong pass their tests, as of 2026-11-15; the camera streamer, a wide map's ring of columns, its `edits` log and its spawn points (05 Revisions 563 and 565, provisional), so the scroller's seven tests run, as of 2026-11-16), ldh-oracle compares the interpreter's traces with the spike ROMs' through gbcli (every Pong, order and platformer case agrees), `ldh build` makes ROMs of the order programs through ldh-lower, ldh-gb and gbcli, and every frozen order case agrees with its built ROM (as of 2026-11-15), and `ldh measure` reports each scene's worst tick on a built ROM through gbcli; `ldh test --on rom|both` runs a program's tests on the ROM in lockstep with the interpreter, and `ldh budget` reports ROM by bank and class, WRAM, HRAM and bank-switch costs from the build's .map (as of 2026-11-19); the drawing model's `double` lane, `blit`, `clear` and `animtiles` (questions 450 and 520) and of the backend past the order programs, Pong builds and agrees on every frozen case, its text drawn through the write queue's visible lane (as of 2026-11-15), and calls of `proc`s and `fn`s through static frames, records and vectors, and constant shifts lower (patterns.md Errata 18, 2026-11-15), and maps, `hud top`'s window split, animations and `settile` lower (Errata 20–23); and `race` lowers (patterns.md Errata 24), so the platformer builds and agrees with the interpreter on its three frozen cases, and R7's first compiled figures, the no-pass baseline, are 119% to 129% of the frame against S7's hand-lowered 70% to 77% ([finding](project/2026-11-15-r7-first-figures.md), as of 2026-11-15), and with crates/ldh-opt's passes (inline, forward, specialize, fold, absolute addressing), ldh-gb's peephole and fallbacks (c) and (d) 52% to 71% of the frame ([passes](project/2026-11-16-r7-passes-2.md), [fallbacks](project/2026-11-16-r7-levers-c-d.md)), and with ldh-gb's flat wide rows and register tracking 43% to 59.7%, every scenario under R7's 60% gate, Sokoban's worst 41.8% ([finding](project/2026-11-16-r7-compiler-candidates.md), as of 2026-11-16); and Sokoban builds and agrees with the interpreter on its tests' key scripts (a scene's `map` chosen from an array, `cell 16` maps, rings, tasks, references and protocol walks: patterns.md Errata 36–44; scripts now go in ROM bank 1), its no-pass worst tick 55% of the frame against S7's 42% (as of 2026-11-15); inline sfx tones play on the ROM through std.sound and agree with the interpreter's sound image on 01's Pong (patterns.md Errata 48, as of 2026-11-15); the ROM keeps a camera, `edits` maps, the camera streamer for a map wider or taller than the hardware's and its spawn points, `cut` with its fade (palette shadows), `repeat`, vector compound assignment, temporaries spilled past eight bytes, one register-shadow block and the timer's audio tick while the LCD is off, and `rom: 32k` builds a 32 KB ROM with no mapper (as of 2026-11-19); the scroller builds and agrees with the interpreter on its tests' scripts, its worst gameplay tick 96.3% of the frame, under its gate of no tick over the frame (rulings ▸ Hundred-sixth round 1; project/2026-11-19-r7-scroller-levers.md), and R7 passes on the compiled toolchain (platformer 58.5%, Sokoban 41.8%; as of 2026-11-19); an MBC5 game past ROM0 and bank 1 builds banked, each scene's scripts and the tables only it reads in a bank its scene start maps, routines past ROM0 behind trampolines, maps still in ROM0 (patterns.md Errata 100 to 102; as of 2026-11-19); a scene's `voices` builds on the ROM, its stops, an inline tone's drop and the wave's samples agreeing with the interpreter (patterns.md Errata 108, 109; as of 2026-11-19); the music driver, the `.sfx` form, tileset art, the font's tiles and `par` are not built (`job orient` has the state). The Python under `spikes/` and `scripts/` is prototype and analysis tooling, not the toolchain. The repo was born as `gbhl` and was renamed `loadhigh` on 2026-11-07.

The toolchain is the Cargo workspace at the repo root, one crate per job under `crates/` (design part 07 ▸ Rust workspace); run its suite with `cargo test --workspace`, and the whole pre-commit gate (fmt, clippy, every Rust and Python suite) with `scripts/hooks/pre-commit`. On 2026-11-19 the repo moved to an Apple M5 Pro (18 cores, 48 GB), where the warm suite took 13 s (`date +%s` around `cargo test --quiet --workspace`, second run, load 6.4; the M1 took 38 to 42 s at the same commit's parent); the figures that follow are the old M1's. Build cost on 2026-11-11 (cargo 1.99.1, Apple M1, 8 cores, load average about 5 to 7 from other work; `time cargo test --workspace`, output to a file): warm with nothing rebuilt 25.5 s wall, and 10 s once the 14 s corpus scan moved to the pre-release suite (the integrator, wall clock by `date +%s` around the same command, load average 10) (second consecutive run; before the one-binary restructure, 184 to 286 s for 172 test binaries); right after `touch crates/ldh-check/src/lib.rs` 43 s; right after `touch crates/ldh-syntax/src/lib.rs` 31 s; doc tests are off in every crate (`[lib] doctest = false`): on 2026-11-12 rustdoc's scan cost about 2.7 s a crate even with no examples, 46 s of a 57 s warm suite (`cargo test --workspace --doc`, timed per crate), and the one doc test, a `compile_fail`, became `ldh-tables/tests/it/value_range.rs`; with them off the warm suite took 11 s (`date +%s` around `cargo test --workspace`, second run, load average 4 to 5). Write examples as tests in `tests/it/`, not as doc examples. Integration tests live in `tests/it/` as one binary per crate (a new test file is a module added to that crate's `tests/it/main.rs`; run one with `cargo test -p ldh-check --test it depth::`), because each extra test binary costs about 1.2 s to link and launch, and the first run after a link costs 6 to 18 s more per test binary while macOS's XProtect scans it (0.3 s when XProtect is idle; Developer Tools in Privacy & Security does not exempt it), so a new test binary costs that too; a crate with no unit tests, or none that need private items, sets `test = false` under its `[lib]` (and `[[bin]]`) and keeps its tests in `tests/it/`, which took the workspace from 29 test binaries to 15 on 2026-11-12. The warm suite must stay under 30 s: a test too slow to keep, and any test that measures time, goes to the pre-release suite, named `prerelease_…` and marked `#[ignore = "pre-release: <why>"]`, and `scripts/pre-release.sh` runs them (the name is the filter, since other ignored tests are red probes); run it once when wrapping up a session, before the handoff, and not at each merge: the gate's fast suite is the check after a merge (Ben, 2026-11-11: "we can do the fast suite after merging, and only run the full pre-release suite when wrapping up a session"; this read "and when integrating any change to the checker or the parser"). The linearity probes are what catch a quadratic path, so a quadratic change can now sit on main until the session's end. The pre-commit hook times the suite and warns past 30 s on a quiet machine (load at most half the cores) or 60 s under load; `python3 -I scripts/suite_times.py` finds the slow tests. Every test that asserts a time bound is there (25 on 2026-11-11: the linearity probes, which fail by chance when they share cores with the rest of their crate), and so is ldh-syntax's 14 s scan of the corpus and its damaged copies; the script runs them one at a time.

## Documentation

- [README.md](README.md) — what LoadHigh is and where things stand
- [project/](project/) — dated plans, findings and decisions
- [scripts/](scripts/) — analysis tooling (`tokcount.py`: token sizes of notation files; `freeze_fixtures.py`: rewrites fixtures/ from the spikes and the design parts' `ldh` blocks; `sprite_cycle_sim.py` and `sprite_cycle_search.py`: the sprites-cycle order rule's simulator and search; `racer_tables_model.py`: a model of std.racer's table arithmetic; `sound_periods.py` and `sound_periods_compare.py`: std.sound's period table, and its differences from hUGEDriver's; `corpus_survey.sh`: every diagnostic `ldh check` gives on the corpus programs, to diff before and after a checker change; `mixed_arith_survey.py`: every arithmetic site in the corpus, std, help examples and design blocks by operand types and 04 §6 row (through `crates/ldh-check/examples/mixed_arith.rs`); `core_rules_survey.py`: the sites design part 12's new refusals could reach over the corpus (non-bool conditions, `if` operands of two types, values wider than their place, literal-only events, Unknown-typed expressions), through `crates/ldh-check/examples/core_rules_survey.rs`; `suite_times.py`: the warm test suite's time by binary and by test; `pre-release.sh`: the tests too slow for the gate; `s8_timing.sh`: spike S8's release-build timings of `ldh check` on the S4 corpus and a 600-tick `ldh test` on `spikes/s8/rpg.ldh`; `file_lengths.py`: the source files past 500 lines, which the gate warns about, and the exemptions declared with `// file-length: exempt (why)`; `narrowing_survey.py`: every test of an optional against `none` whose block or continuation reads through it, across the tests, corpus, std, design blocks and help (rulings ▸ Seventy-sixth round 1's rewrite; a text heuristic that over-approximates); `question_refs.py`: checks design part 11's question numbers across the open and answered files (each in exactly one, the open file holding no stubs) and every anchored link into them; `untyped_survey.py`: the programs the checker accepts that have no typed AST (an elaborator defect), so cannot run, over the corpus, std, help, design blocks, fixtures/parse and every program ldh-interp's tests check, grouped by the elaborator's reason and classed, through `crates/ldh-check/examples/untyped_survey.rs`; `wav_highpass.py`: applies the Game Boy's output high-pass filter (SameBoy's accurate model) to a WAV gbcli rendered, since gbcli renders with the filter off); `creature_art.py`: the music app's creature sheets in `examples/music/art/`, written from scratch text grids, checked (four shades, whole frames) and drawn as a contact sheet; `assemble` writes the per-family sheets the music app's sprites read into crates/ldh-interp/tests/it/music_app/art/, and test_creature_art.py fails when they fall behind the art; `music_s12_compare.py`: the music app on the interpreter against spike S12's ROM by behavior: plays S12's song in through the creature view, presses the same buttons on the same steps on both, and compares which steps start which notes on which voices (needs gbcli built beside the repo); `s7_reference.py`: spike S7's whole tick and busiest frame for chosen scenarios on today's tree, through `spikes/s7/s7.py`, the figures `ldh measure`'s cross-check compares with; `plat_art.py`: the platformer's placeholder sprite and tile art in `fixtures/programs/assets/`, and the scroller's in `spikes/s4/assets/`; `r7_figures.py`: R7's compiled figures for the platformer (and, with `sokoban`, Sokoban's level 3) under S7's scenarios, and with `scroller` the scroller under its tests' key scripts, through `ldh build`, `ldh measure` and `crates/ldh/examples/tick_costs.rs` (`ldh measure`'s measurement with pokes, and a profile of one tick); `--passes LIST` builds with chosen ldh-opt passes (`none` for the lowering's own code); `build_survey.py`: the backend's named refusals ranked by the programs that meet each first, over untyped_survey.py's inputs plus ldh-interp's typed test programs (no gbcli), through `crates/ldh-lower/examples/build_survey.rs`
- [fixtures/README.md](fixtures/README.md) — the spikes' outputs frozen as data the Rust crates must reproduce: format, provenance, and the command that regenerates them

Review baseline: 2026-11-09T00:00:00-06:00

**Where the checker stops** (rulings ▸ Ninety-seventh round): the interpreter and the ROM agree exactly, and a divergence is a bug. The checker refuses what is common or cheap to prove; a new escape path in the start-order and scene-current rules goes to project/backlog.md, not a fix, unless a real program meets it.

## Briefing builders

Two local additions to delegation.md's briefing template (not overrides).

- **Every builder's TASK carries this line:** "Before coding, list every place this rule must reach in both checkers, and what your change makes newly reachable; test each."
- **Pass `effort: "higher"` to a builder whose rule spans both checkers or the whole language** (a typing rule, a scope rule, an inference); leave mechanical leaves (a table, a token read, a wording) at the default. Note each review round's finding count in the handoff, so the effect can be judged.

<!-- agents:begin core@c84939 -->
## Working rules

**Understand the why.** If the goal behind a request isn't clear, ask before solving — beware the XY problem.

**Diverge, then converge.** First brainstorm options (create choices), weigh them against the user's goals, recommend one (make choices), confirm, then execute.

**Ambiguity.** If the *code* could go several ways, choose the idiomatic one for the language. If the *requirement* is ambiguous or the question is architectural, stop and ask — don't decide.

**Dependencies.** Avoid them unless re-implementing would be unreasonable; ask before adding one; each is security and maintenance surface.

**TDD, strictly red/green.** Write tests for every case and every new method first, watch them *all* fail, then implement. A test that is green during red tests nothing — remove or rewrite it. If an existing test must change to pass because the behavior or expectation has changed, explain why clearly. Every bug fix starts with a regression test.

**Plans and tasks live in `job`.** Open every session with `job orient` (no arguments), then read `project/gotchas.md` — while reading, prune it: delete any entry that's now fixed, obvious, or a general rule, marking it `rule:` first if it's general. Don't use Plan Mode or ad-hoc todo lists.

**Don't tour the codebase.** Start from the README and the docs (an Explore agent is fine); dig only where the task leads — once you have a specific need, read as much as that need requires.

**Scripts.** Analysis tooling goes in `scripts/` so it can be re-run — check there before writing one.

**Shell variables.** Never store a command or a list of arguments in a plain shell variable. zsh doesn't split `$VAR` into words, so `git commit -- $FILES` passes one path made of every name. Use a function or an array, or write it out. This applies on remote machines too.

**Critique before declaring done.** Re-read the original request: is the need actually met? Do lint and tests pass? Are docs updated? What would an expert flag? Fix serious flaws before reporting.

**Tidiness.** No stray files in the repo root; delete transients, and file valuable artifacts (reports, scripts) where they belong.

**Documentation.** Keep the project docs current as you build. Touch the README only when a doc file is added or new users must know.

**Gotchas.** When a project quirk costs you time and no rule predicts it, append it to `project/gotchas.md`. If a rule in this file was wrong or misled you, record that there too, prefixed `rule:`.

**Where these rules come from.** The marked regions are generated and shared across repos via a CLI tool named `agents`; don't edit inside them. If a rule here is wrong or cost you time, say so in `project/gotchas.md` prefixed `rule:`; that is how shared rules get reviewed.

**Local rulings.** A repo-local ruling, or an override of a shared rule, lives in the project-owned head of `AGENTS.md`, above the generated regions — say plainly that it overrides, and link a dated project doc for the why.

**American English.** Write American English everywhere; code, comments, docs, commit messages, memories: color, behavior, center, -ize, labeled, gray, catalog. Keep an external API's own spelling as-is (e.g. Apple's `isCancelled`).

## A session

- **Start from the handoff doc in `project/`, if the last session left one, and `job orient`.** A handoff is current only if nothing has been committed since it (`git log` after its date); an older one is history, not a starting point. A handoff the user pastes wins.
- **On the main thread, read `project/agents/delegation.md` in full before you begin, so whether to delegate is a choice, not a default.** A subagent skips this: its brief is its scope, and it doesn’t delegate further.
- **Unless the user says they're around, assume they aren't.** Make the call yourself when it's safe and a two-way door, queue the rest, and report every decision at the end. While they're around, bring questions as they come up, including ones an agent raises mid-flight.
- **Before starting, say what needs the user's eyes.**
- **Get independent review of the code you land**, at the triggers in `project/agents/review.md`, and before handoff.
- **Keep working while there's work; once past your context line, start nothing new.** The main thread's line is 33%, a subagent's 40% (read with contextfill; never estimate). Those are defaults: when the contextfill hook names a line, its line wins. The line is where wrapping up begins: finishing what's in flight and handing off happen after it, however far past it that takes. It is not a cutoff, so until you reach it, keep taking on work; don't start wrapping up early. A delegating main thread: delegation.md ▸ Carving the work.

## Git

- Offer to commit when a unit of work is complete and accepted. Rebase onto upstream; ask on real conflicts, explaining the conflict in plain terms first.
- Commit all uncommitted files together — later changes usually depend on earlier ones, and a half-working state helps nobody. Never amend.
- The subject completes "This commit…": present-tense verb first — "Adds…", "Fixes…", "Retires…". Detail goes in the body.
- Pass the message with `-F <file>`, not inline `-m`; the shell interprets `-m` first. Same for `job`: `note`, `done`, `add` and `edit` all take `-F <file>` (`-F -` reads stdin).
- Pre-commit hooks run the formatter and tests. Run them yourself first (see the stack rules).
- Never pipe a gating command (`git commit … | tail`) — the pipe swallows its exit status, so a following `&&` runs even after a failure.
- Before pushing a repo you haven't been working in, check what's ahead of upstream (`git log @{u}..`). Push only commits you made, or ask.
<!-- agents:end core -->

<!-- agents:begin principles@7a5b19 -->
## Principles

Defaults, not laws. When we break one, we do it consciously and say so in the report and the docs.

- **Pragmatism.** Builders, not purists. Practical choices that serve the near-term goal and protect the long-term one.
- **Eat the frog.** No band-aids. Given an easy-but-compromised path and a correct one, take the correct one; fix problems at the source. Keep YAGNI in mind, but when a need is obvious, don't underdeliver.
- **Composability.** Simple, strong components composed into systems — never a monolith.
- **Library + thin executable.** Core logic in a library; the app or CLI is a light consumer, so the core can be reused elsewhere. An adapter that holds a decision rather than wiring one is a bug.
- **Decoupling.** Tight coupling makes testing, debugging and refactoring hard — separate concerns. Separating a model, its storage and its UI is the everyday case: databases and UI frameworks change; today's web app may grow a CLI or mobile app.
- **Just enough abstraction.** One layer around an LLM provider is prudent; a `TextGenerationProvider` above it is not.
- **Readable file sizes.** Aim for files a reader can hold in their head (a few hundred lines; ~400 is the comfortable ceiling). Past ~2k lines, navigation degrades and errors accumulate; splitting also makes functionality discoverable by filename.
- **Comments say why, not what.** Doc comments state *what* concisely; other comments only explain the non-obvious. No change history in comments. Most code needs none.
- **Strongly typed.** Prefer enums, named constants and config over magic strings and numbers; prefer typed structs over dictionaries, even for wire types. Two packages exchanging data across a serialization seam share **one** struct that both import, never a hand-written twin on each side — the type checker cannot see across encode/decode, and two definitions drift. Given a bool and a typed constant, take the typed constant: a bool named for one consequence gets reused to gate the others until it means several things, so name the underlying *fact* as a type and let the behaviors follow.
- **Previews.** Give each UI component a way to render in its various states — a SwiftUI `#Preview`, a demo page, a story — the foundation for tests and for human review.
- **Async by default.** Keep the app interactive during heavy work; surface loading and error states. On the web, prefer progressive enhancement over full reloads.
- **Event streams where they fit.** Append-only logs are auditable, undoable, and time-travelable.
<!-- agents:end principles -->

<!-- agents:begin docs@8faafe -->
## Documentation practice

- **Plans, findings, designs and decisions go in `project/` as dated documents** (`YYYY-MM-DD-title.md`) — the written history of the project. They are point-in-time records: correct an earlier one *in place*, as a marked block quote, rather than silently editing a number or leaving a stale claim standing. Do not add them to the doc list in AGENTS.md.
- **Every figure names the tool and flags that reproduce it.**
- **Work decided against goes in `project/backlog.md`**, not into silence: one dated H2 per item — what it is, why it's parked, and *what would un-park it*. Nothing there is scheduled or blocking; active work lives in `job`. Check it before proposing something that sounds novel.
- **When a finding overturns a premise, edit the premise.** Readers act on the title and opening; a correction appended underneath doesn't reach them.
- **A wrong documented cause is worse than none** — it stops the next reader looking. Correcting one means saying it was wrong, not quietly rewording.
- **Open the note before you cite it**, and check whether a recorded ruling has been superseded before passing it on.
- **Every repo has a README; if none exists, write one (delegate it if you can).** It is tight: the project's name and a one-line description a non-technical reader understands (6th-grade reading level); one short paragraph of what it is; how to install or consume it; a crisp Quick Start with an example or two; links out to the specific docs for anything more; authorship and license at the end.
- **The head of `AGENTS.md` lists where the documentation lives; keep that list current with formal documentation, but exclude project/ docs such as plans and research.** AGENTS.md is read by every agent, even subagents, so keep it focused and intentional.
<!-- agents:end docs -->

<!-- agents:begin index@8dbb42 -->
## Situational instructions

These files carry instructions for specific situations. When one applies, read the file before acting and follow it.

| Situation | File |
|---|---|
| Before measuring anything, verifying a claim, or writing down a cause | `project/agents/evidence.md` |
| Before filing or claiming work in job, and when running as a subagent | `project/agents/jobs.md` |
| Before writing a plan, importing a `tasks:` block, or detailing the leaves of work ahead | `project/agents/planning.md` |
| Before dispatching any subagent | `project/agents/delegation.md` |
| The first time a tool call is refused or denied, and before briefing a subagent | `project/agents/harness.md` |
| Before handoff, when a job container closes, and before building on unreviewed code | `project/agents/review.md` |
<!-- agents:end index -->
