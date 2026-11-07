# LoadHigh: toolchain and CLI

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). Binding guide: `agents-md/modules/cli-design.md` (house CLI rules). Sibling: gbcli, whose protocol `ldh` speaks.

## Rust workspace

```
loadhigh/
  crates/
    ldh-syntax     lexer, parser, lossless CST, AST; no I/O
    ldh-check      resolution, types, effects (writes/waits), CFG checks → typed AST + diagnostics
    ldh-lower      typed AST → LIR; layouts, schedules, banks
    ldh-ir         the LIR types (serde), the math tables (SIN/ATAN/rand), the trace types
    ldh-vm         LIR interpreter, two-instance link pairing, budget model, test runner
    ldh-gb         LIR → RGBDS asm; the runtime's asm as embedded files; .sym emission
    ldh-std        the std modules and kernels as embedded .ldh sources, plus their tests
    ldh-assets     asset manifest: resolves names to files, computes handles, calls gbcli for conversion
    ldh-lint       lint catalog over typed AST and LIR
    ldh-fix        machine-applicable edits (from diagnostics and lints) and edition migrations
    ldh-fmt        CST → canonical text
    ldh-diag       Diagnostic type, codes, rendering (text and JSON), remedy strings
    ldh-oracle     drives gbcli by its protocol; compares traces
    ldh            the thin executable: argv → library calls → output; holds no decisions
```

- **Library + thin executable:** every verb is a function in a library crate with a typed input and a typed result; `crates/ldh` renders. Tests drive the binary against fixtures in a temp directory, asserting bytes and exit codes (cli-design ▸ Building one).
- **Shared types across the gbcli seam:** `ldh-oracle` and `ldh-assets` depend on gbcli's `protocol` crate (path dependency while the two repos are siblings; a git dependency pinned to a commit once either moves) and build its `Request`/`Op` structs directly. `ldh` never defines a twin of a gbcli wire type. The reverse never happens: gbcli does not depend on `ldh`. The one type that flows *to* gbcli, the symbol table, is RGBDS's `.sym` format, which gbcli already reads.
- **Dependencies** (each needs Ben's ask-before-adding): `serde`/`serde_json` (the protocol crate already needs them); nothing else planned. Argument parsing is hand-written over `std::env::args`, as gbcli's Q5 leans; no `clap`. PNG decoding is gbcli's problem (it calls `rgbgfx`).
- **Future LSP:** `ldh-syntax` + `ldh-check` + `ldh-diag` are already position-aware and incremental per file; an LSP is a new thin executable, not a refactor.

## Verbs

`ldh <verb> <target> [args] [--flags]`. Target is a game directory (default `.`) or a file. `--json` on every verb gives the typed result; the same bytes in a pipe and a terminal; no color unless `--color`.

| class | verb | does | exit |
|---|---|---|---|
| Help | `ldh` | the primer: what it is, verbs by class, the first command (`ldh new mygame && ldh run mygame --ticks 120 --shot first.png`); ≤ 40 lines | 0 |
| Help | `ldh help <topic>`, `<verb> --help` (one worked example each), `recipes`, `schema <grammar|ir|trace|test|diagnostics>`, `doctor`, `version` | no preconditions | 0 |
| Read | `check [path]` | parse, type, effects, budgets that need no build; prints diagnostics | 0 none; 1 findings |
| Read | `lint [path] [--only CODE] [--deny CODE]` | the lint catalog | 0 / 1 |
| Read | `budget [path] [--wram] [--rom] [--oam] [--vram] [--writes] [--cycles]` | the static report (06-compilation ▸ Budgets) | 0; 1 if any budget is over |
| Read | `ir [path] [--scene S] [--script T]` | the LIR, text or `--json` | 0 |
| Read | `fmt --check` | would the formatter change anything | 0 / 1 |
| Act | `new <name> [--kernel platformer|grid|topdown|shmup|battle|blocks]` | a game that checks, runs and builds; one example per genre ships here | 0 |
| Act | `fmt [path]` | rewrite in canonical form; prints the files it changed | 0 |
| Act | `fix [path] [--only CODE] [--edition N] [--dry-run]` | apply machine-applicable fixes and migrations; prints a one-line-per-edit report | 0; 3 if the file changed since `--rev` |
| Act | `run <path> [--ticks N] [--keys "A@10 -A@12 …"] [--keys-file f] [--scene S] [--seed N] [--sram f] [--shot out.png] [--trace out.jsonl] [--state]` | interpret; `--shot` renders the logical view (tiles + sprites, no raster) to PNG; `--state` prints the compared state at the end | 0; 1 if a debug check fired (overflow, bounds, lag) unless `--allow-debug` |
| Act | `test [path] [--only ID] [--on interp|rom|both]` | run `test` blocks on the interpreter and, with `--on rom`, build and run the same inputs in gbcli, checking `expect`s through reads | 0 all pass; 1 any fail |
| Act | `build <path> [--out dir] [--target dmg|gbc|both]` | emit asm, run `gbcli build` by protocol, return the ROM path and the `.sym` | 0; 4 if gbcli failed to build (its diagnostic, mapped to `.ldh` lines, attached) |
| Act | `trace <path> --ticks N [--keys …]` | the interpreter's JSONL trace | 0 |
| Act | `oracle <path> --ticks N [--keys …] [--seed N]` | build, run both sides, compare tick by tick; print the first divergence | 0 agree; 1 diverge (first tick, field, both values, LIR block); 5 gbcli missing |
| Act | `measure <path> [--scene S] [--ticks N]` | gbcli's cycle profile attributed to LIR blocks beside the static estimate | 0; 1 if any tick overran |
| Act | `fuzz <path> --ticks N --runs K [--seed N]` | random inputs on the interpreter; reports debug checks, lag, unreached scenes/handlers; writes a `--keys-file` reproducer per finding | 0 / 1 |
| Act | `play <path>` | **deferred**: see Open questions; edition 1 says "build, then open the ROM in SameBoy" | 5 |

Assertion verbs (`check`, `lint`, `budget`, `test`, `oracle`, `fmt --check`) return 1 on a finding so `&&` branches. Everything that waits has a budget (`--ticks`, `--runs`, a 60 s wall guard that says it is not reproducible) and ends with exit 3 on exhaustion.

**Exit codes** are the house table verbatim (0 success / 1 clean negative / 2 usage / 3 conflict or budget / 4 target unreadable or unbuildable / 5 environment). `ldh help exit-codes` prints it.

**Revisions.** `check`, `lint` and `budget` print a content hash of the inputs (`rev: h-3f9a…`); `fix` and `fmt` accept `--rev` and refuse with exit 3 if the files changed, so an agent that reasons about a diagnostic and then fixes never edits a file it hasn't seen.

**Identity.** `--as <name>` or `LDH_AS` is recorded in `ldh`'s append-only log (`.ldh/events.jsonl`: verb, args, rev before/after, result) for every mutating verb (`new`, `fmt`, `fix`, `build`). `ldh undo` reverts the last `fix`/`fmt` for an identity from the log's stored diffs, refusing on a rev mismatch.

## `ldh test`: acceptance behaviors in the language

```ldh
test X1 "camera holds until the hero passes x 96" in Level1 {
  hold right for 40
  expect camera.x == 0
  hold right until Hero.pos.x + 8 > 96 within 200
  tick 30
  expect camera.x == Hero.pos.x + 8 - 96
}
test R4 "a save round-trips" in Overworld {
  gold = 77; save(0)
  gold = 0
  expect restore(0) and gold == 77
}
```

- Test statements: `press b [, b…]` (one tick, with the press), `hold b for N`, `hold b until cond within N`, `tick N`, `release b`, `expect cond` (fails with both sides' values), `expect within N: cond` (polls each tick), `expect lag == 0`, `expect oam.max_per_line <= 10`, `screen "file.png" masking sprites|hud|edits` (gbcli screenshot diff, `--on rom` only; the scroller's X2), `set x = e` (any field), `seed N`, `sram "file"`.
- `in Scene` starts the test there with the scene's defaults; without it, from `start`.
- The spec's acceptance behaviors are transcribed into the nine example games as `test` blocks; they're the corpus for S4 and the regression suite for the toolchain.
- `--on rom` runs the identical input script through gbcli (`run --keys …`), reads the compared state through the `.sym`, and evaluates `expect`s on the interpreter's side against the ROM's values; so a test that passes on the interpreter and fails on the ROM is an oracle failure, reported as such, not as a game bug.

## How `ldh` talks to gbcli

`ldh` spawns `gbcli serve` and speaks JSON Lines over stdio using gbcli's `protocol` crate types: `build` (asm → ROM), `run` with `--keys` tokens and `until "u32[wTicks] >= N"`, `read` on symbol expressions for the trace, `shot` for `screen` assertions, `measure` for cycles, `checkpoint`/`restore` to bisect a divergence (binary search over ticks reuses one session). `ldh doctor` checks `gbcli` on `PATH` and its protocol version (a `version` op; a mismatch is exit 5 with "install gbcli ≥ x"). Every gbcli error (`code`, `remedy`) is passed through verbatim with `ldh`'s own line mapping prepended, never rewritten (one truth about the failure).

## Determinism

The same inputs produce the same bytes: `check`, `build` (the asm is byte-stable: sorted symbol tables, no timestamps; the ROM's header checksum is a function of content), `run`, `trace`, `test`, `oracle`'s report. Golden tests pin `ldh` primer output, every diagnostic's rendering, the Pong ROM's bytes for a fixed toolchain version, and a 600-tick trace of each example game.

## The agent loop this is built for

```
ldh new rpg --kernel battle   →  edit  →  ldh check . && ldh test .   →  ldh fix . ; ldh fmt .
→  ldh build . && ldh test . --on rom   →  ldh oracle . --ticks 3600   →  ldh measure .
```

`check` and `test` on the interpreter must be sub-second for a 2,000-line game (risk R8: measured in S8); `build` is bounded by RGBDS plus `ldh-gb`.
