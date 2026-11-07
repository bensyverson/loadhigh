# Findings: notation bake-off (2026-11-07)

Five reference games ([bakeoff/specs.md](bakeoff/specs.md)) written in five candidate notations ([bakeoff/primers/](bakeoff/primers/)), to learn how an agent should express a Game Boy game. Plan: [2026-11-07-notation-bakeoff-plan.md](2026-11-07-notation-bakeoff-plan.md). Prior art: [2026-11-07-prior-art-survey.md](2026-11-07-prior-art-survey.md).

**Headline.** How a notation handles *time* matters more than its syntax. The hard parts of every game except Pong are sequences across frames: serves, banners, death and respawn, typed-out dialogue, fades, wave tables, boss phases. A notation that can **wait** (Tick) writes them in the spec's own words and comes out about half the size of C. A notation that can't wait (Rules, Elm-TS, C) turns each one into a hand-built state machine. But the waiting notation was also the most *ambiguous*, because nobody had defined what happens within a frame. The recommendation is Tick's model with Elm-TS's precision: a synchronous reactive script language whose tick semantics are fully specified, compiled the way Céu compiles. Everything here is on paper; no notation was compiled or run.

> **Updated after round 2 (same day).** Four more games (scrolling platformer, RPG slice, falling blocks, raster effects; see [Round 2](#round-2) below) narrowed Tick's lead: 0.65× C instead of 0.53×. Three of the four new agents would pick Elm-TS *with the primers as they stand*, and Tick only once its frame semantics are pinned down. The recommendation holds, but the precision half of it is now the urgent half. Round 2 also showed that the biggest remaining costs are **runtime primitives**, not notation: camera cuts, staged tile commits, per-line raster tables, menus, tables and message templates.

## How it was run

- **Calibration.** The main thread wrote Pong and Sokoban in all five notations and fixed the primers wherever writing them exposed a gap. The log is in [bakeoff/notes/calibration.md](bakeoff/notes/calibration.md).
- **Learnability.** Three fresh agents each wrote one game (platformer, top-down adventure, shmup) in all five notations, from the specs and primers only. They marked every construct they had to make up (`INVENTED`) and anything they couldn't express (`CANNOT`), and each wrote a report on where every notation strained (`<game>/strain.md`). They weren't told which notation was the hypothesis.
- **Notations.**
  - **Tick**: synchronous reactive scripts (`await`, `race`, `every`), in the style of Céu.
  - **Rules**: one flat list of trigger→condition→action rules, plus PuzzleScript-style grid rewrites.
  - **JSON**: GB Studio-style scenes with event lists.
  - **Elm-TS**: the Elm architecture (model / update / view) in a TypeScript subset.
  - **C**: the GBDK-style baseline.

  All five share one runtime library ([primers/common.md](bakeoff/primers/common.md)), so the comparison is about notation rather than library size.

## Size

Tokens per file, from `python3 -I scripts/tokcount.py --group project/bakeoff/{pong,sokoban,platformer,topdown,shmup}`. **These are approximate:** no API key was available, so the script used its regex approximation, which also overcounts symbol-heavy JSON and C. Use them for ranking only.

| game | Tick | Rules | Elm-TS | C | JSON |
|---|---|---|---|---|---|
| Pong | 568 | 755 | 1,204 | 900 | 1,514 |
| Sokoban | 720 | 794 | 1,327 | 1,682 | 1,637 |
| Platformer | 2,039 | 3,159 | 3,784 | 4,091 | 3,906 |
| Top-down | 2,288 | 3,624 | 3,860 | 3,420 | 4,222 |
| Shmup | 2,938 | 3,878 | 5,301 | 6,075 | 5,756 |
| **total** | **8,553** | **12,210** | **15,476** | **16,168** | **17,035** |
| vs C | 0.53× | 0.76× | 0.96× | 1× | 1.05× |

Primer sizes, from the same script over `project/bakeoff/primers`: Tick 951, Rules 915, Elm-TS 855, JSON 1,315. On top of each sits common.md at 1,106. All are small next to a single game, so cost per game dominates.

## Learnability and precision

These figures come from the three fresh agents only. Each agent rated its own versions, so the confidence scores are self-assessed.

| | Tick | Rules | JSON | Elm-TS | C |
|---|---|---|---|---|---|
| INVENTED (platformer / top-down / shmup) | 6 / 6 / 4 | 10 / 9 / 4 | 8 / 7 / 5 | 7 / 4 / 5 | 7 / 4 / 4 |
| CANNOT | 0 | 1 (shmup: shot sfx can't depend on whether the spawn succeeded) | 0 | 0 | 0 |
| "a compiler could run it as written" (1–5) | 3 / 3 / 3 | 3 / 2 / 2 | 3 / 3 / 2 | 4 / 4 / 4 | 4 / 4 / 4 |

About half of every file's inventions trace to the same gaps in the shared runtime (listed below), not to the notation. All three agents said they would write the next game in **Tick** once its frame semantics are pinned down, and in **Elm-TS** until then.

## What each notation taught

- **Tick (waiting).**
  - *Strength:* sequences read like the spec. The shmup's whole stage is a straight-line script: `await wave(360)`, spawn two turrets, `await wave(600)`, …. The boss's phase change is a `race` between a fire loop and `await until hp <= 15` (`bakeoff/shmup/shmup.tick`).
  - *Weakness:* everything the primer left open about one frame. Which runs first, handlers or scripts? Can a handler wait? Does `await until` with an already-true condition cost a frame? When does `every 8` first fire? Its block syntax was also half-specified.
  - *Missing:* a way to suspend other actors (for dialogue, and for "nothing moves while dialogue is open") and a way to pause a scene.
- **Rules (no waiting).**
  - *Strength:* the best notation for the core of a grid game. A Sokoban push is one line.
  - *Weakness:* everything around that line. Correctness depends on rule order the syntax doesn't show. In the platformer, gravity must sit above the jump rule, or F2's 34 px jump silently becomes 33.75. In the top-down game, the A press that closes a dialogue reopens it if the rules are ordered wrong. In the shmup, the wave steps had to be listed in reverse.
  - *Other costs:* guards repeat (the same `Hero h, h.alive` sits on 21 of the platformer's 46 rules), and my own first Pong had a bug that fired a speed-up on every frame of overlap. Grid rewrites belong in the final language only as a sub-notation for grid games.
- **JSON.** No advantage anywhere. The real logic lives in expression strings, so JSON is a wrapper around a second, unspecified language. It has no comments and no locals, and strings need escaped quotes. It should be a possible storage format at most, never what an agent writes.
- **Elm-TS (explicit state).**
  - *Strength:* the least ambiguous notation, and familiar syntax means few surprises. Pause is trivial because the author owns the frame loop.
  - *Weakness:* every fade, dialogue and timer becomes a field and a branch, and it ends up close to C's size. Every runtime service that creates objects (map spawns) has to be threaded through the model.
- **C.** Unambiguous, and blocking calls make screen flow the clearest of all (`title(); play_match(); result();`). Its size comes from hand-written bookkeeping and from the lack of bindings for the runtime's types. Its blocking style is a point *for* sequential scripts, not for C.

## Gaps in the shared runtime (and my mistakes)

These hit every notation, so they say more about what any gbhl runtime needs than about the notations.

- **`fx` couldn't hold a position.** I defined it as signed 8.8 (maximum about 127.996), then said positions use it, on a 160 px screen. All three agents caught this. The real language needs a deliberate numeric design: at least a wide position type (12.4, or 16.8) and a narrow velocity type.
- **The window layer can't put a HUD at the top.** It covers the screen from a given row down. The spec asked for top HUDs anyway; that needs a mid-screen split or a background row. A runtime should offer HUD placements the hardware can actually do and say what each costs.
- **Missing services:** printing numbers (`SCORE 001200`), a hitbox anchor, asking which tiles sit under a hitbox, giving a tile kind a GBC palette, saying which map is on screen, text over a scrolling background, and suspending a scene's time (pause, modal dialogue).
- **Spec errors**, all caught by the agents or by my own re-reading: the jump-apex arithmetic (fixed twice), spawn x meaning the left edge in one wave and the center in another, and a top HUD on the window layer. This is the oracle idea working in miniature: precise acceptance behaviors expose a sloppy spec.

## How this fits the prior-art survey

The survey's pushback agrees with these results and sharpens them:

- **Define time first:** one logical tick per input sample, and a compile-time rule that every loop must wait somewhere.
- **The oracle compares logical state at tick boundaries,** not pixels per frame.
- **Compile scripts the way Céu does:** a resume point at each `await`, plus a fixed memory block in which sequential code shares space and parallel code gets its own.
- **Scenes are first-class,** because memory is allocated per scene.
- **The background view is incremental,** with a per-frame write budget.
- **Genre breadth comes from one script language plus engine kernels:** reusable pieces for platformer physics, grid movement, top-down movement and shmup pools.

## Recommendation (for Ben to rule on)

1. **The game model is a synchronous reactive script language: Tick's model, rebuilt from scratch with precise semantics.**
   - Define the tick first: exactly what runs in a frame, in what order, and what is visible to what.
   - Use one regular block grammar, plus pure functions.
   - Make **scenes and suspension** first-class: pause, modal dialogue, and freezes scoped to a group of actors.
   - Support `let x = await f()`.
2. **Compile it like Céu**, into an IR of explicit resume points and fixed memory. The IR is Elm-TS's precision in machine form: the reference interpreter runs it, the compiler lowers it to assembly, and the budgets live there.
3. **Engine kernels** carry the genre-specific weight: platformer physics with coyote time and a jump buffer, grid movement with undo, top-down movement, shmup pools and flicker. Kernels are configured by data and overridden from scripts. Rules-style grid rewrites belong in the grid kernel.
4. **Add sub-notations where a domain has a better one:** maps as text with a legend (every notation already did this), a dialogue language in the style of Ink or Yarn, a table of what happens when one kind of object touches another, and win/lose conditions written as declarations.
5. **JSON** is at most a storage or interchange format, and never what an agent writes.

## Caveats

- Everything is on paper; nothing was compiled or run. The platformer agent checked F1–F4's numbers with a throwaway Python model, and the C files passed a syntax check against stub headers.
- Token counts are approximate (see above). Re-run `tokcount.py` with `ANTHROPIC_API_KEY` set before quoting any figure outside this doc.
- I designed Tick and wrote it for Pong and Sokoban, so its calibration versions may flatter it. The three fresh agents weren't told which notation was the hypothesis, and they reached the same verdict independently.
- One author per game. Author skill and spec ambiguity both add noise, and each figure is a single sample.

## Round 2

Plan: [2026-11-07-bakeoff-round2-plan.md](2026-11-07-bakeoff-round2-plan.md).

- **Games:** §6–9 of [specs.md](bakeoff/specs.md), each written by one fresh agent in Tick, Rules, Elm-TS and C, from the revision-2 primers.
- **JSON** was dropped after round 1.
- **Not directly comparable with round 1:** the revision-2 primers had already fixed round 1's gaps, so the invention counts start from a better baseline.

Per-agent notes are in `bakeoff/<game>/strain.md`, and the primer and spec problems they found are logged in [bakeoff/notes/calibration.md](bakeoff/notes/calibration.md).

### Size

Approximate tokens, from `python3 -I scripts/tokcount.py --group project/bakeoff/{scroller,rpg,blocks,raster}`, using the same regex approximation as round 1.

| game | Tick | Rules | Elm-TS | C |
|---|---|---|---|---|
| Scroller | 3,795 | 4,488 | 5,832 | 10,830* |
| RPG | 6,494 | 8,828 | 10,252 | 8,535 |
| Blocks | 6,513 | 8,655 | 7,882 | 7,238 |
| Raster | 3,405 | 3,507 | 3,691 | 4,375 |
| **total** | **20,207** | **25,478** | **27,657** | **30,978** |
| vs C | 0.65× | 0.82× | 0.89× | 1× |

\* C has no repeat syntax in string literals, so the scroller's two 128-column maps are written out in full. Dropping every line with a string literal of 60 or more characters leaves 6,382 tokens (`grep -v '"[^"]\{60,\}"' scroller.c`, then the same script), which is near Elm-TS's 5,832.

Tick's advantage is largest where the game is a sequence (the scroller's death and respawn, the RPG's menus and battle rounds). It shrinks to almost nothing in the falling-blocks game, which is a tight per-frame loop over an array.

### Learnability and precision

| | Tick | Rules | Elm-TS | C |
|---|---|---|---|---|
| INVENTED (scroller / RPG / blocks / raster) | 7 / 9 / 3 / 5 | 9 / 10 / 4 / 5 | 9 / 9 / 3 / 5 | 4 / 8 / 3 / 0 |
| CANNOT | X7; raster Q3–Q4 | X7; raster Q3–Q4 | X7; raster Q3–Q4 | X7; raster Q3 |
| "a compiler could run it" (1–5) | 3 (all four) | 2–3 | 4 (raster 3) | 4 |
| agent would write the next one in | RPG | — | scroller, blocks, raster | — |

### What each new game taught

- **Scroller.**
  - `camera()` and `show()` made smooth scrolling and persistent map edits almost free to write.
  - The gap is the **camera cut**: a respawn or a level load redraws about 340 tiles in one frame. No notation could say "this is a cut", or read the VRAM budget, so X7 was CANNOT everywhere.
  - Elm-TS's explicit update order made riding a moving platform trivial.
  - Rules' rule order caused two silent bugs.
- **RPG.**
  - The strongest case for waiting. Nested menus, B to go back, and act-then-message-then-next are plain control flow in Tick and in blocking C.
  - Rules needed 18 phase constants and a guard on 25 input rules.
  - Elm-TS can't hold strings, so messages became a 15-way formatting switch.
  - All four hand-built the same wrapping cursor, dead-target skipping and back-stack. The agent sketched a `let act = await menu([...])` construct and a table construct (see `rpg/strain.md`).
- **Falling blocks.**
  - The hard part was no notation: it was showing a 4-line clear (about 170 tile writes) without visible tearing.
  - All four built the same double buffer by hand. That calls for a **staged tile commit** in the runtime.
  - Frame-exact timing (DAS, lock delay) came from the order of operations within a frame, not from any timing syntax. Tick's `await` didn't help, and its `par`/`race` order is undefined.
  - Link play needs a stated link model (lockstep, lossless), and a separate random-number generator for anything that one unit sends to the other.
- **Raster.**
  - Every notation, C included, ends at the same small assembly routine at the hardware interrupt vector. That makes it the ceiling.
  - The agent proposes a declarative `raster scx:` construct: bands of lines, each a pure function of the line number and the game state. The compiler owns the interrupt, the precomputed tables, double buffering and the cost report. Hand-timed code remains only for writes in the middle of a line and for effects that read the hardware back.

### What round 2 adds to the recommendation

1. **Tick's semantics need finishing; the agents' consistent 3/5 is about undefined rules, not the model.**
   - **Defining one frame:** the order of `par`/`race` branches and of handlers versus `await until`; whether `goto` takes effect within the frame; whether `0..n` includes `n`.
   - **Frame-free subroutines:** a `proc`, or a rule that an `await` on a task that never waits costs nothing, so that factoring code out doesn't shift timing.
   - **Missing basics:** arrays, `break`, and strings built from names and numbers.
2. **Exact arithmetic is part of the oracle.** The interpreter and the ROM can agree only if these are fixed:
   - how literals round (0.05 isn't exact in 8.8, and the raster game's race time shifts 14 frames on it)
   - division toward zero
   - the `sin` table
   - a 32-bit type for scores
3. **New runtime primitives,** which matter more than any notation choice:
   - camera cuts as an explicit transition
   - a budget the author can see and that is measured (the per-frame VRAM budget still has no number; gbcli should measure it)
   - staged, tear-free tile commits
   - per-line raster tables, sharing one interrupt with `hud()`
   - `menu` as an awaitable call, plus tables and message templates
   - asking whether a valid save exists
   - drawing a picture as background tiles
4. **Genre engine pieces:** round 2 confirms the survey's point. Camera and streaming, grid playfield with staged commits, menus and battle flow, and raster bands are each a reusable engine piece that a script configures.
