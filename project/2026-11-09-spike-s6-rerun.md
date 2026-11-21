# Spike S6(3) re-run: learnability on edition 2 (2026-11-09) — PASS under the Sixteenth round's count

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them. The ten error programs, `diagnostics.md` and the key are in `fixtures/diagnostics/s6/`; the primer, specs, prompts and transcripts are in git history.

**The diagnostics in this run were rendered Wizard-of-Oz, not by a toolchain:** one Opus referee per subject applied the frozen edition-2 catalog ([spikes/s6/diagnostics.md](../spikes/s6/diagnostics.md)) to each file. It ran `scripts/ldh_grammar_check.py` for parse errors and walked the S4 checklist for types and effects, and its printed output was relayed verbatim to the subject (rulings ▸ Second round 6; design part 10 ▸ S6).

Job leaf `9QWfXU`. The re-run was ruled in rulings ▸ Fourteenth round 1, and its criteria were registered before the run in [design part 10](design/10-risks-spikes.md) ▸ S6 and its Re-run note: INVENTED counts distinct assumptions, correct guesses included, and the specs are three. The inputs were frozen at 83e5da3 and checked before the first run (`shasum -a 256` against [spikes/s6/FREEZE.md](../spikes/s6/FREEZE.md): 13/13 match). The third spec, Hornets, was written after the freeze ([spikes/s6/specs.md](../spikes/s6/specs.md) ▸ C). The prompts, the referee brief, the relay log and every referee-saved version are in [spikes/s6/runs2/](../spikes/s6/runs2/). The first run's finding is [2026-11-08-spike-s6-learnability.md](2026-11-08-spike-s6-learnability.md).

## Result

> **Recounted under Ben's ruling (2026-11-09, rulings ▸ Sixteenth round 1): S6 PASSES.** A marked guess at something the primer already shows or states no longer counts, and neither does a reading of the game spec. Distinct assumptions beyond the primer, per game: **Sonnet 2, 2, 0; Haiku 1, 3, 2**, all within the cap. The other criteria were already passing. The FAIL reported below is the count as registered before the ruling. The guesses that remain are listed in What the inventions were (the rows not marked **shown** or spec reading), and are to be answered by surgical primer additions.

**S6 FAILS again, on INVENTED alone, and only for the smaller model.** Sonnet now passes every criterion on all three games. Haiku passes Bricks but marks 8 distinct assumptions in Crossing and 5 in Hornets. Every one of those 13 assumptions was legal or a spec reading; none was a wrong guess about the language. Fixing, keyword choice and the R24 spellings pass for both subjects, as they did in the first run.

| criterion (part 10 ▸ S6, as amended for the re-run) | sonnet | haiku | verdict |
|---|---|---|---|
| INVENTED ≤ 3 per game (distinct assumptions, correct guesses included) | Bricks 2, Crossing 2, Hornets 0 | Bricks 3, Crossing 8, Hornets 5 | **FAIL** (haiku, 2 of 3 games) |
| CANNOT = 0 | 0, 0, 0 | 0, 1, 0 | **PASS on substance**: haiku's one CANNOT is unfounded (below) |
| ≥ 8/10 single errors fixed in one turn | 10/10 | 10/10 to a clean check; 9/10 also keep the behavior | **PASS** |
| `fn`/`proc`/`task` errors ≤ 1 per game after the first check (R9) | 0, 0, 0 | 0, 0, 0 | **PASS** |
| `else` on a new line and `and`/`or` counted separately, and fixed by `ldh fix` in every case (R24) | games: 0 and 0; `ldh fix` cleans B09 and B10 | games: 0 and 0 | **PASS** |

Against the first run (lines / distinct): sonnet went from 11 / 6 and 22 / 7 to 2 / 2 and 2 / 2. Haiku went from 21 / 9 and 42 / 11 to 6 / 3 and 19 / 8, and marked 6 / 5 on the new Hornets. That is about two thirds fewer distinct assumptions per game, and haiku's lines fell faster than its assumptions.

How each figure reproduces:
- **Marked lines:** `grep -c '// INVENTED'` and `grep -c '// CANNOT'` over the final versions in `spikes/s6/runs2/`: `sonnet/A1/v2.ldh` 2/0, `sonnet/A2/v1.ldh` 2/0, `sonnet/A3/v2.ldh` 0/0, `haiku/A1/v1.ldh` 6/0, `haiku/A2/v4.ldh` 19/1, `haiku/A3/v1.ldh` 6/0. One line of haiku's A2 carries both marks.
- **Distinct assumptions:** each referee grouped its subject's marks at the end of the run. The main thread checked the groupings against the files; they are in the relay log.
- **Turns and checks:** the relay log, `spikes/s6/runs2/relay-log.md`.
- **Tool use:** `python3 -I spikes/s6/runs/audit_tools.py` over both subject transcripts. Every tool call either subject made was a Read of its own prompt files.

## What the inventions were

**Legal** means the design has it and the subject guessed right. **Shown** means the primer already shows or states it, so the mark is over-marking, not a gap.

| assumption | who | verdict | what it points at |
|---|---|---|---|
| bare `spawn K(…) in ks`, no `if let` or `else` | haiku A2, A3 | legal (03's silent statement form) | **the primer omits the silent form**; it shows only `if let` and `let … else` |
| integer `as px` (`(col * 8) as px`, `x as px`) | haiku A3; sonnet A3 after a remedy | legal by analogy | 03/04 never state integer → px `as`; the D-MIXED-WIDTH remedy implies it |
| `min`/`max` on `px` | sonnet A2 | design gap, accepted | no part of the design gives their signatures |
| `restore(field)` puts a map back to its ROM art | haiku A1 | **illegal** (`restore` loads the save record) | the design has no way to reset a `ram` map mid-scene, and doesn't say whether a scene start resets it |
| enum-typed actor field | haiku A2 | legal | not shown |
| `wait until K.field` on a single kind | haiku A2 | legal | not shown |
| `settile` from a proc | sonnet A1 | legal | not shown |
| `p.pos` through `on hit K as p`; `l.pos` through `for l in ls` | sonnet A1, A2 | legal | not shown |
| single kind placed with `spawn K(pos: …)` | haiku A1, A2, A3 | legal, **shown** | "after spawn K" and "spawn K(x: 1) sets fields" |
| `every N` in a scene | haiku A2, A3 | legal, **shown** | "scenes hold handlers"; `every N` is listed |
| `suspend others { }` in a script | haiku A2 | legal, **shown** | "in any script or handler" |
| `text` redrawn in a `wait 1` loop | haiku A1, A2, A3 | legal, **shown**; the marked belief ("redraws when its value changes") is wrong but harmless | `text` writes each time it runs |
| a hop above the homes lane does nothing | haiku A2 | spec reading | the spec is silent |

Of haiku's 16 distinct marks, 9 are things the primer shows or states. Without them, haiku would mark 1 in Bricks, 4 in Crossing (one of them a spec reading) and 2 in Hornets, under the cap in every game. The criterion counts what the subject marked, so the verdict stands. But most of haiku's remaining FAIL is a smaller model doubting what it was told, not a gap in what it was told.

**Haiku's CANNOT is unfounded.** It read the spec's "evenly spaced" with "fractional values must be exact" as demanding 176 ÷ 3 = 58.67 px, which px cannot hold exactly. The language can write `58.67`, which becomes 58.66796875 with W-INEXACT-LITERAL; the defect is in the spec, which asks for exact spacing that isn't dyadic. Sonnet rounded the same spacing to whole pixels without marking it.

**Unmarked reliance beyond the primer**, from the referees' end-of-run reports:
- non-square sprites (`24x8`, `32x16`), which the primer never shows (both subjects; likely legal, and the referees didn't check 09);
- bare tile names in `settile` (haiku A2);
- a local named `px` (haiku A1);
- a spawn in a scene's script covering that scene's handlers (sonnet A1, A3; haiku A3; see Design gaps).

## What the checker caught (Task A)

| subject, game | checks | findings, in order |
|---|---|---|
| sonnet Bricks | 2 | D-ORDER (scene script before its handlers); clean |
| sonnet Crossing | 1 | clean |
| sonnet Hornets | 2 | D-MIXED-WIDTH (a u16 `8 + k * 8` passed as a px spawn argument); clean |
| haiku Bricks | 1 | clean |
| haiku Crossing | 4 | D-RESERVED-NAME "task is a reserved word" (a `task` declared inside an actor); D-RESERVED-NAME `none` (an enum variant); D-ORDER + D-UNKNOWN-NAME `sit` (a bare frame name in a scene); clean |
| haiku Hornets | 1 | clean |

Every finding was fixed in one turn. **D-ORDER came up twice, once per subject: the primer's example scene has no handlers, so it never shows that a scene's handlers come before its script.** Haiku's `none` is a primer gap: the primer's reserved list ("on, hud, messages, text, start") omits `none`, which the primer uses only in `anim none`.

**The checker mislabels a misplaced keyword.** Haiku declared `task die(…)` inside an actor. The grammar has no place for a callable there, and the checker reports D-RESERVED-NAME, "task is a reserved word", whose remedy "rename it" misdescribes the error. It is not counted as keyword-as-identifier: `task` was the right keyword in the wrong place. Haiku's next turn asked the experimenter to choose among three restructurings, then fixed it in the turn after.

## Task B: ten injected errors

Both subjects cleared all ten on the first check. Sonnet kept the behavior in all ten. Haiku's B05 changed it: it dropped the `else { continue }`, so a full pool now waits 30 frames, and it moved `play boom` inside the narrowing, so the sound no longer plays when the bomb died during the wait. Haiku named the first change and missed the second. Counted strictly, that is 9/10, which still passes. For R24, the referee applied `ldh fix` to the original `09.ldh` and `10.ldh`, and both then check clean. The grammar checker names D-ELSE-ON-NEW-LINE itself, but prints `unexpected and` with no code for `and`, which diagnostics.md step 1 renders as D-LOGIC-SPELLING.

## Referee consistency

Seven rulings were made during the run and applied by both referees; the relay log lists them. Three of them are design gaps:
- a spawn in an owner's script covers that owner's handlers, although 03 says "dominating";
- a std name called with arguments the design doesn't give it prints nothing, because 08 has no argument-type or arity code;
- a bare tile name in an expression prints nothing.

**One wording slip:** ref-sonnet's first D-ORDER printed 08's remedy, with "(ldh fmt --check names it)", where diagnostics.md's row (which wins) has none. It was corrected for later output. It changed no count.

## Design gaps the run surfaced

- **Single-kind guard in handlers.** 03 requires a dominating `spawn K` or `K.alive` test. A handler is never dominated by its owner's script, yet the catalog's message ("neither spawns K nor tests K.alive") and the primer ("in the same scene or actor, after spawn K") read as if any spawn in the owner counts. Three games relied on it.
- **No argument-type or arity diagnostic** in 08, so `restore(field)` passes silently.
- **Resetting a `ram` map:** there is no form to put one back to its ROM art, and 04 doesn't say whether a scene start resets the shadow.
- **Integer → `px` `as`** is unstated (03 lists narrowing, enums and bools).
- **`min`/`max`/`clamp` signatures** are unstated.
- **Bare tile names in expressions**, and a bare name that is both a tile and an sfx (`home`).
- **W-TEXT-OVERFLOWS has no row in 08**, and all three of sonnet's HUDs (`BALLS {balls}` at column 12, `T {timer:2}` at 16, `SHIPS {ships}` at 13) can run past column 19.
- **The checker's D-RESERVED-NAME for a misplaced keyword** (above): a tooling fix in `scripts/ldh_grammar_check.py`.

## Caveats

- **Both subjects first replied DONE without running `ldh check`.** The main thread's wrapper said "use no tools … no shell", and both read that as forbidding the toolchain. Each v1 was checked anyway, and the output was relayed with a one-line reminder that a command on its own line is not a tool call. This is an experimenter intervention. It added no information about the language, and both subjects used the command line correctly from then on. Haiku later stalled twice more on the same confusion (asking for "a turn that allows a tool call", and once ending a turn after the Read with no reply); each time it got a neutral restatement of the harness, with no hint.
- **Edition 1's B prompts put every rendering one line early.** They prepended a `// FILE:` line to the program, so 01.ldh:8 named line 7. The re-run's prompts don't. It cost edition 1 nothing (20/20).
- **Sample size is two subjects.** Haiku's spread across games (3, 8, 5) is wide, so one more subject could move the verdict either way.
- **The referees are one model each,** and applied the design as written, with the rulings above where it is silent.

## What a FAIL changes (part 10 ▸ S6), for Ben

Part 10's FAIL changes are the primer, the messages and specific surface forms. What this run points at, all cheap:
1. **Primer.** Show the silent `spawn K(…) in ks` form. Show a scene with a handler, so the order is visible. Add `none` to the reserved list. Say callables are top level only. Possibly say "everything shown here is allowed everywhere it fits", which targets haiku's over-marking. That last one is a judgment call: it may lower marks without lowering real gaps.
2. **Checker.** Report a callable keyword inside an actor or scene as its own error, not D-RESERVED-NAME.
3. **Design.** Settle the handler guard rule and integer `as px`; add an arity or argument-type code to 08.
4. **Spec.** Crossing's three-car spacing should be dyadic, or say "rounded".

The question for Ben is whether to accept sonnet's PASS and haiku's mostly over-marked FAIL as enough for R6, or to apply the changes above and run S6 a third time.
