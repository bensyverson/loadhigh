# LoadHigh: diagnostics, lints, fixes and formatting

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). Every item in the catalogs cites the bake-off mistake it is grounded in (file:line under `project/bakeoff/`; `S` = `strain.md`, `T` = the `.tick` file), from the mistake inventory gathered for this design. The goal is testable: **an agent fixes a diagnosed error in one turn** (spike S6's criterion).

## Style guide for messages

1. **Name the thing by its path, say what happened, say the next command or edit.** `rpg.ldh:234 in task walk: calling task arrive() with await adds no tick, but arrive never waits. Declare it proc (ldh fix --only D-TASK-NEVER-WAITS).`
2. **Show the value, not the type name alone.** For arithmetic: `0.05 is not exact in fx; using 0.05078125 (13/256). Neighbors: 0.046875 (12/256).`
3. **One diagnostic per cause.** Error recovery suppresses cascades: an unresolved name reports once and types as `error`, which unifies with anything.
4. **Every code has a remedy string, and a test enumerates the catalog** asserting each remedy is non-empty and each example message renders byte-for-byte (gbcli does the same for its error codes).
5. **Machine-applicable fixes are marked** `fixable` and carry the edit (range + replacement) in `--json`; `ldh fix` applies them. A fix must never change meaning silently: fixes that change behavior (saturating add, making a `var` a scene field) are *suggestions* an agent applies with `--only CODE`.
6. **Positions are `file:line:col`** plus the enclosing item (`in actor Hero, handler on hit Walker`), because agents navigate by item name more than by line.
7. **Warnings go to stderr as `warning:` lines; `--json` puts them in `warnings`.** stdout stays the API.
8. **Severity words:** `error` (won't compile), `warning` (compiles; probably wrong), `lint` (compiles; style or risk), `note` (context attached to another diagnostic).

## Diagnostics catalog (starter)

Codes are stable identifiers; the number is never reused. `fixable` means `ldh fix` applies it.

| code | message (example) | remedy | grounded in |
|---|---|---|---|
| D-TASK-NEVER-WAITS `fixable` | `task arrive never reaches a wait on any path` | `declare it proc; call it without await` | rpg/S:42, shmup/T:191-200 |
| D-TASK-WITHOUT-AWAIT `fixable` | `step is a task; calling it without await discards its waits` | `write await step(d), or make step a proc` | sokoban/T:61-62 |
| D-AWAIT-NOT-TASK `fixable` | `await on proc control(), which cannot wait` | `drop the await` | round3/respawn.tick:9 |
| D-PROC-WAITS | `proc hurt reaches wait at :3 via say` | `declare it task and call it with await` | — |
| D-FN-IMPURE | `fn score_text writes field msg at :2` | `make it a proc, or return the value` | blocks/T:174-178 |
| D-LOOP-WITHOUT-WAIT | `loop in scene Play can run forever within one tick: the path if leading { … } reaches the loop head without a wait` | `add yield on that path, or wait until` | blocks/T:442-466, survey ▸ Céu |
| D-RACE-BRANCH-NEVER-WAITS | `race branch 2 contains only every frame, which does not block; the race would end at once` | `move the handler outside the race, or wait until … in the branch` | platformer/S:25 |
| D-RECURSION | `task walk calls itself via step` | `use a loop with a bound, or a ring` | 03-types |
| D-INEXACT-LITERAL (warning) `fixable` | `0.05 is not exact in fx; using 0.05078125 (13/256); neighbor 0.046875 (12/256)` | `write 0.05078125, or 13/256` | raster/S:21,36,65 |
| D-LITERAL-RANGE | `144 does not fit fx (max 127.996) in vel.x` | `use px, or a smaller value` | topdown/S:98, shmup/S:19 |
| D-NARROWING | `assigning i16 to u8 field hp loses bits` | `write as u8 (interpreter-checked) or as! u8 (wraps)` | shmup/S:86 |
| D-SIGNED-INTO-UNSIGNED | `atk * 2 - def is i16 and may be negative; dmg is u8` | `clamp it: max(0, …) as u8` | rpg/S:251, battle.tick:35 |
| D-SHIFT-SIGNED-DIVIDE (warning) | `curve >> 8 on a signed value rounds toward −∞; / 256 rounds toward zero` | `write / 256 if you meant division` | raster/S:14 |
| D-MATCH-NOT-EXHAUSTIVE `fixable` | `match on Action misses Heal, Run` | `add the arms (fix inserts them with todo bodies)` | ruling 1 |
| D-OPTIONAL-UNCHECKED | `w may be none here (spawn in walkers can fail)` | `use spawn … else { }, or if let w = …` | shmup CANNOT, scroller/T:147 |
| D-OPTIONAL-VALUE | `u8? is not a type; only actor references are optional` | `use a union or a sentinel` | — |
| D-KIND-NOT-SINGLETON | `Walker.pos: Walker is spawned in a loop at :31, so there may be several` | `use a pool and a reference` | calibration ▸ Tick |
| D-SHADOWS-FIELD | `local cpu shadows field cpu` | `rename one` | calibration ▸ Tick name clash |
| D-FRAME-FIELD-CLASH | (none: separate namespaces) | — | scroller/S:26, platformer/T:144/164 |
| D-UNKNOWN-FRAME `fixable` | `sprite hero has no frame run3; nearest: run1, run2` | `use run2, or add the frame to the sheet` | 09-assets |
| D-UNKNOWN-NAME | `hurt is not declared; nearest: hurt_t, Hurt` | `declare it, or fix the spelling` | round3/respawn.tick:11 |
| D-AMBIGUOUS-NAME | `step: std.grid.step and std.platformer.step both imported` | `write grid.step or platformer.step` | cli-design |
| D-TEMPLATE-HOLE-NOT-ADDRESSABLE | `template stored in msg has hole {atk * 2}, which has no address` | `let d = atk * 2 first` | rpg/S:154 |
| D-TEXT-OVERFLOWS (warning) | `"{name} takes {d} damage." can expand to 26 columns; the message box is 18` | `shorten, or messages rows 4` | rpg/S:250 |
| D-WAIT-ZERO | `wait 0 waits nothing` | `delete it, or yield` | — |
| D-LINK-TWICE | `link() called twice in one tick: Play's handler and the handshake` | `goto takes effect next tick; call link once per owner` | blocks/S:91 |
| D-EVENT-CYCLE | `emit Hit → on Hit emits Hit` | `break the cycle` | 04-semantics |
| D-ROM-INTO-RAM | `assigning table row foes.SLIME (ROM) into field stats` | `copy the fields you change` | shmup/S:69, topdown/S:81 (aliasing) |
| D-WRITES-EXCEED-BUDGET | `blit title_pic writes 360 tiles in one tick; the budget is B=N outside a cut` | `wrap it in cut { }` | scroller X7, rpg blit |
| D-WRAM-OVERFLOW | `scene Level1 needs 9,120 bytes; 8,192 available. Largest: pool walkers 2,304 (6 × 384)` | `shrink a pool, or move fields to var` | — |
| D-ROM-OVERFLOW | `bank 3 overflows by 1,200 bytes: map level2 (9,000) …` | `bank N on a map, or split the scene` | scroller banks |
| D-ASM-UNDECLARED-ACCESS | `asm present_road writes wCamX, not in writes []` | `add it to writes` | NESFab employs |
| D-MAP-EDITS-OVERFLOW (runtime, interpreter) | `map level1 recorded 65 edits; capacity 64` | `map … edits 128` | 05-runtime |

## Lint catalog (starter)

Lints are on by default at `lint` severity; `--deny` promotes one to an error in CI.

| code | finds | grounded in |
|---|---|---|
| L-COUNTER-WRAP | `-=` on an unsigned field in a handler with no guard (`hp -= 1` while `when hp == 0` is waiting) | shmup/T:138-140 |
| L-KILL-AFTER-AWAIT | `kill` after an `await` in a `when`/`on hit` handler: the trigger keeps firing meanwhile | shmup/T:155-157 |
| L-HANDLER-WAITS | an `on hit`/`on press` handler that waits: triggers during the wait are dropped | shmup/S:27, topdown/S:63 |
| L-HIT-EDGE-WANTS-LEVEL | `on hit` where the body re-checks an invulnerability timer: sustained overlap won't re-fire | shmup/S:28 |
| L-EVERY-AWAIT-CADENCE | `every N { await t() }` where `t` waits M: the effective period is N (not N+M); informs | shmup/T:162 |
| L-LINK-NOT-FIRST | a `link` call in a handler that isn't the owner's first | blocks/T:498-500 |
| L-VAR-RESET-IN-SCENE | a `var` assigned at a scene's start and read only in that scene | blocks/T:479-489, platformer/S:66 |
| L-WAIT-IN-LOOP-NO-GUARD | `wait N` inside a scene loop while a `suspend others` task exists elsewhere (the author may want `suspend`) | topdown/S:22 |
| L-SPAWN-ORDER-DEPENDENCE | two actor kinds whose handlers read each other's `pos` in the same phase | scroller/S:27 |
| L-DIVIDE-IN-LOOP | non-constant `/` or `%` in `every frame` | cost (06) |
| L-SHARED-CURSOR | two `menu` results assigned to one field | rpg/S:45,133 |
| L-SAVE-WITHOUT-HAS | `restore` with no `has_save` check in the scene | rpg/S:274 |
| L-TEXT-ON-BG-SCROLLING | `text … on bg` in a scene with a moving camera | shmup/S:20 |
| L-HARDCODED-MAP | an actor passing a map literal where its scene has a current map | topdown/T:153 |
| L-INEXACT-DEFAULT-FIELD | a field default that is an inexact fx literal (same as D-INEXACT-LITERAL, but at declaration) | raster |
| L-LONG-FILE | a module over 400 lines | house principle |
| L-UNUSED | unused fields, consts, frames, sfx, tests never referenced | — |
| L-MAGIC-NUMBER | the same non-trivial literal three times in one module | strongly typed principle |
| L-SATURATE-SCORE | `+=` on a `u32` named `*score*` without `+|=` | ruling 3 |

## `ldh fix`: fixes and editions

- **Fixes** are the `fixable` diagnostics and lints: each carries an edit; `ldh fix` applies all (or `--only CODE`), re-checks, and refuses to apply a fix whose re-check introduces a new error (reported as `skipped: would introduce D-…`). Output: one line per edit, `file:line code → replacement`. `--dry-run` prints the diff. `--rev` guards against concurrent edits (07-toolchain).
- **Editions.** `game { edition: 1 }` pins the language version. An edition is a frozen grammar+semantics; a new edition ships with a migration table (`rename keyword X→Y`, `rewrite construct A as B`) that `ldh fix --edition 2` applies, Go-fix style, then bumps the manifest. A program is always compiled under its own edition, so old games keep building with new toolchains. Semantics changes that cannot be migrated mechanically (a changed default order) are refused with a list of the sites to review.
- **What fix never does:** change a numeric result without a `--only` opt-in, delete code, or reorder handlers (order is meaning).

## `ldh fmt`: one canonical form

- 2-space indentation; one statement per line (the formatter splits `a; b`); `{` on the same line; `} else {` joined; one blank line between items, none inside handlers shorter than 8 lines; aligned table columns (right-aligned numbers, left-aligned names); map literals untouched; trailing commas removed; spaces around binary operators and after commas; `and`/`or` never wrapped before the operator; a line over 100 columns is wrapped after the lowest-precedence operator or after a comma.
- Comments are preserved in place; a comment on its own line stays on its own line.
- Field, handler and script order inside an actor is *not* reordered (handler order is semantic), but the formatter errors (`fmt --check` exit 1 with D-ORDER) when fields follow handlers, since the grammar requires fields first.
- The formatter is idempotent and golden-tested on the nine games; `fmt --check` is part of `ldh test`'s default run for the std library.

## Error recovery and "fix in one turn"

The learnability spike (S6) measures: given a program with k injected errors, how many `ldh check` → edit turns a fresh agent needs. The design target is one turn for any single diagnostic in the catalog and ≤ 2 for a file with five. What makes that plausible: positions name the item, remedies are concrete, cascades are suppressed, and `--json` hands the agent the exact edit.
