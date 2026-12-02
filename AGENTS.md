## Overview

LoadHigh (`ldh`) is a high-level language and Rust toolchain for making Game Boy (DMG/GBC) games, designed to be written by AI agents and read by people. A game is typed state plus scripts that wait across frames; the toolchain checks, interprets (playable before compiling) and compiles it to RGBDS assembly built and run by the sibling low-level kit [gbcli](../gbcli/), which is also the hardware side of the test oracle. The design phase ended with a go on 2026-11-09 ([conviction review](project/2026-11-09-conviction-review.md)); edition 1 is complete ([closure note](project/2026-11-28-edition-1-closure.md)), and the work after it lives under job root `MpVDjT`. The working verbs are `check`, `help`, `run`, `trace`, `test` (`--on rom|both`), `build`, `measure`, `budget`, `fmt`, `lint` and `fix`; Pong, the platformer, Sokoban, the scroller and the English/Japanese adventure build to ROMs that agree with the interpreter on their tests, the music app (frozen in `fixtures/band/`) passes on both executors, and R7 passes on the compiled toolchain. For what builds today and what doesn't, read the latest handoff in `project/` and `job orient`. The Python under `scripts/` is analysis tooling, not the toolchain; the example games are under `examples/`, and `spikes/` holds only spikes in progress. The music app is now its own game, Stuffie Shuffle, in the sibling repo [stuffieshuffle](../stuffieshuffle/); change the game there. The repo was named `gbhl` until 2026-11-07, and older dated docs still say so.

## The suite

The toolchain is the Cargo workspace at the repo root, one crate per job under `crates/` (design part 07 ▸ Rust workspace). Run its suite with `cargo test --workspace`, and the whole pre-commit gate (fmt, clippy, every Rust and Python suite) with `scripts/hooks/pre-commit`. The warm suite took 13 s on the Apple M5 Pro on 2026-11-19 (`date +%s` around `cargo test --quiet --workspace`, second run); the older measurements behind the rules below are in [project/2026-11-20-agents-head-prune.md](project/2026-11-20-agents-head-prune.md). An agent's first build in a fresh worktree (`cargo build --workspace --tests --bins`, empty `target/`) took 27 s real on 2026-11-20 (138 s CPU), under load.

- **One test binary per crate.** Integration tests live in `tests/it/`; a new test file is a module added to that crate's `tests/it/main.rs` (run one with `cargo test -p ldh-check --test it depth::`). Each extra binary costs link and launch time on every run. A crate with no unit tests, or none that need private items, sets `test = false` under its `[lib]` (and `[[bin]]`).
- **No doc tests.** They are off in every crate (`[lib] doctest = false`), because rustdoc's scan cost seconds a crate; write examples as tests in `tests/it/`.
- **The warm suite must stay under 30 s.** A test too slow to keep, and any test that asserts a time bound (the linearity probes, which fail by chance under load), goes to the pre-release suite: named `prerelease_…` and marked `#[ignore = "pre-release: <why>"]`; the name is the filter, since other ignored tests are red probes. A test that asserts a wall-time bound or a linearity ratio is named `prerelease_timing_…`. `scripts/pre-release.sh` runs the other pre-release tests in parallel, then the `prerelease_timing_` ones one at a time, since a busy core fails those by chance; a parallel test needs its own work folder and gbcli session (`support::workdir`). Run it once when wrapping up a session, before the handoff, not at each merge (Ben, 2026-11-11: "we can do the fast suite after merging, and only run the full pre-release suite when wrapping up a session"), so a quadratic change can sit on main until the session's end. The hook warns past 30 s on a quiet machine or 60 s under load; `python3 -I scripts/suite_times.py` finds the slow tests.
- **ldh-oracle keeps a sample warm.** Each module in `crates/ldh-oracle/tests/it/` keeps its cheapest full-path test (compile, ROM, compare) and any test that found a bug; the rest are `prerelease_` tests ([project/2026-11-24-oracle-sample.md](project/2026-11-24-oracle-sample.md)). A new oracle test is born `prerelease_` with `#[ignore = "pre-release: <why>"]` unless it is its module's smoke or a finding's probe. A builder who changes lowering or the cartridge runs the pre-release tests of the modules it touched (`cargo test -p ldh-oracle --test it -- --ignored <module>::`; test paths are `<module>::prerelease_…`, so a `prerelease_<module>` filter matches nothing).
- **Tests that run the music app (`fixtures/band/`) are `prerelease_`** (Ben, 2026-11-30).
- **Subagents don't run the pre-release suite.** The main thread runs it once, at the end of a session.

## Documentation

- [README.md](README.md): what LoadHigh is and where things stand
- [project/](project/): dated plans, findings and decisions
- [scripts/README.md](scripts/README.md): the analysis tooling, script by script
- [fixtures/README.md](fixtures/README.md): the spikes' outputs and the frozen music app, data the Rust crates are held to: format, provenance, and the command that regenerates what is not static
- [web/README.md](web/README.md): the browser player, a page and a wasm binding that run a game folder on the interpreter: build, serve, what it shows

Review baseline: 2026-11-09T00:00:00-06:00

**Where the checker stops** (rulings ▸ Ninety-seventh round): the interpreter and the ROM agree exactly, and a divergence is a bug. The checker refuses what is common or cheap to prove; a new escape path in the start-order and scene-current rules goes to project/backlog.md, not a fix, unless a real program meets it.

## Briefing builders

Two local additions to delegation.md's briefing template (not overrides).

- **Every builder's TASK carries this line:** "Before coding, list every place this rule must reach in both checkers, and what your change makes newly reachable; test each."
- **Pass `effort: "higher"` to a builder whose rule spans both checkers or the whole language** (a typing rule, a scope rule, an inference); leave mechanical leaves (a table, a token read, a wording) at the default. Note each review round's finding count in the handoff, so the effect can be judged.

<!-- agents:begin core@2a7a02 -->
## Working rules

**Understand the why.** Work out the goal behind a request before solving it, from the docs and the context — beware the XY problem.

**Diverge, then converge.** First brainstorm options (create choices), weigh them against the user's goals, recommend one (make choices), then execute it. *A session* says when to stop for the user instead.

**Ambiguity.** If the *code* could go several ways, choose the idiomatic one for the language. If the *requirement* could, choose the reading that best serves the user's goal, and record it as a decision.

**Dependencies.** Avoid them unless re-implementing would be unreasonable; ask before adding one; each is security and maintenance surface.

**TDD, strictly red/green.** Write tests for every case and every new method first, watch them *all* fail, then implement. A test that is green during red tests nothing — remove or rewrite it. If an existing test must change to pass because the behavior or expectation has changed, explain why clearly. Every bug fix starts with a regression test.

**Plans and tasks live in `job`.** Open a work session with `job orient` (no arguments). Don't use Plan Mode or ad-hoc todo lists.

**Read by situation, not by habit.** The head of `AGENTS.md` has a *What to read, when* table: each row names a situation and the doc it calls for. Read a doc when its row applies.

**Don't tour the codebase.** Start from the README and the docs (an Explore agent is fine); dig only where the task leads — once you have a specific need, read as much as that need requires.

**Scripts.** Analysis tooling goes in `scripts/` so it can be re-run — check there before writing one.

**Shell variables.** Never store a command or a list of arguments in a plain shell variable. zsh doesn't split `$VAR` into words, so `git commit -- $FILES` passes one path made of every name. Use a function or an array, or write it out. This applies on remote machines too.

**Critique before declaring done.** Re-read the original request: is the need actually met? Do lint and tests pass? Are docs updated? What would an expert flag? Fix serious flaws before reporting.

**Tidiness.** No stray files in the repo root; delete transients, and file valuable artifacts (reports, scripts) where they belong.

**Documentation.** Keep the project docs current as you build. Touch the README only when a doc file is added or new users must know.

**Traps.** A project quirk that cost you time goes in a `## Traps` section of the README in the folder it's about, as one line of about 30 words: `- **<symptom>** → <what to do>. (confirmed YYYY-MM-DD)`. Anything longer is a bug to fix or a doc to write. When you hit a documented trap, delete it if it no longer happens, or update its date if it does.

**Where these rules come from.** The marked regions are generated and shared across repos via a CLI tool named `agents`; don't edit inside them. If a rule here is wrong, misled you or cost you time, say so in `project/gotchas.md` prefixed `rule:`; that is how shared rules get reviewed.

**Local rulings.** A repo-local ruling, or an override of a shared rule, lives in the project-owned head of `AGENTS.md`, above the generated regions. Keep these extremely concise and directive.

**American English.** Write American English everywhere; code, comments, docs, commit messages, memories: color, behavior, center, -ize, labeled, gray, catalog. Keep an external API's own spelling as-is (e.g. Apple's `isCancelled`).

## A session

- **Start from the handoff doc in `project/`, if the last session left one, and `job orient`.** A handoff is current only if nothing has been committed since it (`git log` after its date); an older one is history, not a starting point. A handoff the user pastes wins.
- **On the main thread, read `project/agents/delegation.md` in full before you begin, so whether to delegate is a choice, not a default.** A subagent skips this: its brief is its scope, and it doesn’t delegate further.
- **Work as if the user isn't around, even when they're replying.** At each decision, find the options, recommend one and go ahead with it. The user is *on* the loop, reading your reports, not *in* it. Stop for them only at a major fork: a philosophical or taste question about the system's design. At the end, report each decision you made, with the options you passed over and when the user would pick one of them instead.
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

<!-- agents:begin docs@5a5b31 -->
## Documentation practice

- **Plans, findings, designs and decisions go in `project/` as dated documents** (`YYYY-MM-DD-title.md`) — the written history of the project. They are point-in-time records: correct an earlier one *in place*, as a marked block quote, rather than silently editing a number or leaving a stale claim standing. Do not add them to the doc list in AGENTS.md.
- **Every figure names the tool and flags that reproduce it.**
- **Work decided against goes in `project/backlog.md`**, not into silence: one dated H2 per item — what it is, why it's parked, and *what would un-park it*. Nothing there is scheduled or blocking; active work lives in `job`. Check it before proposing something that sounds novel.
- **When a finding overturns a premise, edit the premise.** Readers act on the title and opening; a correction appended underneath doesn't reach them.
- **A wrong documented cause is worse than none** — it stops the next reader looking. Correcting one means saying it was wrong, not quietly rewording.
- **Open the note before you cite it**, and check whether a recorded ruling has been superseded before passing it on.
- **Every repo has a README; if none exists, write one (delegate it if you can).** It is tight: the project's name and a one-line description a non-technical reader understands (6th-grade reading level); one short paragraph of what it is; how to install or consume it; a crisp Quick Start with an example or two; links out to the specific docs for anything more; authorship and license at the end.
- **The head of `AGENTS.md` says where the documentation lives, in its *What to read, when* table; keep the table current with formal documentation, but exclude project/ docs such as plans and research.** AGENTS.md is read by every agent, even subagents, so keep it focused and intentional.
<!-- agents:end docs -->

<!-- agents:begin index@de31f5 -->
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
| When running as a subagent, before your first tool call | `project/agents/subagent.md` |
<!-- agents:end index -->
