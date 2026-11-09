# LoadHigh: toolchain and CLI

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). Binding guide: `agents-md/modules/cli-design.md` (house CLI rules). Sibling: gbcli, whose protocol `ldh` speaks. The verbs below are edition 1's; what the [index](../2026-11-07-loadhigh-design.md) ▸ Edition 1 defers is absent, not stubbed.

## Rust workspace

```
loadhigh/
  crates/
    ldh-syntax     lexer, parser, lossless CST, AST                          core
    ldh-check      resolution, types, effects (writes/reads/waits), CFG checks → typed AST + diagnostics   core
    ldh-tables     the arithmetic primitives (fx/px multiply, as, division), SIN/ATAN/rand and the line-breaking classes, one source for both executors   core
    ldh-target     the Target enum and each target's profile (screen, RAM regions, OAM limits, banks, B and E, palettes, frame rate); the one source for check, budget and the interpreter   core
    ldh-interp     typed-AST interpreter: scheduler, memory model, debug checks, framebuffer, test runner   core
    ldh-lower      typed AST → LIR; layouts, schedules, banks, the pattern table   core
    ldh-ir         the LIR types (serde) and the trace types                       core
    ldh-gb         LIR → RGBDS asm text; the hardware layer's asm as embedded files; .sym emission   core
    ldh-std        the std modules and kernels as embedded .ldh sources, plus their tests   core
    ldh-diag       Diagnostic type, codes, rendering (text and JSON), remedy strings   core
    ldh-lint       lint catalog over the typed AST                                    core
    ldh-fix        machine-applicable edits from diagnostics and lints                core
    ldh-fmt        CST → canonical text                                               core
    ldh-help       topics, recipes, code pages and the std reference, embedded; routing (▸ Documentation layers)   core
    ldh-assets     asset manifest: resolves names to files, computes handles, calls gbcli for conversion   host
    ldh-oracle     drives gbcli by its protocol; compares traces                     host
    ldh            the thin executable: argv → library calls → output; holds no decisions   host
```

- **Library + thin executable:** every verb is a function in a library crate with a typed input and a typed result; `crates/ldh` renders. Tests drive the binary against fixtures in a temp directory, asserting bytes and exit codes (cli-design ▸ Building one).
- **Portability (the `core` column).** The core crates do **no I/O, spawn no processes, and assume no threads and no wall clock**: they take source text and byte slices in and hand structures out, so they compile to `wasm32` unchanged. The interpreter does not draw: it hands out a 160×144 framebuffer (and the audio event list) per tick, and a host renders it to a PNG (`ldh run --shot`), a terminal or a canvas. Only the `host` crates touch files, `gbcli serve` and the clock. This is what keeps the browser IDE in `project/backlog.md` possible without designing it now; the house principle is library + thin executable, and a core that cannot run without a filesystem is not a library.
- **The target seam** ([06-compilation.md](06-compilation.md) ▸ The target seam). `ldh-gb` is the only crate that knows the SM83 or RGBDS; `ldh-assets` keeps its gbcli conversion calls in one module; `ldh-oracle` keeps comparison (target-neutral, over the trace types in `ldh-ir`) apart from driving gbcli (its harness). A second target adds a backend crate, a converter module and a harness module beside these, and a profile in `ldh-target`; no other crate changes. The interpreter's framebuffer size comes from the profile, not from 160×144.
- **Shared types across the gbcli seam:** `ldh-oracle` and `ldh-assets` depend on gbcli's `protocol` crate (path dependency while the two repos are siblings; a git dependency pinned to a commit once either moves) and build its `Request`/`Op` structs directly. `ldh` never defines a twin of a gbcli wire type. **`ldh-check` depends on it as well, for the composition table** that normalizes strings to NFC ([02-grammar.md](02-grammar.md) ▸ NFC), and `ldh-assets` for `FontAsset` ([09-assets.md](09-assets.md) ▸ Fonts); the table is data, so `ldh-check` stays a core crate (**Revision 12 (2026-11-09, rulings ▸ Twenty-first round 3):** new; publishing the table there, with the kana voicing marks, is an ask of gbcli). The `--keys` grammar is parsed by gbcli's own `parse_keys` into its `KeyEvent`s, so the key language cannot fork (review F20). The reverse never happens: gbcli does not depend on `ldh`. The one type that flows *to* gbcli, the symbol table, is RGBDS's `.sym` format, which gbcli already reads.
- **Dependencies** (each needs Ben's ask-before-adding): `serde`/`serde_json` (the protocol crate already needs them); nothing else planned. Argument parsing is hand-written over `std::env::args`, as gbcli's Q5 leans; no `clap`. PNG decoding is gbcli's problem (it calls `rgbgfx`); `.pix` and its codec are backlog.
- **Future LSP:** `ldh-syntax` + `ldh-check` + `ldh-diag` are already position-aware and incremental per file; an LSP is a new thin executable, not a refactor.

## Verbs

`ldh <verb> <target> [args] [--flags]`. Target is a game directory (default `.`) or a file. `--json` on every verb gives the typed result; the same bytes in a pipe and a terminal; no color unless `--color`.

| class | verb | does | exit |
|---|---|---|---|
| Help | `ldh` | the primer: what it is, verbs by class, the first command (`ldh new mygame && ldh run mygame --ticks 120 --shot first.png`); ≤ 40 lines | 0 |
| Help | `ldh help <topic>`, `<verb> --help` (one worked example each), `recipes`, `<CODE>`, `std` (▸ Documentation layers), `exit-codes`, `schema <grammar|ir|trace|test|diagnostics|tables>`, `doctor`, `version` | no preconditions | 0 |
| Read | `check [path] [--deny-warnings]` | parse, type, effects, budgets that need no build; prints diagnostics; **warnings never change the exit code** unless `--deny-warnings` | 0 no errors; 1 errors |
| Read | `lint [path] [--only CODE] [--deny CODE]` | the lint catalog | 0 / 1 |
| Read | `budget [path] [--wram] [--rom] [--oam] [--vram] [--writes] [--cycles]` | the static report (06-compilation ▸ Budgets); the cycle figure is labeled an **upper bound** and shown against 100% of the frame with a 60% headroom line (rulings ▸ Twelfth round 25), and OAM shows the spawn-derived worst beside the capacity bound (rulings ▸ Twelfth round 15) | 0; 1 if any budget is over, except the cycle bound, which never sets the exit code alone, since only `measure` can show an overrun |
| Read | `ir [path] [--scene S] [--script T]` | the LIR, text or `--json` | 0 |
| Read | `fmt --check` | would the formatter change anything | 0 / 1 |
| Read | `assets show <name> [--png out.png]` | the converted frames as text, or a contact sheet via gbcli's view | 0 |
| Act | `new <name> [--kernel platformer|grid]` | a game that checks, runs and builds; one example per edition-1 genre ships here | 0 |
| Act | `fmt [path]` | rewrite in canonical form; prints the files it changed | 0 |
| Act | `fix [path] [--only CODE] [--dry-run] [--rev h]` | apply machine-applicable fixes; prints a one-line-per-edit report | 0; 3 if a file changed since its `--rev` |
| Act | `run <path> [--ticks N] [--keys "A@10 -A@12 …"] [--keys-file f] [--scene S] [--seed N] [--sram f] [--shot out.png] [--trace out.jsonl] [--state]` | interpret; `--shot` renders the framebuffer to PNG; `--state` prints the compared state at the end | 0; 1 if a debug check fired (overflow, bounds, checked narrowing, writes over B, loop bound) unless `--allow-debug` |
| Act | `test [path] [--only ID] [--std] [--on interp|rom|both]` | run `test` blocks on the interpreter and, with `--on rom`, build and run the same inputs in gbcli, checking `expect`s through reads; `--std` runs the standard library's own tests | 0 all pass; 1 any fail |
| Act | `build <path> [--out dir]` | emit asm, run `gbcli build` by protocol, return the ROM path and the `.sym` (DMG only in edition 1) | 0; 4 if gbcli failed to build (its diagnostic, mapped to `.ldh` lines, attached) |
| Act | `trace <path> --ticks N [--keys …]` | the interpreter's JSONL trace | 0 |
| Act | `oracle <path> --ticks N [--keys …] [--seed N]` | build, run both sides, compare tick by tick; print the first divergence | 0 agree; 1 diverge (first tick, field, both values, both sides' `at` statements, and that tick's write log: each side's writes to the owner's compared fields with the statement that made each, 06 ▸ Trace; **Revision 9 (2026-11-09, fourteenth round 7)**); 5 gbcli missing |
| Act | `measure <path> [--scene S] [--ticks N]` | gbcli's cycle profile attributed to source statements through the `.sym`; **the authoritative cycle figure** (rulings ▸ Twelfth round 15); a scene-change tick behind a display-off cut is reported but not gated (06 ▸ Budgets) | 0; a tick over the frame is W-TICK-OVERRAN, a warning, so the exit is 0 unless `--deny-warnings` (rulings ▸ Twelfth round 25) |

**`ldh budget --writes` and `animtiles`** (**Revision 5 (2026-11-08)**; 04 §7 ▸ Background tile animation). Per scene, one line per declaration the scene runs, with its offset and step charge (one entry per base), and one for their worst tick, the heaviest set of declarations that step on a common tick after the compiler's stagger (04 §7 ▸ Background tile animation ▸ *Rate and offset*): `scene Cave animtiles: falls every 4 at offset 0 (cell 16, 64 + E = 69), torch every 12 at offset 1 (8x8, 16 + E = 21); no two share a tick; worst tick 69 of B = 170`. Declarations that do share ticks are named with how often, `lava every 5 meets falls every 20 ticks (rates share no factor)`, so an author sees which rate to change (**Revision 7 (2026-11-08, thirteenth round 2):** was "which rate or order to change"; offsets are now numbered in rate order, so source order decides only ties between equal rates, which are symmetric, and a reorder changes nothing). That 69 is added to the scene's worst static tick in the same report, and a worst animation tick over B, or the reset tick of a scene entered by `goto X seamless` over B, fails the report with D-ANIMTILES-OVER-BUDGET (exit 1, as any over-budget figure). (**Revision 6 (2026-11-08, twelfth round 26):** the worst tick was "all of them stepping together", `all step together every 12 ticks: 90 of B = 170`, before declarations were staggered.)

Deferred and therefore **not verbs** in edition 1 (an unknown verb is usage error 2 with the primer's verb list; nothing returns "environment" for a feature that doesn't exist, review F20): `play`, `fuzz`, `undo`, `fix --edition`, `measure --asm`, `assets export/import`. Each is in `project/backlog.md`.

Assertion verbs (`check`, `lint`, `budget`, `test`, `oracle`, `fmt --check`) return 1 on a finding so `&&` branches. Everything that waits has a budget (`--ticks`, a 60 s wall guard that says it is not reproducible) and ends with exit 3 on exhaustion. The two exhaustions are told apart, as gbcli tells them apart: a game that ran out of ticks is reproducible, and a wall guard that fired says the host was slow or the request was huge, with the remedy to retry, raise the guard or split the run. A gbcli request that hits its own guard answers error code `wall_guard` (exit 3), distinct from `budget_exhausted`, which now means only that the emulated budget ran out; `ldh` relays it as its own wall-guard exhaustion, never as a budget miss. A long `oracle`, `test --on rom` or `measure` run raises gbcli's guard for that request with the top-level request field `wall_guard_s` (1–3600 s) rather than splitting it [V gbcli protocol 5 note to ldh, 2026-11-09] (**Revision 14 (2026-11-09):** new).

**Exit codes** are the house table verbatim (0 success / 1 clean negative / 2 usage / 3 conflict or budget / 4 target unreadable or unbuildable / 5 environment). `ldh help exit-codes` prints it.

**`--target T`** is accepted from edition 1 by every verb whose result depends on the machine: `check`, `lint`, `budget`, `ir`, `run`, `test`, `build`, `trace`, `oracle`, `measure`, `assets show` and `fix`, since diagnostics depend on the target's limits. `fmt` does not take it. It defaults to the manifest's `target:`; a `--target` the manifest does not declare, or a value that is not a target this `ldh` builds, is usage error 2 listing the valid ones. Edition 1 builds exactly one, `dmg`, so `--target nes` is exit 2, never a stub (the deferred-features rule above). `ldh new` writes `target: dmg` into the manifest. `--json` results carry `target` beside `rev`.

**Revisions.** `check`, `lint` and `budget` print a content hash **per file** (`rev: src/battle.ldh h-3f9a…`), scoped as narrowly as the data allows (cli-design ▸ Reads carry a revision); `fix` and `fmt` accept `--rev` per file and refuse with exit 3 only for a file that changed, so an agent fixing two files in sequence does not fail its second edit (review F20).

**What the executable does today** (**Revision 18 (2026-11-09, leaf `7v99iF`):** new). `crates/ldh` is a library (`args`, `sources`, `check`, `rev`) and a `main.rs` that prints what `ldh::run` returns. The verb list, which verbs are built, the primer, the verb pages and the `ExitCode` type are `ldh-help`'s, so the parser, the primer and `ldh help exit-codes` read one list. Built: `ldh`, `ldh help …` (and `<verb> --help`), `ldh check`. Every other verb answers `ldh <verb> is not built yet` with exit 2, the deferred-feature rule above, and the primer's `First:` line names `ldh check` until `new` and `run` are built. `ldh check`:
- **PATH.** A directory means every `.ldh` file under it, in every folder but hidden ones (`.ldh/`, `.gbcli/`), sorted by path and named relative to it with `/`; a file is named as typed. A missing PATH, an unreadable or non-UTF-8 file, or a directory with no `.ldh` file is exit 4; a file that is not `.ldh`, a second PATH or an unknown flag is exit 2. Each error goes to stderr with a `remedy:` line.
- **Output.** ldh-diag's text rendering of every diagnostic, then `rev: FILE h-…` per file, where the rev is the 64-bit FNV-1a hash of the file's bytes in 16 hex digits (a version tag, not a defense against forgery). `--json` prints one line, `{files: [{file, rev}], errors, warnings, lints}`. Syntax errors report alone: the checker runs only when every file parses, so a broken parse never cascades into type errors. `--deny-warnings` promotes each warning to an error before rendering.
- **Not yet:** `--target` (no `Target` type exists in `ldh-target`, and nothing reads the manifest's `target:`), so `--json` carries no `target`; `--color`.
- **`ldh help --json`** prints an error as its typed JSON on stdout, exit 2, since the JSON is the result either way; without `--json` an error is text on stderr.

**Identity.** `--as <name>` or `LDH_AS` is recorded in `ldh`'s append-only log (`.ldh/events.jsonl`: verb, args, rev before/after, result) for every mutating verb (`new`, `fmt`, `fix`, `build`). The log is what a future `undo` would read (backlog).

## Documentation layers: `ldh help`

**Status: accepted 2026-11-09 without the S12 test ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-sixth round 1); building it is leaf `9fpFn0`'s implementation leaves.** Ben asked for an easy-to-reach, CLI-first route to deeper documentation of the language and its library, like gbcli's help, topics and recipes (`gbcli help`, `gbcli recipes`, `gbcli help traps`). Before this section, the primer (S6's `spikes/s6/primer.md`, edition 3, about 1,700 tokens) was the only documentation layer tested, and nothing it mentioned had a lookup. This section follows gbcli's shape, which is already proven with agents. Every layer ships inside the binary and needs no network, game directory or build.

| layer | command | holds | size |
|---|---|---|---|
| primer | `ldh` | what it is, the verbs by class, the first command, where help lives | ≤ 40 lines |
| topic | `ldh help <topic>` | what to type for one area of the language: forms, one checked example, the traps, the codes it raises | ≤ 80 lines each |
| recipe | `ldh help recipes [<word>]` | goal → smallest complete code → the command to see it work | ≤ 25 lines each |
| verb | `ldh <verb> --help` (= `ldh help <verb>`) | flags, exit codes, one worked example | as gbcli |
| code | `ldh help <CODE>`; `ldh help codes` lists them | one diagnostic: the 08 catalog row, a failing example, its fix; the list is one row per code (name, severity, message) | ≤ 20 lines; the list as long as the catalog |
| reference | `ldh help std [<module>]` | every `std` declaration's signature and cost | generated |
| schema | `ldh help schema <…>` | the machine-readable schemas (as the Verbs table) | generated |

**Topics** (one per area an agent writes code in, named by what it is for, not by design part): `types` (integers, `fx`/`px`, records, unions, enums, `T?`, asset handles), `numbers` (04 §6's arithmetic, rounding, saturation, `as`/`as!`), `scripts` (`fn`/`proc`/`task`, `await`, what waits), `waiting` (`wait`, `race`/`par`, `until`, `every`), `actors` (kinds, pools, `spawn`/`kill`, `T?` across waits), `scenes` (scene settings, `goto`, `cut`, `suspend others`), `events` (`emit`, `on`, hits), `input`, `drawing` (maps, tiles, `settile`, `blit`, sprites, `anim`, `animtiles`), `text` (fonts, templates, `say`, `dialog`, `menu`), `raster`, `palettes`, `sound`, `saving`, `tests`, `hardware` (`std.hw.gb.reg`, `asm`, budgets), `traps` (code that checks and runs, then goes wrong; each with a demo program the tests run, as in gbcli), `exit-codes`. An unknown topic is usage error 2 with a nearest-name suggestion and the topic list (gbcli's `near`/`did_you_mean`). **`traps` pages** give each trap gbcli's five labeled lines: Symptom, See it (an `ldh` command), Fix, Docs (a topic or code), and Demo (a program the help crate's tests check). **`ldh help --json`** prints any page or list as the typed result (gbcli's help has no `--json`; `ldh` differs because every verb has one, and an editor can then read help without scraping). (**Revision 15 (2026-11-09):** these two sentences, and the recipe-word rule and dev-loop recipe below, are new, from the [DX note](../2026-11-09-help-layer-dx-note.md) on gbcli's help.)

**Recipes.** Format: a goal phrased as the designer would ask it ("Make an actor jump"), then the smallest complete LoadHigh program or fragment that does it, then the command that shows it working (`ldh run … --keys "A@10" --shot jump.png`). `ldh help recipes` lists the goals, one per line; `ldh help recipes jump` prints the matching recipes in full, and a word that matches none is usage error 2 with near names and the goal list, never an empty success. **The first recipe is the agent loop** (below), which the example test runs in order on a scratch directory once each verb exists, as gbcli's tests run its dev-loop recipe. The starting list has one recipe per edition-1 genre, each a playable seed of what `ldh new --kernel` ships: a Pong serve and bounce, a Sokoban push with undo, a platformer run and jump. Then common idioms: wait for a button; a countdown; spawn from a pool and kill; one actor telling another (`emit`/`on`); a scene change with a fade; a score on the HUD; a message box and a choice; save and load; a scrolling map; a raster wave; a screen flash; aim and spread bullets; animated water; play a song and a sound; write a test that presses buttons and checks state. The S4 corpus's invented names (2026-11-09 triage, leaf `MtMvWz`) mark where agents looked for exactly these.

**Codes.** `ldh help D-REF-ACROSS-WAIT` prints the catalog's message template, remedy and fix kind (from `ldh-diag`, one source), a short failing program, the diagnostic it gets, and the fixed program. This decides the leaf's `ldh explain` question: **no separate `explain` verb.** A code is one more thing `help` routes, so the verb list stays short and an agent has one door to learn. A diagnostic's long remedy may end with `(ldh help D-…)`. Every code's example is a fixture where one exists (`fixtures/diagnostics`), or is written for it.

**Where the text comes from, and how it stays in step.** It is written separately from the design parts, not cut from them. The design parts carry rationale, revisions and citations, while help says what to type, in the primer's register. Four rules keep the two in step:

1. **Every example is a test.** A test in `ldh-help`'s tests (`crates/ldh-help/tests/examples_check.rs`) takes every code block from every topic, recipe and code page and checks it through `ldh-syntax` and `ldh-check`: a recipe or topic example must check with no errors (and, once the interpreter exists, run its stated ticks without a debug check). A code page's failing example must give exactly its code at its stated position, and its fixed example must check clean. A help text that drifts from the language fails the suite.
2. **Every name a help text cites resolves.** Codes must exist in the catalog, topics in the topic list, `std` names in `ldh-std`. A test checks this, like gbcli's `check-doc-links`.
3. **Generated where a table exists.** `ldh help std` is rendered from `ldh-std`'s declarations, and code pages from `ldh-diag`'s catalog. Neither is hand-copied.
4. **Same-commit rule.** A leaf that changes a language surface updates the topic covering it in the same commit. Rule 1 catches what this misses.

**Where it lives.** A new core crate, `ldh-help`: the topic enum, recipe and topic texts as embedded files (`include_str!`), routing and rendering to typed results. `crates/ldh` prints them, keeping the thin-executable rule. It does no I/O, so the same help can later serve a web playground. Its example and name-resolution tests live in its own `tests/`, with `ldh-syntax` and `ldh-check` as dev-dependencies: the library itself never depends on the checker, and the texts sit beside the test that checks them; running each example's ticks adds `ldh-interp` as a dev-dependency there when the interpreter exists. A code page shows the failing program's code and position, not its rendered message, which only the checker can produce. Code-page examples are written short for the page's 20 lines (the S6 fixtures run 14 to 38 lines and stay the checker's own tests). `ldh help std`, `ldh help schema` and `ldh help <verb>` are usage error 2 saying the layer is not built yet, until `ldh-std`, the schemas and the argument parser exist. (**Revision 16 (2026-11-09, leaf `siXRHf`):** the crate is built; this paragraph and rule 1 above had put the tests in `crates/ldh`'s tests. An unknown code's text names the code prefixes and `ldh help --json`, which lists every code, instead of printing the whole catalog.) (**Revision 17 (2026-11-09, leaf `8H6loI`):** that pointer was wrong: `ldh help --json D-NOPE` reprints the same error as JSON, so no command listed the codes. `ldh help codes` now does, one row per code (rows over documents), and the unknown-code text points there. Topic, layer and verb names are read without case, as codes and recipe words already were, and a recipe matches on its name, its `Words:` and the content words of its goal, never on a function word such as `and` or `for`.)

> **Not adopted (Twenty-sixth round 1):** Ben declined S12; its measure is kept in `project/backlog.md` for later game-design tests.

**Pre-registered test (S12, optional, run once the topics and recipes exist).** Does a subject that can run `ldh help` invent fewer names than one with the primer alone? Method: S6's harness and specs, two arms (primer only; primer plus `ldh help` as a command written on its own line, per the S6 gotcha). Count invented names, the S4 measure: a name no design part or `std` declares, at the first `ldh check`. **Decides:** if the help arm invents at least 50% fewer names, the primer stays at its current size and points to help; if not, the gaps found go into the primer. (The 50% bar is a proposal; Ben to rule.)

## `ldh test`: acceptance behaviors in the language

```ldh
test X1 "camera holds until the hero passes x 96" in Level1 {
  hold right for 40
  expect camera.x == 0
  hold right until Hero.pos.x + 8 > 96 within 200
  tick 30
  expect camera.x == Hero.pos.x + 8 - 96
}

test R4 "a save round-trips across a power cycle" in Overworld {
  set gold = 77
  press start
  press a                      // the status menu's SAVE entry in this game
  power_cycle
  set gold = 0
  press start
  expect within 10: gold == 77
}
```

- Test statements: `press b [, b…]` (one tick, with the press), `hold b for N`, `hold b until cond within N`, `tick N`, `release b`, `expect cond` (fails with both sides' values), `expect within N: cond` (polls each tick), `expect oam.max_per_line <= 10`, `set place = e` (any field of the compared state), `seed N`, `sram "file"`, `power_cycle` (gbcli's `power_cycle` op; the interpreter resets everything but SRAM). **ROM-only statements:** `expect lag == 0`, `expect tear == 0` (the ROM's measurements; the interpreter has no timing model, so on it they are reported `rom-only`, not passed; check C5) and `screen "file.png" masking sprites|hud|edits` (gbcli screenshot diff; the scroller's X2; check n11).
- **What runs where.** Every portable statement above runs on both targets, because each is an input, a poke or read of the compared state, or a power cycle, all of which gbcli can do through its protocol; the three ROM-only ones are reported as such on the interpreter. **A test may also call game code** (`save(0)`, a `proc`); those statements are **interpreter-only**: with `--on rom` such a test is reported `skipped on rom: calls save at :2`, never silently passed (review F19). The spec's acceptance behaviors are written in the portable subset wherever a button sequence reaches the behavior, as R4 above does.
- `in Scene` starts the test there with the scene's defaults; without it, from `start`.
- The spec's acceptance behaviors are transcribed into the example games as `test` blocks; they're the corpus for S4 and the regression suite for the toolchain.
- `--on rom` runs the identical input script through gbcli (`run --keys …`), reads the compared state through the `.sym`, and evaluates `expect`s against the ROM's values; a test that passes on the interpreter and fails on the ROM is an oracle failure, reported as such, not as a game bug.

## How `ldh` talks to gbcli

`ldh` spawns `gbcli serve` and speaks JSON Lines over stdio using gbcli's `protocol` crate types [V `crates/protocol/src/request.rs` ▸ `Op`, 2026-11-07]: `build` (asm → ROM), `run` with `--keys` tokens and `until "u32[wTicks] >= N"`, `read` on symbol expressions for the trace, `shot` for `screen` assertions, `measure` for cycles, `checkpoint`/`restore` to bisect a divergence (binary search over ticks reuses one session), `power_cycle` for R4-style tests, `sym` for the symbol table. `ldh doctor` checks `gbcli` on `PATH` and its protocol version **through gbcli's `version` op**, which answers `VersionMade { gbcli, protocol, sameboy, patch_set }`; `ldh` compares `protocol` for equality with the `PROTOCOL_VERSION` it was built against (5 today: gbcli bumped it from 1 to 2 in leaf `nin31Q` for the `condition_error` stop reason and `show`'s nullable `ppu.mode`, to 3 for fonts, to 4 for a font-save fix [V gbcli `crates/protocol/src/version.rs:19`, read 2026-11-09 at ee9b3af], and to 5 for the `wall_guard` error code and the `wall_guard_s` request field [V gbcli's note to ldh, 2026-11-09]; **Revision 12 (2026-11-09):** said 1; **Revision 13 (2026-11-09):** said 2; **Revision 14 (2026-11-09):** said 4), and a mismatch is exit 5 with "install the gbcli whose protocol is N" [V gbcli `crates/protocol/src/version.rs`, `request.rs` ▸ `Op::Version`, read 2026-11-08; gbcli leaf `sUOJQb`]. `version` and `assets` are ops that need no bundle, and **`serve` now starts without one** and answers them, so `ldh doctor` and `ldh check`'s asset conversion can talk to a server before any ROM exists [V gbcli handoff 2026-11-07 thirteenth session, `e2da080`]. gbcli has an **`assets` op** (below and [09-assets.md](09-assets.md)) and **no two-machine op** [V request.rs]; the second is why link is outside edition 1. (**Revision 4 (2026-11-08):** this paragraph said `DoctorMade` carried no version and there was no `version` or `assets` op, so `ldh doctor` read `gbcli --version` on the CLI; both asks have landed.) Every gbcli error (`code`, `remedy`) is passed through verbatim with `ldh`'s own line mapping prepended, never rewritten (one truth about the failure).

gbcli is the `dmg` target's **harness**: the oracle's other side and `test --on rom`'s runner. What the oracle needs from any harness is small and fixed: build a ROM, run it with a key script to tick N, read state through the layout map, watch writes to an address and report the writer's PC (for the oracle's write log; **Revision 9**), take a screenshot, power-cycle, checkpoint and restore. A second target's harness (for the NES, an emulator with scripted input and memory reads, such as Mesen) supplies the same operations. Exit 5 reads "the target's harness is missing" and names it. The key grammar stays gbcli's `parse_keys` until a second harness exists; then `KeyEvent` moves to a crate both depend on, so the key language still cannot fork.

## Determinism

The same inputs produce the same bytes: `check`, `build` (the asm is byte-stable: sorted symbol tables, no timestamps; the ROM's header checksum is a function of content), `run`, `trace`, `test`, `oracle`'s report. Golden tests pin `ldh` primer output, every diagnostic's rendering, the Pong ROM's bytes for a fixed toolchain version, and a 600-tick trace of each example game.

## The agent loop this is built for

```
ldh new platformer --kernel platformer  →  edit  →  ldh check . && ldh test .   →  ldh fix . ; ldh fmt .
→  ldh build . && ldh test . --on rom   →  ldh oracle . --ticks 3600   →  ldh measure .
```

`check` and `test` on the interpreter must be sub-second for a 2,000-line game (risk R8: measured in S8); `build` is bounded by RGBDS plus `ldh-gb`.
