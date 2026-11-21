# Spike S6(3): learnability and one-turn fixes (2026-11-08)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them. The ten error programs, `diagnostics.md` and the key are in `fixtures/diagnostics/s6/`; the primer, specs, prompts and transcripts are in git history.

**The diagnostics in this run were rendered Wizard-of-Oz, not by a toolchain:** an Opus referee applied the frozen catalog ([spikes/s6/diagnostics.md](../spikes/s6/diagnostics.md)) to each file, ran `scripts/ldh_grammar_check.py` for parse errors, walked the S4 checklist for types and effects, and its printed output was relayed verbatim to the subject (rulings ▸ Second round 6; design part 10 ▸ S6).

Job leaf `YGtQEF`, under the [spikes plan](2026-11-07-spikes-plan.md). Method and criteria were registered before the run in [design part 10](design/10-risks-spikes.md) ▸ S6 (risks R6, R9, R24). The inputs were frozen at f117cad and verified before the first run: `shasum -a 256 -c` against [spikes/s6/FREEZE.md](../spikes/s6/FREEZE.md), 13/13 OK. The unseen specs are [spikes/s6/specs.md](../spikes/s6/specs.md) (87c9f62). Every subject file, every referee-saved version and the relay log are in [spikes/s6/runs/](../spikes/s6/runs/).

## Result

**Fixing passes, and so does keyword choice. Learning from the primer alone fails on INVENTED and CANNOT. Nearly every invention was a correct guess at something the primer leaves out, not a wrong guess about the language.**

| criterion (part 10 ▸ S6) | sonnet | haiku | verdict |
|---|---|---|---|
| INVENTED ≤ 3 per game | Bricks 11 lines / 6 distinct; Crossing 22 / 7 | Bricks 21 / 9; Crossing 42 / 11 | **FAIL** |
| CANNOT = 0 | Bricks 0; Crossing 1 (spec defect) | Bricks 0; Crossing 2 (1 spec defect, 1 primer gap) | **FAIL** (spec defects excluded: sonnet passes, haiku fails on 1) |
| ≥ 8/10 single errors fixed in one turn | 10/10 | 10/10 | **PASS** |
| `fn`/`proc`/`task` errors ≤ 1 per game after the first check (R9) | 0, 0 | 0, 0 | **PASS** |
| `else`-on-a-new-line and `and`/`or` counted separately, and fixed by `ldh fix` in every case (R24) | games: 0 and 0; B09/B10: fixed | games: 0 and 0; B09/B10: fixed | **PASS** (see Caveats) |

How each figure reproduces:
- INVENTED and CANNOT lines: `grep -c '// INVENTED'` and `grep -c '// CANNOT'` over the final versions, `spikes/s6/runs/sonnet/A1/v3.ldh`, `A2/v3.ldh`, `haiku/A1/v4.ldh` and `A2/v2.ldh`.
- Distinct assumptions: the main thread grouped the marked lines by what each one assumed. The groups are in the relay log.
- Turns: the relay log, `spikes/s6/runs/relay-log.md`.

The pre-registration says "INVENTED ≤ 3" without saying whether it counts lines or assumptions. Both counts fail.

## What the inventions were

Every assumption either subject marked INVENTED, with the referee's verdict under the design. **Legal** means the design has it and the subject guessed right; **rejected** means the checker refused it.

| assumption | who | verdict | what it points at |
|---|---|---|---|
| `sfx NAME` / `play NAME` | both, all games | legal | **the primer never shows sound**, and every spec needs it. The largest single source |
| top-level `var` persists across scenes | both | legal | the primer shows `var` only in prose ("var persists") |
| custom `tileprops` names (`brick`, `red`, `home`) | both | legal | the primer's example uses custom names, but doesn't say so |
| `{expr}` inside `center(...)` | both | legal | the primer shows interpolation only in `text` |
| writing another kind's field (`Ball.rest = …`, `Hopper.dying = …`) | both | legal | the guard rule is stated for reads only (design gap, below) |
| fields set through a spawn handle (`k.pos = …`) | sonnet | legal | not shown |
| `&pos.x` as an `inout` argument | sonnet | legal | not shown |
| `px ± fx` arithmetic | both | legal | the rules give `u8 meets fx`, not px with fx |
| actor fields, `pos` assignment, bare `spawn K` | haiku | legal | **the primer shows all three.** This is over-marking, not a gap |
| `cut { }` inside a handler, `suspend others` in a script | haiku | legal | not shown outside a scene script |
| `spawn Paddle at (68, 128)` | haiku | **rejected** (parse error) | **no spawn-with-arguments form in the primer** (`spawn K(pos: …)` exists and errors/05 uses it) |
| `spawn Paddle there` | haiku | **rejected** (parse error) | **the primer's prose "after spawn K there" read as syntax** |

Two inventions were rejected, both Haiku's and both on one surface: how to place a spawn. Every other marked line was legal. Sonnet marked no invention that was wrong. Its rejected constructs were the three unmarked slips below.

**CANNOT.** (1) Both subjects hit the same **defect in the spec, not the language**: Crossing asks for `SCORE n`, `LIVES n` and `TIME n` on row 0, which needs at least 23 columns against the screen's 20. The main thread wrote that spec (S6(2)) and missed it. (2) Haiku wrote "pool members take no start position from spawn, so lanes cannot be spaced". That is expressible, as `spawn K(pos: …) in ks` or by writing through the handle (Sonnet did the second), so it is the same primer gap as the rejected spawn inventions.

## What the checker caught (Task A)

| subject, game | checks to clean | what each check printed |
|---|---|---|
| sonnet, Bricks | 3 | parse error: `proc hud` called in a scene body parses as the `hud top N` setting; D-SINGLE-KIND-UNGUARDED ×3; clean |
| sonnet, Crossing | 3 | parse error: local named `on` (reserved); parse error: `if let k = spawn …` is not in the grammar; clean |
| haiku, Bricks | 4 | parse error `spawn … at`; parse error `spawn … there`; D-SINGLE-KIND-UNGUARDED ×3 plus D-WRITES-EXCEED-BUDGET (a 72-tile refill outside a cut); clean |
| haiku, Crossing | 2 | D-UNKNOWN-NAME `sit` (a frame name used outside its actor); clean |

The checks printed 13 findings across the four games. Every one was fixed in the next turn except one: Haiku's spawn-position parse error took two turns (`at`, then `there`, then a bare `spawn` with the actor placing itself). Neither subject made a `fn`/`proc`/`task` error, wrote `and`/`or`, or put `else` on a new line in any game.

**R24's other count, keyword-as-identifier: sonnet 2 (`hud`, `on`), haiku 0.** Both are contextual or reserved words that make natural identifier names. The parse errors located them exactly, and each was fixed in one turn.

## Task B: ten injected errors

Both subjects fixed all ten in their first reply, and the referee confirmed each file clean with no D- error (spikes/s6/runs/*/B*/v1.ldh). Both hand-applied the `fix:` edits instead of running `ldh fix`. For B09 and B10, the R24 spellings, each referee also applied the catalog's `ldh fix` edit to the original and confirmed the result parses and checks clean (`runs/*/B09/fix-of-original.ldh`, `B10/…`). It is byte-identical to the subjects' fixes.

Where the subjects' fixes differed from the key and the referee judged behavior preserved:
- B02 (haiku): kept `bump` a proc with no return and read `Play.hits` after it.
- B05 (sonnet): dropped the `else`, added a `bombs.count == 4` guard and kept `play boom` unconditional.
- B05 (haiku): `let b: Bomb? = spawn … else { continue }`, an implicit widening the design doesn't state.

## Referee consistency

The two referees were the same model with the same brief, and the main thread harmonized four rendering choices mid-run (the relay log has each): the uncoded parse-error format, the checker's exact "expected" list and backticks, one finding per statement, and how a reserved word renders.

After the run, each referee re-checked the other subject's two final games fresh.
- **Three of the four agree** (clean).
- **One disagrees.** On sonnet's Crossing, the haiku referee summed four conditional `draw_status()` calls that can coincide in one tick to 196 > B and would print D-WRITES-EXCEED-BUDGET. 04 §7 limits the compile-time error to "a constant-size tick (every `text`, `blit`, `settile` in one straight-line tick)" and makes a dynamic one a debug error in `ldh run`, so the pass is what the design says.
- **The disagreement exposes an ambiguity.** "Straight-line" doesn't say whether one statement that alone exceeds B inside a branch (haiku's Bricks refill, 432, inside `if bricks_left == 0`) is compile-time. Both referees treated it as compile-time.

## Design gaps the run surfaced

None of these were reported as errors. Each is a place a referee had to decide what the design doesn't say:

1. **The guard rule for single kinds is stated for reads.** Writes (`Ball.rest = …` from a scene) were judged by the same rule.
2. **Coordinate parameter types of `settile` and `props_at`** are unstated, so passing i32 (`2 + 5 * hi` with `hi: i16`) or u16 was not called narrowing.
3. **Namespaces of sfx names against frames and tile kinds** (`hop` is both a frame and a sound; `home` is a sound, a tile kind and a tileprops name).
4. **W-TEXT-OVERFLOWS has no example message in 08**, so `text "LIVES {lives}" at (13, 0)`, which can run past column 19, printed nothing.
5. **`if let k = spawn K in ks { … }` is not in the grammar** (`spawn` is a statement or a whole `let`/`=` right side). The primer's "let k = spawn K in ks is K?, narrowed by if let" invites it, and it is the Swift idiom.
6. **Implicit widening `K` → `K?`** on an annotated `let`.
7. **"Straight-line tick" for the write budget** (above).
8. **`hud` as a contextual keyword** collides with a natural proc name in a scene body. `on` is reserved and is a natural boolean name.

## Caveats

- **Task B was easy.** The first check's remedy is the fix for every program, so 20/20 may be a ceiling effect, not a measure. The S6 programs each carry one error, as registered.
- **R24's games produced no `else`-on-a-new-line or `and`/`or` at all,** so "fixed by `ldh fix` in every case" rests on B09 and B10, the injected ones, which `ldh fix`'s edit fixes byte for byte.
- **The checker postdates the freeze.** `scripts/ldh_grammar_check.py` is not in the frozen set: ba6a4b7 added `animtiles` list checks, and 369552a added D-PATTERN-MISSING-PAYLOAD mid-run. Neither fired on any subject file, and the referees were told to keep the latter out of their output.
- **Each subject ran all three tasks in one conversation** (Bricks, then Crossing, then the ten programs), so the later tasks benefited from earlier checker output. Haiku's context reached about 164k tokens.
- **Each subject could read only its prompt files.** An audit of both transcripts' tool calls found only `Read` on the files it was handed (`python3 spikes/s6/runs/audit_tools.py TRANSCRIPT…`; the transcripts are session-local and not kept).

## What a FAIL changes (part 10 ▸ S6), for Ben

Part 10's FAIL changes are "the primer, the messages, and specific surface forms the inventions point at". These are recommendations, not applied:

1. **Primer.** It is at its 1,500-token limit (`python3 -I scripts/tokcount.py spikes/s6/primer.md`), so each addition needs a cut. Add, in order of what the inventions point at:
   - `sfx` and `play`;
   - one spawn with arguments, `spawn Slime(pos: (8, 16)) in slimes`;
   - a write through a narrowed handle;
   - a top-level `var`;
   - interpolation in `center`;
   - replace "after spawn K there" with "after `spawn K` in the same owner".
2. **Surface.** Consider:
   - `if let k = spawn …` (gap 5);
   - reserving `hud`, or letting a call `hud()` parse in a scene body (R24's fallback "reserve more words");
   - stating the write rule for single kinds (gap 1).
3. **Spec.** Crossing's row-0 HUD needs fixing before any re-run (the main thread's defect).
4. **Re-run** S6(3) on a revised, re-frozen primer with fresh agents and the same two specs plus a third unseen one, since these two are no longer unseen to the design's authors. The criterion's wording should say whether INVENTED counts lines or assumptions, and whether a correct guess counts.

R9's fallback (collapse `proc` into `task`) is not indicated: zero keyword errors in four games and twenty fixes.
