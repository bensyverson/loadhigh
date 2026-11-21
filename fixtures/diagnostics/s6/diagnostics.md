# S6 diagnostics: the catalog's messages

The messages `ldh check` prints, in the format of [08-diagnostics.md](../../../project/design/08-diagnostics.md), for S6's Wizard-of-Oz checker (rulings ▸ Second round 6): an agent on a third model applies the catalog to a file, prints each finding as below, and, when the subject runs `ldh fix`, applies the `fixable` edits and nothing else. Codes, wording and remedies are 08's; the rows below add the edit `ldh fix` makes and, for the ten programs under [errors/](./), the exact rendering. Written 2026-11-08 for leaf `rkl7BN`; revised the same day after an independent review. **Edition 2 (2026-11-09, leaf `MtKbtB`)**, for the re-run (rulings ▸ Fourteenth round 1): the checker now names reserved words and more parse-time codes, and the single-kind guard covers writes.

> **Moved from `spikes/s6/` on 2026-11-20** with [KEY.md](KEY.md), beside the ten programs (`spikes/s6/errors/`, frozen here as `NN.ldh` with their `NN.json`), when the spike folders were retired (rulings ▸ Hundred-twenty-second round 7). The study is over; this is the record of the format it tested, which `ldh-diag`'s rendering follows. The Python grammar checker it names was retired on 2026-11-12.

## How the checker finds errors

1. **Parse errors come from the grammar, not from emulating it.** Run `uv run --no-cache scripts/ldh_grammar_check.py FILE` from the repo root and report the first error it prints at its line and column. When the checker's error carries a code (D-RESERVED-NAME, D-CONST-SPELLING, D-ELSE-ON-NEW-LINE, or a check such as D-SCENE-SETTING-IN-ACTOR, D-MAP-OUTSIDE-SCENE or D-PATTERN-MISSING-PAYLOAD), or is one of the three recoveries (`else` at the start of a line, `and`/`or`/`not`, `a if c else b` or `c ? a : b`), render it with that code, from the tables below or 08's row; otherwise render it as `error: unexpected TOKEN; expected …` with no code. The checker's post-parse checks (D-SCENE-SETTING-IN-ACTOR, D-MAP-OUTSIDE-SCENE, D-PATTERN-MISSING-PAYLOAD, D-ANIMTILES-UNEQUAL-LISTS) are not parse errors: report the one the checker prints and still walk item 2. D-PATTERN-MISSING-PAYLOAD is `fixable`: `ldh fix` writes `Heal(_)`, one `_` per payload field (03 ▸ Composite types). A file that does not parse (a parse error, coded or not) gets no other finding.
2. **Type and effect errors come from S4's pre-registered checklist** ([10-risks-spikes.md](../../../project/design/10-risks-spikes.md) ▸ S4): walk it item by item over the whole file (every callable's keyword against its body; every proc call's position; every `inout` and actor argument against exclusivity; every single-kind read or write against its guard; every reference held across a wait; every arithmetic statement's result type and needed `as`; every `while` in a `fn` or `proc` bounded; every protocol conformance; every `menu targets` shape), then the budget and storage rules of 04 §7. Report every violation found, not only the first, so a missed error cannot pass silently.
3. **For a code not listed below, render 08's row verbatim**, its example message with this file's names and positions substituted, and its remedy as written. Every message below is likewise 08's wording with the file's names put in; where a wording here was new it has been added to 08's row (Revision 5 there).
4. Render only what the catalog says. Do not explain, hint, or suggest beyond the remedy.

## Rendering

```
FILE:LINE:COL in ITEM: error[CODE]: MESSAGE
  remedy: REMEDY
  fix: EDIT                      (only for a fixable finding; ldh fix applies it)
```

- `ITEM` is the enclosing item, innermost last: `actor Hero, handler on hit Slime`, `scene Play`, `fn bump`, `task blink`. Lines and columns count from 1.
- One finding per cause: a name that does not resolve reports once, and nothing downstream of it reports.
- Warnings print the same way with `warning[W-…]` and never change the exit code. `ldh check` exits 1 when any error was printed, 0 otherwise.
- A parse error stops the file at that line: the coded ones (the three recoveries D-ELSE-ON-NEW-LINE, D-LOGIC-SPELLING, D-COND-SPELLING, and D-RESERVED-NAME, D-CONST-SPELLING) print their code; any other prints `error: unexpected TOKEN; expected …` with no remedy.
- `ldh fix` prints one line per edit, `FILE:LINE CODE → replacement`, and skips an edit whose re-check would add an error (`skipped: would introduce D-…`).

## Catalog

`B` is the write budget per tick, 170 bytes, and `E` the charge per entry, 5 (04 §7; S3(a)).

### Keywords and effects (R9 counts these)

| code | message | remedy | fixable edit |
|---|---|---|---|
| D-TASK-NEVER-WAITS `fixable` | `task add_coin never reaches a wait on any path` | `declare it proc; call it without await` | the declaration's `task` → `proc`; delete `await ` at every call |
| D-TASK-WITHOUT-AWAIT `fixable` | `step is a task; calling it without await discards its waits` | `write await step(d), or make step a proc` | insert `await ` before the call |
| D-AWAIT-NOT-TASK `fixable` | `await on proc control(), which cannot wait` | `drop the await` | delete `await ` |
| D-PROC-WAITS | `proc hurt reaches wait at :3 via say` | `declare it task and call it with await` | — |
| D-FN-IMPURE `fixable` when every call is a statement or a whole right-hand side | `fn bump writes Play.hits at :7` (when a call sits inside an expression, add: `; not fixable: bump() is called inside an expression at :17`) | `make it a proc, or return the value; a proc call must be a statement or a whole right-hand side: let n = bump()` | the declaration's `fn` → `proc`, only when no call is inside an expression |
| D-PROC-IN-EXPRESSION `fixable` | `rand(0, 1) is a proc call inside the expression if rand(0, 1) == 0 { … }` | `let r = rand(0, 1) on the line before (fix hoists it); a proc is a statement or a whole right-hand side` | insert `let r = CALL` on the line before the statement, at its indentation; replace the call with `r` |
| D-INOUT-IN-TASK | `task slide takes inout cell: Cell; a task would hold the caller's address across a wait` | `take the value, or pass the actor itself` | — |

### Spelling (R24 counts D-ELSE-ON-NEW-LINE and D-LOGIC-SPELLING; `ldh fix` must fix every one)

| code | message | remedy | fixable edit |
|---|---|---|---|
| D-ELSE-ON-NEW-LINE `fixable` | `else must share a line with the } before it` | `ldh fix joins them` | replace the newline and indentation between `}` and `else` with one space |
| D-LOGIC-SPELLING `fixable` | `and is spelled && in LoadHigh` (also `or` → `||`, `not` → `!`) | `ldh fix rewrites it` | `and` → `&&`, `or` → `||`, `not x` → `!x`, each occurrence in the statement |
| D-COND-SPELLING `fixable` | `a if c else b is spelled if c { a } else { b }` (also `c ? a : b`) | `ldh fix rewrites it` | rewrite to `if c { a } else { b }` |
| D-LABEL-SPELLING `fixable` | `Stats(hp = 1): arguments are labeled with :, = assigns` | `ldh fix rewrites it to hp: 1` | the label's `=` → `:` |
| D-CONST-SPELLING `fixable` | `const is not a declaration in LoadHigh` | `write let SPEED: fx = 1.5` | `const` → `let` |
| D-LET-REASSIGNED `fixable` | `x is a let constant; this assigns it` (also a field of a `let`-bound record) | `declare it with var` | the declaration's `let` → `var` |

### Loops and waits

| code | message | remedy | fixable edit |
|---|---|---|---|
| D-LOOP-UNBOUNDED | `while in fn first_empty has no bound` (also `loop in proc scan has no bound`) | `write while c max 8 { }` | — |
| D-LOOP-WITHOUT-WAIT | `loop in scene Play can run forever within one tick: the path if leading { … } reaches the loop head without a wait` | `add yield on that path, wait until …, or bound it with max N` | — |
| D-RACE-BRANCH-NEVER-WAITS | `race branch 2 contains only every frame, which does not block; the race would end at once` | `move the handler outside the race, or wait until … in the branch` | — |
| D-WAIT-ZERO | `wait 0 waits nothing` | `delete it, or yield` | — |

### Actors and references

| code | message | remedy | fixable edit |
|---|---|---|---|
| D-SINGLE-KIND-UNGUARDED | `Thief.pos.x read (or written) in actor Guard, which neither spawns Thief nor tests Thief.alive` | `wrap it in if Thief.alive { … }, or spawn Thief in this owner first` | — |
| D-NOT-SINGLE-KIND | `Paddle.pos: Paddle has pool paddles, so there is no single slot` | `iterate the pool, or use paddles.first` | — |
| D-REF-ACROSS-WAIT | `b: Bomb is held across wait 30 (:20), and Bomb can be killed (:10)` | `declare it Bomb? and narrow after the wait` | — |
| D-OPTIONAL-UNCHECKED | `b may be none here (spawn in bombs can fail)` | `use spawn … else { }, or if let s = b { … }` | — |
| D-EXCLUSIVITY | `animate(self, self.body): self is written by animate, and self.body is passed beside it` (also two `inout` arguments that may alias: `step(&party[i], &party[j])`) | `pass one, or split the call` | — |
| D-PARAM-READONLY | `body is a read-only parameter of step; it writes body.grounded` | `declare it inout body: State and call step(&body, …)` | — |
| D-SCENE-NOT-CURRENT | `Coin can be spawned in Bonus, where Level.won does not exist` | `move the field to a program-wide var, or read it only from Level's own code` | — |

### Numbers

| code | message | remedy | fixable edit |
|---|---|---|---|
| D-NARROWING | `assigning i16 (hp - dmg) to u8 var hp loses bits` | `write as u8 (interpreter-checked) or as! u8 (wraps); clamp first if it may be negative: max(0, …) as u8` | — |
| D-MIXED-WIDTH | `u16 ticks with fx 0.5: fx holds ±127.996` | `(ticks as fx) * 0.5 (interpreter-checked), or use px` | — |
| D-LITERAL-RANGE | `144 does not fit fx (max 127.996) in vel.x` | `use px, or a smaller value` | — |
| W-INEXACT-LITERAL `fixable` (warning) | `0.05 is not exact in fx; using 0.05078125 (13/256); neighbor 0.046875 (12/256)` | `ldh fix writes the exact value` | the literal → its exact decimal |

### Names and order

| code | message | remedy | fixable edit |
|---|---|---|---|
| D-UNKNOWN-NAME | `hurt is not declared; nearest: hurt_t, Hurt` | `declare it, or fix the spelling` | — |
| D-UNKNOWN-FRAME `fixable` when exactly one name is nearest | `sprite hero has no frame jmup; nearest: jump` | `use jump, or add the frame to the sheet` | `jmup` → `jump`; no edit when two names tie |
| D-MATCH-NOT-EXHAUSTIVE `fixable` | `match on Action misses Heal, Run` | `add the arms (fix inserts them with empty bodies)` | insert one arm per missing variant before the closing `}`: `.Heal(_) => {}` for a variant with one payload field (one `_` per field, the pattern form the grammar has), `.Run => {}` for one without |
| D-SHADOWS-FIELD | `local cpu shadows field cpu` | `rename one` | — |
| D-RESERVED-NAME | `on is a reserved word`; for `hud` and `messages` the checker adds what the word opens: `proc hud: hud is a reserved word (it opens a scene's HUD declaration, hud top 1)` | `rename it` | — |
| D-ORDER | `handler on press a at :12 comes before field hp at :14` | `fields, then handlers, then the script` | — |

### Screen and maps

| code | message | remedy | fixable edit |
|---|---|---|---|
| D-WRITES-EXCEED-BUDGET | `blit forest writes 360 bytes in 18 entries = 360 + 18 × E + H = 458 in one tick; the budget is B = 170 outside a cut` | `wrap it in cut { }, declare the map double, or opt in with allow tear { }` | — |
| D-MAP-NEEDS-STORAGE | `map level is written by settile at :40 but declares neither ram nor edits` | `map level … ram (80 bytes) or … edits 64` | — |
| D-ANIMTILES-FRAME-PLACED | `map level1's legend places water2, which is frame 2 of animtiles waves; only its base, water, is in video memory` | `place the base water; it shows each frame in turn` | — |

## The ten programs, rendered

What the checker prints for each file in [errors/](./) (the injected error only; [errors/KEY.md](KEY.md) has the expected fix).

```
01.ldh:8:1 in task add_coin: error[D-TASK-NEVER-WAITS]: task add_coin never reaches a wait on any path
  remedy: declare it proc; call it without await
  fix: 01.ldh:8 task → proc; 01.ldh:15 delete await
02.ldh:7:3 in fn bump: error[D-FN-IMPURE]: fn bump writes Play.hits at :7; not fixable: bump() is called inside an expression at :17
  remedy: make it a proc, or return the value; a proc call must be a statement or a whole right-hand side: let n = bump()
03.ldh:27:5 in actor Hero, handler every frame: error[D-EXCLUSIVITY]: animate(self, self.body): self is written by animate, and self.body is passed beside it
  remedy: pass one, or split the call
04.ldh:15:8 in actor Guard, handler every frame: error[D-SINGLE-KIND-UNGUARDED]: Thief.pos.x read in actor Guard, which neither spawns Thief nor tests Thief.alive
  remedy: wrap it in if Thief.alive { … }, or spawn Thief in this owner first
05.ldh:21:5 in scene Play: error[D-REF-ACROSS-WAIT]: b: Bomb is held across wait 30 (:20), and Bomb can be killed (:10)
  remedy: declare it Bomb? and narrow after the wait
06.ldh:8:3 in proc strike: error[D-NARROWING]: assigning i16 (hp - dmg) to u8 var hp loses bits
  remedy: write as u8 (interpreter-checked) or as! u8 (wraps); clamp first if it may be negative: max(0, …) as u8
07.ldh:7:3 in fn first_empty: error[D-LOOP-UNBOUNDED]: while in fn first_empty has no bound
  remedy: write while c max 8 { }
08.ldh:9:3 in scene Show: error[D-WRITES-EXCEED-BUDGET]: blit forest writes 360 bytes in 18 entries = 360 + 18 × E + H = 458 in one tick; the budget is B = 170 outside a cut
  remedy: wrap it in cut { }, declare the map double, or opt in with allow tear { }
09.ldh:13:5 in actor Lamp, handler on press a: error[D-ELSE-ON-NEW-LINE]: else must share a line with the } before it
  remedy: ldh fix joins them
  fix: 09.ldh:12 }\n    else → } else
10.ldh:9:23 in actor Gate, handler every frame when !opened: error[D-LOGIC-SPELLING]: and is spelled && in LoadHigh
  remedy: ldh fix rewrites it
  fix: 10.ldh:9 and → &&
```
