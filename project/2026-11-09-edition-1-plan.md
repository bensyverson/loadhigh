# Plan: implementing LoadHigh edition 1

2026-11-09, ninth session. Ben ruled go on 2026-11-09 ([conviction review](2026-11-09-conviction-review.md); rulings ▸ Twentieth round). This plan stages the Rust toolchain of [design part 07](design/07-toolchain-cli.md) ▸ Rust workspace. **Imported 2026-11-09 as job root `lOMskt`** (Ben approved the new root). The tracker is now the plan: change leaves with `job edit`, not the YAML below.

## Goal

`ldh` as part 07 specifies it, for edition 1: an agent writes a game in LoadHigh, `ldh check` explains every mistake, `ldh run` plays it, and `ldh build` produces a ROM. `ldh oracle` shows the ROM and the interpreter agree tick for tick, and `ldh measure` shows each scene within its frame. It is done when the edition-1 reference games (the platformer and Sokoban of S7, the scroller with streaming, a game whose text is Japanese, and the music app of 05-kernel-sequencer.md, added by rulings ▸ Eighty-fourth round) pass `ldh test --on both` and R7's gate, and every Python spike is retired.

## What binds every leaf

- **Library plus thin executable, with a pure core** (07 ▸ Rust workspace). The core crates do no I/O, spawn no processes, and assume no threads or wall clock. Only `ldh-assets`, `ldh-oracle` and `ldh` touch files, gbcli and the clock.
- **Dependencies:** `serde` and `serde_json`, plus gbcli's `protocol` crate as a path dependency. Nothing else without asking Ben: no `clap`, no parser generator, no CST library, no snapshot-testing crate (07 ▸ Dependencies). The parser is hand-written recursive descent, because LoadHigh's diagnostics need precise recovery. `scripts/ldh.lark` is the specification it is tested against.
- **The spikes carry forward as test data, not code** (Twentieth round 2). Their outputs become fixtures the Rust crates must reproduce: the S4 corpus, the checker's input and expected-error pairs, S6's error programs, and S2's traces. S2's hand-built programs are rewritten as `.ldh` source. `spikes/patterns.md` (Errata 5 once leaf `24xAuE` lands) is the backend's specification. Each Python spike is deleted once Rust reproduces its data.
- **Build order follows the thinnest evidence** (Twentieth round 3): the front end and `check` first, with R8 measured as soon as it runs; then the interpreter and the oracle; then the backend, with R7's gate as its first milestone.
- **TDD, red then green; the warm suite stays fast.** The pre-commit hook runs `cargo fmt --check`, clippy with `-D warnings`, and `cargo test`, as gbcli's does.

## Stages

1. **Workspace and fixtures.** The Cargo workspace with the crates of 07, the hook, and the spike outputs frozen as fixtures. Small, and everything after builds on it.
2. **Front end:** `ldh-diag`, `ldh-syntax` and `ldh-check`, then `ldh check` in the executable. It is done when the corpus parses, every checker pair and every S6 error program gives its expected diagnostic, and R8 is measured. This stage is detailed below; the later ones are placeholders, detailed when this one lands.
3. **Interpreter and oracle:** `ldh-tables`, `ldh-target`, `ldh-ir` (traces) and `ldh-interp`, then `ldh run`, `ldh trace` and `ldh test` on the interpreter; then `ldh-oracle` over gbcli. It is done when S2's programs, rewritten as `.ldh`, reproduce S2's frozen traces.
4. **Backend and R7:** `ldh-lower` and `ldh-gb` from the frozen pattern table, then `ldh build`, `ldh oracle` and `ldh measure`. Its first milestone is R7: the two edition-1 scenes at ≤ 60% of the frame, then the scroller with streaming, applying Twelfth round 14's passes in order.
5. **Runtime, assets and the rest:** `ldh-std` (kernels, text, `say`, menus), `ldh-assets` with gbcli's font kind (once gbcli builds it), variable-width fonts (Seventeenth round), the Japanese reference game, then `ldh-fmt`, `ldh-lint` and `ldh-fix`; the Python spikes retired.

The documentation layer (leaf `9fpFn0`) and the web editor (backlog) come after stage 4.

> **Direction (2026-11-14, Ben, after the cut-over):** once leaf `n3OK3g` deletes the old walk's typing, the checker takes findings only: no further investment, and the dataflow port (`gWYQ9r`) is parked unless the measurement after `n3OK3g` makes a strong case. Then close stage 3 starting with the oracle (`40M92g`), which the backend needs as its test harness, and start stage 4 aimed straight at R7 (the two edition-1 scenes at ≤ 60% of the frame, measured early) rather than a broad backend. Why: R7 is now the thinnest evidence, and ldh-check is already two thirds of the workspace (63,097 of 94,687 lines of `crates/*/src`, `find … -name '*.rs' | xargs cat | wc -l`).

> **Direction (2026-11-14, Ben, forty-third session):** the oracle's Pong half landed (`40M92g`); the camera and drawing leaf `qNbiK8` comes next, beside the rest of `n3OK3g`, to unblock the platformer's half of the oracle and stage 3's gate, before stage 4.

> **Direction (2026-11-14, Ben, forty-fourth session):** the music app (05-kernel-sequencer.md's four scenes) is one of edition 1's example programs, beside the platformer and the others (rulings ▸ Eighty-fourth round). It brings `std.sound`, `std.sequencer`, `voices`, `goto … seamless fade`, sprite parts and an actor's canvas into edition 1; leaf `noCeEH` details where each lands in stages 3 to 5.

> **Closed (2026-11-28, ninety-sixth session):** edition 1 is complete; the evidence, the one residual (the music app's packaging and art) and the work moved after it are in [the closure note](2026-11-28-edition-1-closure.md). Post-gate work lives under job root `MpVDjT`, not here.

> **Direction (2026-11-15, Ben, fiftieth session):** once the Eighty-ninth round's agents merge, go to stage 3's gate (`S3D3wv`) and then stage 4 aimed at R7. Edge cases that do not block the gate or R7 (new open questions, review nits outside the path, the file-length split, the language additions) are filed and left for later rather than built at once. Ben: "There will always be more nits to fix."

## The tasks

```yaml
tasks:
  - title: Implement LoadHigh edition 1
    desc: |
      The Rust toolchain of design part 07 for edition 1, staged by the plan in project/2026-11-09-edition-1-plan.md. Ruled go on 2026-11-09 (project/2026-11-09-conviction-review.md; rulings ▸ Twentieth round).
    children:
      - title: Bootstrap the Cargo workspace and the pre-commit hook
        ref: ws
        desc: |
          Why: every later leaf builds in this workspace; nothing in the repo is Rust yet.

          What: a Cargo workspace at the repo root with the crates of design part 07 ▸ Rust workspace (ldh-syntax, ldh-check, ldh-tables, ldh-target, ldh-interp, ldh-lower, ldh-ir, ldh-gb, ldh-std, ldh-diag, ldh-lint, ldh-fix, ldh-fmt, ldh-assets, ldh-oracle, and the ldh binary), each an empty library with one passing test, except ldh, which prints the 40-line primer stub. Add a pre-commit hook running cargo fmt --check, clippy with -D warnings and cargo test, modeled on ../gbcli/scripts/hooks/pre-commit, keeping the existing Python suites running until they retire. Record the build cost (a cold and a warm cargo test) in the AGENTS.md head, as delegation.md asks.

          Already decided: dependencies are serde, serde_json and gbcli's protocol crate (path dependency) only; ask Ben before any other (07 ▸ Dependencies). The core crates do no I/O (07 ▸ Portability), so only ldh-assets, ldh-oracle and ldh may use std::fs, std::process or the clock: add a check that fails the build otherwise (a test that greps the core crates' sources is enough).

          Out of scope: any crate's real content.
        criteria:
          - cargo test passes in the workspace, and the hook runs fmt, clippy and the tests, with a test refusing I/O in core crates
          - AGENTS.md's head names the workspace and its cold and warm build times
      - title: Freeze the spike outputs as test fixtures
        ref: fix
        blockedBy: [ws]
        desc: |
          Why: rulings ▸ Twentieth round 2 retire Python in favor of Rust, with the spikes' outputs as the data the Rust crates must reproduce. Freezing them first means no Rust code is written against a moving reference.

          What: a fixtures/ tree, data only, with a README naming where each set came from (spike, commit, command):
          - parse: the S4 corpus (spikes/s4/*.ldh) and every fenced ldh block in project/design/*.md, each expected to parse;
          - diagnostics: every check_code input in scripts/test_ldh_grammar_check.py with its expected code and position, as one file per case or a JSON list, plus spikes/s6/errors/*.ldh with the codes S6's diagnostics.md gives them;
          - traces: S2's JSONL traces (Pong under its key scripts, the platformer, the event, DAS, numeric and r13 cases), with the key scripts and layouts that produced them.

          Already decided: the fixtures are data, never Python to call. A trace fixture that depends on interp.py behavior a ruling has since changed (suspension before leaf 24xAuE lands) is regenerated after that leaf, not frozen wrong.

          Seams: scripts/test_ldh_grammar_check.py, spikes/s2/run_all.py, spikes/s4, spikes/s6.

          Risks: some checker tests assert only a needle, not a full message; freeze what they assert, and note which ones have no exact position.
        criteria:
          - fixtures/ holds the parse, diagnostic and trace sets with a provenance README, and a cargo test enumerates each set (empty assertions allowed until the crates exist)
      - title: 'ldh-diag: the diagnostic type, codes and rendering'
        ref: diag
        blockedBy: [ws]
        desc: |
          Why: every front-end crate reports through it, and design part 08 is the catalog it implements.

          What: the Diagnostic type (code, severity, primary and secondary spans, message, remedy, fix edits), the code catalog from design/08-diagnostics.md as a typed enum, not strings, and text and JSON rendering, with the same bytes in a pipe and a terminal and color only on request (07 ▸ Verbs).

          Already decided: warnings never change exit codes unless --deny-warnings; cycle budgets are warnings (Twelfth 25). Each code's message and remedy come from 08's rows.

          Out of scope: which checks emit which codes (ldh-syntax, ldh-check).
        criteria:
          - every code row in 08 exists in the enum, a test renders one diagnostic of each severity in text and JSON, and a test fails if 08 gains a code the enum lacks
      - title: 'ldh-syntax: lexer, newline rule, parser and lossless CST'
        ref: syn
        blockedBy: [diag, fix]
        desc: |
          Why: the front end's first half, and R4's evidence (the corpus parses, conflict-free in the Lark spec) must hold for the real parser.

          What: a hand-written lexer and recursive-descent parser producing a lossless CST (every byte, comments and whitespace included, for ldh-fmt and ldh-fix) and an AST over it. It implements design/02-grammar.md: the newline-termination rule, the reserved words and contextual keywords, `else` and `with` sharing a line with the `}` before them, and error recovery that keeps parsing after a mistake, so one file can report several errors.

          Already decided: no parser generator or CST crate (07 ▸ Dependencies). scripts/ldh.lark is the specification: every construct it accepts, the parser accepts. The syntactic diagnostics the Python checker gives (D-RESERVED-NAME, D-CONST-SPELLING, D-ELSE-ON-NEW-LINE, D-CALLABLE-NOT-TOP-LEVEL, D-SCENE-SETTING-IN-ACTOR, D-MAP-OUTSIDE-SCENE and the rest of ldh_grammar_check.py's list) come from this crate or ldh-check, with the same positions.

          Seams: fixtures/parse and fixtures/diagnostics (leaf fix); ldh-diag.

          Risks: the Lark grammar is LALR; a recursive-descent parser can drift from it silently. Guard with a test that parses every fixture and, while Python remains, a script comparing accept/reject on a generated sample against ldh_grammar_check.py.
        criteria:
          - every fixtures/parse program parses, and the CST reprints every one byte for byte
          - every syntactic case in fixtures/diagnostics gives its expected code at its expected position
      - title: 'ldh-check: resolution, types and effects'
        ref: chk
        blockedBy: [syn]
        desc: |
          Why: the front end's second half; it produces the typed AST that the interpreter and the backend consume, and the diagnostics agents learn from.

          What: name resolution and scopes (03 ▸ Scopes), the type system of design/03-types.md (integers, fx and px, records, unions and enums, asset handles, protocols, inout with exclusivity), the effect facts (writes, reads, waits; the three-valued waits fact that decides trail shapes, 06 ▸ Trails), and the CFG checks (loops must wait or be bounded; unreachable code), each with the codes design/08-diagnostics.md assigns.

          Already decided: everything in 03, 04 and 08 as revised through the Nineteenth round. The ruled Python checker behaviors carry over through fixtures/diagnostics.

          Open questions: 03 and 08 may disagree in places nobody has exercised; record each as an open question in design/11-open-questions.md with a recommendation, rather than choosing silently.

          Risks: the largest leaf of the stage. Split it with job split when the first piece lands if it outgrows one agent (resolution and types, then effects and the CFG).
        criteria:
          - every typing case in fixtures/diagnostics and every S6 error program gives its expected code, and the S4 corpus checks clean
      - title: 'ldh check, and R8 measured'
        ref: cli
        blockedBy: [chk]
        desc: |
          Why: the first verb an agent uses, and R8 (check and test fast enough for a tight loop) was accepted unmeasured until the front end exists (Fourteenth 8; spike S8 in design part 10).

          What: the ldh binary with `ldh check [path] [--deny-warnings]` and `--json`, exit codes per 07 ▸ Verbs, tested by driving the binary against fixtures in a temp directory. Then run S8 as part 10 registers it, and record the result as a dated finding and a row update in the results table.

          Out of scope: every other verb.
        criteria:
          - binary tests assert ldh check's bytes and exit codes on clean and failing fixtures
          - S8's figures are recorded against its pre-registered criterion in a dated finding, with the command that reproduces them
      - title: Detail stage 3 (interpreter and oracle) from what stage 2 taught
        ref: d3
        blockedBy: [cli]
        desc: |
          Why: stage 3's leaves depend on the typed AST's real shape and on how fixtures/traces froze.

          What: write leaves for ldh-tables, ldh-target, ldh-ir's traces, ldh-interp, ldh run/trace/test on the interpreter, the S2 programs rewritten as .ldh, and ldh-oracle over gbcli, with the stage criterion that S2's frozen traces are reproduced. Load them with job import --parent under this root.
        criteria:
          - stage 3's leaves are imported under this root, each restating its rulings
      - title: 'Stage 4 placeholder: backend, build, oracle and measure, with R7 first'
        ref: s4
        blockedBy: [d3]
        desc: |
          Placeholder, detailed after stage 3. ldh-lower and ldh-gb from spikes/patterns.md (the frozen pattern table); ldh build, oracle and measure. First milestone: R7's gate, the two edition-1 scenes at ≤ 60% of 17,556 M-cycles, then the scroller fitting with streaming, applying Twelfth round 14's passes (a)–(e) in order (conviction review ▸ Conditions on go).
        criteria:
          - a detail pass has replaced this placeholder with leaves
      - title: 'Stage 5 placeholder: std, assets, fonts, fmt, lint, fix, and retiring Python'
        ref: s5
        blockedBy: [s4]
        desc: |
          Placeholder. ldh-std (kernels, text, say, menus), ldh-assets with gbcli's font kind (project/2026-11-09-pixel-fonts-response.md), variable-width fonts (rulings ▸ Seventeenth round), the Japanese reference game with Misaki imported through BDF, ldh-fmt, ldh-lint and ldh-fix, and deleting each Python spike once Rust reproduces its data.
        criteria:
          - a detail pass has replaced this placeholder with leaves
```
